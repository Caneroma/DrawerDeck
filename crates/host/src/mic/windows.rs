//! The PC's mic level on Windows: WASAPI shared-mode capture of the default capture device, on
//! a thread of its own. Only the loudest sample of each 100 ms is kept; the sound is never kept.
//!
//! The adapter of the default mic is read from its connector: a Bluetooth one, or one that cannot
//! be read, is opened only while another program records from a microphone already, so that
//! nothing is opened for the lamps alone. The mic is let go when the default device changes.

use std::ffi::c_void;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::Duration;

use async_trait::async_trait;
use tokio::sync::mpsc;

use super::adapter::{Adapter, adapter_of};
use super::keeps;
use super::level::{Meter, Samples, WAVE_FORMAT_EXTENSIBLE, sample_kind, window_samples};
use super::{MicSource, Recording};
use crate::media::windows::microphone_session_pids;

use ::windows::Win32::Media::Audio::{
    AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_SHAREMODE_SHARED, IAudioCaptureClient, IAudioClient,
    IDeviceTopology, IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator, WAVEFORMATEX, eCapture,
    eConsole,
};
use ::windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
};
use ::windows::core::PWSTR;

/// 100 ms in units of 100 ns.
const HUNDRED_MS: i64 = 1_000_000;
/// How often the capture thread looks for new sound.
const LOOK: Duration = Duration::from_millis(10);

/// The microphone of this PC as Windows captures it.
pub struct WasapiSource;

/// Whether another program records from a microphone now; None when the sessions cannot be
/// read. Read off the async threads.
async fn others_record() -> Option<bool> {
    tokio::task::spawn_blocking(|| microphone_session_pids().map(|pids| !pids.is_empty()))
        .await
        .ok()
        .flatten()
}

/// The default microphone now: its id, and the adapter it is connected to. None when its id
/// cannot be read. Read off the async threads, with COM set up there.
async fn default_mic() -> Option<(String, Adapter)> {
    tokio::task::spawn_blocking(|| {
        // SAFETY: COM is set up on this thread, and the interfaces stay here.
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let enumerator: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
            let device = enumerator
                .GetDefaultAudioEndpoint(eCapture, eConsole)
                .ok()?;
            let id = take_string(device.GetId().ok()?)?;
            let adapter = adapter_of(connected_adapter(&device).as_deref());
            Some((id, adapter))
        }
    })
    .await
    .ok()
    .flatten()
}

/// The id of the adapter the device is connected to, as its first connector names it.
///
/// # Safety
/// COM must be set up on this thread.
unsafe fn connected_adapter(device: &IMMDevice) -> Option<String> {
    // SAFETY: as the caller promises; the interfaces are used on this thread only.
    unsafe {
        let topology: IDeviceTopology = device.Activate(CLSCTX_ALL, None).ok()?;
        let connector = topology.GetConnector(0).ok()?;
        take_string(connector.GetDeviceIdConnectedTo().ok()?)
    }
}

/// Reads a string Windows allocated, and frees it.
///
/// # Safety
/// `text` must be a string that Windows allocated with `CoTaskMemAlloc`.
unsafe fn take_string(text: PWSTR) -> Option<String> {
    if text.0.is_null() {
        return None;
    }
    // SAFETY: as the caller promises, the string is valid until it is freed below.
    let read = unsafe { text.to_string() }.ok();
    // SAFETY: the string came from the allocator of the task, and is not used after this.
    unsafe { CoTaskMemFree(Some(text.0 as *const c_void)) };
    read
}

#[async_trait]
impl MicSource for WasapiSource {
    async fn open(&self) -> Option<Box<dyn Recording>> {
        let (id, adapter) = default_mic().await?;
        let bluetooth = adapter == Adapter::Bluetooth;
        if bluetooth && others_record().await != Some(true) {
            return None;
        }
        let (levels, received) = mpsc::channel(8);
        let stop = Arc::new(AtomicBool::new(false));
        let thread = {
            let stop = Arc::clone(&stop);
            std::thread::Builder::new()
                .name("deck-mic-level".into())
                .spawn(move || capture(&stop, &levels))
                .ok()?
        };
        Some(Box::new(Capture {
            levels: received,
            stop,
            thread: Some(thread),
            id,
            bluetooth,
        }))
    }
}

struct Capture {
    levels: mpsc::Receiver<f64>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    /// The default mic this recording reads, as it was when it was opened.
    id: String,
    /// Whether its adapter is Bluetooth, or cannot be read: then it stays only while others record.
    bluetooth: bool,
}

#[async_trait]
impl Recording for Capture {
    async fn next_level(&mut self) -> Option<f64> {
        self.levels.recv().await
    }

