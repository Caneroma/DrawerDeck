//! The PC's mic level on Linux: `parec` reads the default microphone (never a monitor) as
//! raw 8 kHz samples, and only the loudest sample of each 100 ms is kept. A Bluetooth mic is
//! opened only while another program records from it. Nothing of the sound is kept or logged.

use std::process::Stdio;

use async_trait::async_trait;
use tokio::io::AsyncReadExt;
use tokio::process::{ChildStdout, Command};

use super::level::Meter;
use super::{MicSource, Recording, keeps};
use crate::media::mute::{Side, pactl_default};
use crate::media::volume::{COMMAND_TIMEOUT, CommandRunner, ProcessRunner};
use crate::programs::records;

/// Samples per second that `parec` gives.
const RATE: u32 = 8000;
/// The samples of one window of 100 ms.
const SAMPLES_PER_WINDOW: usize = (RATE / 10) as usize;

/// The arguments of `parec`: raw signed 16-bit mono samples of the default microphone.
pub fn parec_args() -> Vec<String> {
    let client = crate::mic::CLIENT_NAME;
    let stream = crate::mic::STREAM_NAME;
    [
        "--raw".to_string(),
        "--format=s16le".to_string(),
        format!("--rate={RATE}"),
        "--channels=1".to_string(),
        "--latency-msec=50".to_string(),
        format!("--client-name={client}"),
        format!("--stream-name={stream}"),
        "--device=@DEFAULT_SOURCE@".to_string(),
    ]
    .into()
}

/// Whether the source `name` is a Bluetooth one, by its name or by its bus in `pactl list sources`.
pub fn is_bluetooth(listed: &str, name: &str) -> bool {
    if name.starts_with("bluez_input.") || name.starts_with("bluez_source.") {
        return true;
    }
    let mut current = None;
    for line in listed.lines().map(str::trim) {
        if let Some(named) = line.strip_prefix("Name:") {
            current = Some(named.trim());
        } else if line == "device.bus = \"bluetooth\"" && current == Some(name) {
            return true;
        }
    }
    false
}

/// The samples of the bytes read, two bytes each, little-endian, as 0 to 1 of full scale.
/// An odd byte is kept for the next read.
pub fn samples(carry: &mut Option<u8>, bytes: &[u8]) -> Vec<f32> {
    let mut all: Vec<u8> = carry.take().into_iter().collect();
    all.extend_from_slice(bytes);
    let whole = all.len() - all.len() % 2;
    if whole < all.len() {
        *carry = Some(all[whole]);
    }
    all[..whole]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| f32::from(i16::from_le_bytes(*pair)) / 32768.0)
        .collect()
}

async fn pactl(args: &[&str]) -> Option<String> {
    tokio::time::timeout(COMMAND_TIMEOUT, ProcessRunner.run("pactl", args))
        .await
        .ok()?
        .ok()
}

/// The microphone of this PC as `parec` reads it.
pub struct ParecSource;

#[async_trait]
impl MicSource for ParecSource {
    async fn open(&self) -> Option<Box<dyn Recording>> {
        // The default is a microphone, never the monitor of an output: none when it is not known.
        let name = pactl_default(&ProcessRunner, Side::Mic).await?;
        let bluetooth = is_bluetooth(
            &pactl(&["list", "sources"]).await.unwrap_or_default(),
            &name,
        );
        // A Bluetooth headset loses sound when it is opened: it is opened only for a program's recording.
        if bluetooth && records::read_from(&name).await != Some(true) {
            return None;
        }
        let mut command = Command::new("parec");
        command
            .args(parec_args())
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true);
        crate::process_tree::unseen(&mut command);
        let mut child = command.spawn().ok()?;
        let stdout = child.stdout.take()?;
        Some(Box::new(Parec {
            child,
            stdout,
            name,
            bluetooth,
            meter: Meter::new(SAMPLES_PER_WINDOW),
            carry: None,
            buf: [0; 512],
        }))
    }
}

struct Parec {
    child: tokio::process::Child,
    stdout: ChildStdout,
    /// The source this recording reads, as it was at the start.
    name: String,
    /// Whether that source is Bluetooth: then it stays only while another program records from it.
    bluetooth: bool,
    meter: Meter,
    carry: Option<u8>,
    /// Overwritten by each read; the sound is never kept.
    buf: [u8; 512],
}