    async fn still_wanted(&mut self) -> bool {
        // An unknown default goes: on Windows the mic is only kept for the same device.
        let same = Some(default_mic().await.is_some_and(|(now, _)| now == self.id));
        let others = match self.bluetooth {
            true => others_record().await,
            false => None,
        };
        keeps(same, self.bluetooth, others)
    }

    async fn end(mut self: Box<Self>) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(thread) = self.thread.take() {
            let _ = tokio::task::spawn_blocking(move || thread.join()).await;
        }
    }
}

/// The shape of the mix format: how its samples are written and how many channels and samples a second.
struct Shape {
    samples: Samples,
    channels: u16,
    rate: u32,
}

/// Reads the mix format the device has. None for a format that is not read.
///
/// # Safety
/// `format` must point to a `WAVEFORMATEX` (followed by its extension when its tag is extensible).
unsafe fn shape_of(format: *const WAVEFORMATEX) -> Option<Shape> {
    // SAFETY: as the caller promises; the fields are read by value, so packing does not matter.
    let fixed = unsafe { std::ptr::read_unaligned(format) };
    let sub_format = (fixed.wFormatTag == WAVE_FORMAT_EXTENSIBLE).then(|| {
        // SAFETY: an extensible format is followed by its extension, with the sub-format at byte 24.
        let bytes = unsafe { (format as *const u8).add(24) };
        let mut sub = [0u8; 16];
        for (index, byte) in sub.iter_mut().enumerate() {
            // SAFETY: the 16 bytes lie inside the extension, as above.
            *byte = unsafe { bytes.add(index).read_unaligned() };
        }
        sub
    });
    let samples = sample_kind(fixed.wFormatTag, fixed.wBitsPerSample, sub_format)?;
    Some(Shape {
        samples,
        channels: fixed.nChannels,
        rate: fixed.nSamplesPerSec,
    })
}

/// The capture thread: until `stop` is set, or the device gives up, it sends the level of each window.
fn capture(stop: &AtomicBool, levels: &mpsc::Sender<f64>) {
    // SAFETY: COM is set up on this thread, and every interface stays on it. The calls take
    // valid class ids, and the buffers are those the capture client hands out until released.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let Ok(enumerator) =
            CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL)
        else {
            return;
        };
        let Ok(device) = enumerator.GetDefaultAudioEndpoint(eCapture, eConsole) else {
            return;
        };
        let Ok(client) = device.Activate::<IAudioClient>(CLSCTX_ALL, None) else {
            return;
        };
        let Ok(format) = client.GetMixFormat() else {
            return;
        };
        let shape = shape_of(format);
        let ready = shape.is_some()
            && client
                .Initialize(AUDCLNT_SHAREMODE_SHARED, 0, HUNDRED_MS, 0, format, None)
                .is_ok();
        CoTaskMemFree(Some(format as *const c_void));
        let (Some(shape), true) = (shape, ready) else {
            return;
        };
        let Ok(capture) = client.GetService::<IAudioCaptureClient>() else {
            return;
        };
        if client.Start().is_err() {
            return;
        }
        let mut meter = Meter::new(window_samples(shape.rate, shape.channels));
        while !stop.load(Ordering::SeqCst) {
            std::thread::sleep(LOOK);
            let Ok(mut packet) = capture.GetNextPacketSize() else {
                break;
            };
            while packet > 0 {
                let mut data = std::ptr::null_mut();
                let mut frames = 0u32;
                let mut flags = 0u32;
                if capture
                    .GetBuffer(&mut data, &mut frames, &mut flags, None, None)
                    .is_err()
                {
                    let _ = client.Stop();
                    return;
                }
                let count = frames as usize * usize::from(shape.channels);
                let silent = flags & (AUDCLNT_BUFFERFLAGS_SILENT.0 as u32) != 0;
                let window = if silent {
                    meter.push(std::iter::repeat_n(0.0, count))
                } else {
                    meter.push(read_samples(data, count, shape.samples))
                };
                // The buffer is given back at once: nothing of the sound is kept.
                let _ = capture.ReleaseBuffer(frames);
                if let Some(level) = window {
                    let _ = levels.try_send(level);
                }
                packet = capture.GetNextPacketSize().unwrap_or(0);
            }
        }
        let _ = client.Stop();
    }
}

/// The samples at `data` as 0 to 1 of full scale.
///
/// # Safety
/// `data` must point to `count` samples of the kind `samples`, as the capture buffer does.
unsafe fn read_samples(
    data: *const u8,
    count: usize,
    samples: Samples,
) -> impl Iterator<Item = f32> {
    (0..count).map(move |index| match samples {
        // SAFETY: as the caller promises, the buffer holds `count` samples of this kind.
        Samples::Float32 => unsafe { (data as *const f32).add(index).read_unaligned() }.abs(),
        // SAFETY: as above.
        Samples::Int16 => {
            f32::from(unsafe { (data as *const i16).add(index).read_unaligned() }).abs() / 32768.0
        }
    })
}