#[async_trait]
impl Recording for Parec {
    async fn next_level(&mut self) -> Option<f64> {
        loop {
            // A read is cancel-safe: nothing is kept until it has come.
            let read = self.stdout.read(&mut self.buf).await.ok()?;
            if read == 0 {
                return None;
            }
            let window = self.meter.push(samples(&mut self.carry, &self.buf[..read]));
            if window.is_some() {
                return window;
            }
        }
    }

    async fn still_wanted(&mut self) -> bool {
        // An unknown default stays: nothing says it changed.
        let same = pactl_default(&ProcessRunner, Side::Mic)
            .await
            .map(|now| now == self.name);
        let others = match self.bluetooth {
            true => records::read_from(&self.name).await,
            false => None,
        };
        keeps(same, self.bluetooth, others)
    }

    async fn end(mut self: Box<Self>) {
        let _ = self.child.start_kill();
        let _ = self.child.wait().await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parec_reads_the_default_mic_raw_and_under_our_names() {
        let args = parec_args();
        assert_eq!(
            args,
            [
                "--raw",
                "--format=s16le",
                "--rate=8000",
                "--channels=1",
                "--latency-msec=50",
                "--client-name=DrawerDeck",
                "--stream-name=Mic level",
                "--device=@DEFAULT_SOURCE@",
            ]
        );
    }

    const SOURCES: &str = "Source #1\n\tState: IDLE\n\tName: alsa_input.usb-mic\n\tDescription: Mic\n\tProperties:\n\t\tdevice.bus = \"usb\"\n\nSource #2\n\tState: SUSPENDED\n\tName: bluez_output.AA.monitor\n\tProperties:\n\t\tdevice.bus = \"bluetooth\"\n\nSource #3\n\tName: headset\n\tProperties:\n\t\tdevice.bus = \"bluetooth\"\n";

    #[test]
    fn a_bluetooth_source_is_told_by_its_name_or_by_its_bus() {
        assert!(is_bluetooth(SOURCES, "bluez_input.AA_BB.0"));
        assert!(is_bluetooth(SOURCES, "bluez_source.AA"));
        assert!(is_bluetooth(SOURCES, "headset"), "by its bus");
    }

    #[test]
    fn a_usb_mic_is_not_bluetooth_and_a_bus_of_another_source_does_not_count() {
        assert!(!is_bluetooth(SOURCES, "alsa_input.usb-mic"));
        assert!(!is_bluetooth(SOURCES, "unknown"));
        assert!(!is_bluetooth("", "headset"));
    }

    #[test]
    fn samples_are_two_bytes_each_and_an_odd_byte_waits_for_the_next_read() {
        let mut carry = None;
        let full = samples(&mut carry, &[0xFF, 0x7F, 0x00, 0x80]);
        assert_eq!(full.len(), 2);
        assert!((full[0] - 1.0).abs() < 1e-3);
        assert_eq!(full[1], -1.0);
        assert!(samples(&mut carry, &[0x00]).is_empty());
        assert!(carry.is_some());
        let joined = samples(&mut carry, &[0x40]);
        assert_eq!(joined.len(), 1);
        assert!((joined[0] - 0.5).abs() < 1e-3);
        assert!(carry.is_none());
    }

    #[test]
    fn a_window_of_half_scale_samples_gives_its_level() {
        let mut meter = Meter::new(SAMPLES_PER_WINDOW);
        let mut carry = None;
        let bytes: Vec<u8> = std::iter::repeat_n([0x00u8, 0x40], SAMPLES_PER_WINDOW)
            .flatten()
            .collect();
        let level = meter
            .push(samples(&mut carry, &bytes))
            .expect("the window is full");
        assert!(
            (level - 0.9).abs() < 0.01,
            "half scale is about -6 dB: {level}"
        );
    }

    #[test]
    fn a_recording_of_the_source_counts_but_our_own_level_does_not() {
        let ours = "Source Output #1\n\tSource: 4\n\tCorked: no\n\tProperties:\n\t\tapplication.name = \"DrawerDeck\"\n\t\tmedia.name = \"Mic level\"\n";
        let theirs = "Source Output #2\n\tSource: 4\n\tCorked: no\n\tProperties:\n\t\tapplication.name = \"Call\"\n";
        let paused = "Source Output #3\n\tSource: 4\n\tCorked: yes\n\tProperties:\n\t\tapplication.name = \"Call\"\n";
        assert!(!records::recording_on(ours, 4), "our own level is no user");
        assert!(records::recording_on(&format!("{ours}{theirs}"), 4));
        assert!(!records::recording_on(theirs, 5), "another source");
        assert!(
            !records::recording_on(paused, 4),
            "a paused recording is none"
        );
    }
}
