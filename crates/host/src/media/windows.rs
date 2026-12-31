//! Windows media backend: the system media sessions (GlobalSystemMediaTransportControls)
//! and the default render endpoint's volume (Core Audio). This is the only file
//! that calls the Windows APIs. The rules live in `windows_model`.
//!
//! Two dedicated threads own the objects. One runs the media session manager
//! and the other runs Core Audio. Each thread initialises COM as multithreaded
//! before it touches anything, so no async runtime thread does.

use std::path::PathBuf;
use std::sync::Arc;

use ::windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession, GlobalSystemMediaTransportControlsSessionManager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus,
};
use ::windows::Media::MediaPlaybackAutoRepeatMode;
use ::windows::Storage::Streams::DataReader;
use ::windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use ::windows::Win32::Media::Audio::{
    AudioSessionStateActive, DEVICE_STATE_ACTIVE, IAudioSessionControl2, IAudioSessionManager2,
    IMMDeviceEnumerator, ISimpleAudioVolume, eCapture, eConsole, eRender,
};
use ::windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
};
use ::windows::core::{GUID, HSTRING, Interface};
use async_trait::async_trait;
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

use super::MediaError;
use super::logos::LogoKey;
use super::mute::Side;
use super::volume::ControllerKeys;
use super::windows_model::{
    MAX_THUMBNAIL_BYTES, OwnedThread, RawControls, RawRepeat, RawSession, RawStatus, SessionApi,
    SessionCall, VolumeApi, VolumeLevel, WindowsMediaBackend, universal_ticks_to_unix_ms,
};
use crate::input::InputController;
use crate::programs::{self, logo::logo_of_file};

/// `CLSID_MMDeviceEnumerator`.
const MM_DEVICE_ENUMERATOR: GUID = GUID::from_u128(0xbcde0395_e52f_467c_8e3d_c4579291692e);

/// Builds the Windows backend. Starts the two dedicated threads. Their COM
/// work happens on their own threads, and nothing is created until the first call.
pub fn system_backend(input: InputController) -> Result<WindowsMediaBackend, MediaError> {
    let sessions = OwnedThread::spawn("deck-media-sessions", || {
        com_initialise();
        SessionState::default()
    })?;
    let volume = OwnedThread::spawn("deck-media-audio", || {
        com_initialise();
        AudioState::default()
    })?;
    Ok(WindowsMediaBackend::new(
        Arc::new(WinSessions { thread: sessions }),
        Arc::new(WinVolume { thread: volume }),
        Arc::new(ControllerKeys(input)),
    )
    .with_logos(Arc::new(logo_of_program)))
}

/// The logo of the program file `stem.exe`: that of its start menu shortcut, else
/// that of the running process's file.
fn logo_of_program((stem, _): &LogoKey) -> Option<Vec<u8>> {
    let shortcut = programs::without_icons()
        .into_iter()
        .find(|program| program.runs_as.names.contains(stem))
        .and_then(|program| program.picture);
    let file = shortcut.or_else(|| running_file(stem))?;
    logo_of_file(&file).map(|logo| logo.png)
}

fn running_file(stem: &str) -> Option<PathBuf> {
    let mut system = System::new();
    system.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing().with_exe(UpdateKind::Always),
    );
    system.processes().values().find_map(|process| {
        let name = process.name().to_string_lossy().to_ascii_lowercase();
        let found = name.strip_suffix(".exe")?.replace(' ', "") == stem;
        found.then(|| process.exe().map(PathBuf::from)).flatten()
    })
}

/// Initialises COM as multithreaded on the calling thread. `S_FALSE` (already
/// initialised) and `RPC_E_CHANGED_MODE` are fine here, so the result is not checked.
fn com_initialise() {
    // SAFETY: called once on a thread that then owns every COM object it creates.
    // The thread never uninitialises, so the apartment lasts as long as the thread.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
}

fn unavailable() -> MediaError {
    MediaError::Unavailable("media sessions are not available".into())
}

/// State owned by the sessions thread. The manager is created on first use
/// and retried after a failure, so a temporary problem does not stick.
#[derive(Default)]
struct SessionState {
    manager: Option<GlobalSystemMediaTransportControlsSessionManager>,
}

fn manager(
    state: &mut SessionState,
) -> ::windows::core::Result<GlobalSystemMediaTransportControlsSessionManager> {
    if let Some(manager) = &state.manager {
        return Ok(manager.clone());
    }
    let manager = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()?.join()?;
    state.manager = Some(manager.clone());
    Ok(manager)
}

/// Runs `read` on the manager. A failure drops the manager so the next call
/// asks for it again.
fn with_manager<R>(
    state: &mut SessionState,
    read: impl FnOnce(&GlobalSystemMediaTransportControlsSessionManager) -> ::windows::core::Result<R>,
) -> Result<R, MediaError> {
    let outcome = manager(state).and_then(|manager| read(&manager));
    outcome.map_err(|_| {
        state.manager = None;
        unavailable()
    })
}

fn read_sessions(state: &mut SessionState) -> Result<Vec<RawSession>, MediaError> {
    with_manager(state, |manager| {
        let current = manager
            .GetCurrentSession()
            .ok()
            .and_then(|session| session.SourceAppUserModelId().ok())
            .map(|id| id.to_string_lossy());
        let list = manager.GetSessions()?;
        let count = list.Size()?;
        let mut sessions = Vec::with_capacity(count as usize);
        for index in 0..count {
            let Ok(session) = list.GetAt(index) else {
                continue;
            };
            if let Some(raw) = read_session(&session, current.as_deref()) {
                sessions.push(raw);
            }
        }
        Ok(sessions)
    })
}

/// Reads one session. A property that fails reads as empty or off, and a
/// session without an app id is skipped.
fn read_session(
    session: &GlobalSystemMediaTransportControlsSession,
    current: Option<&str>,
) -> Option<RawSession> {
    let app_id = session.SourceAppUserModelId().ok()?.to_string_lossy();
    let is_current = current == Some(app_id.as_str());

    let (title, artist, album) = match session
        .TryGetMediaPropertiesAsync()
        .and_then(|op| op.join())
    {
        Ok(properties) => (
            text(properties.Title()),
            text(properties.Artist()),
            text(properties.AlbumTitle()),
        ),
        Err(_) => (String::new(), String::new(), String::new()),
    };

    let info = session.GetPlaybackInfo().ok()?;
    let status = raw_status(info.PlaybackStatus().ok());
    let controls = match info.Controls() {
        Ok(controls) => RawControls {
            play: flag(controls.IsPlayEnabled()),
            pause: flag(controls.IsPauseEnabled()),
            play_pause_toggle: flag(controls.IsPlayPauseToggleEnabled()),
            stop: flag(controls.IsStopEnabled()),
            next: flag(controls.IsNextEnabled()),
            previous: flag(controls.IsPreviousEnabled()),
            seek: flag(controls.IsPlaybackPositionEnabled()),
            shuffle: flag(controls.IsShuffleEnabled()),
            repeat: flag(controls.IsRepeatEnabled()),
        },
        Err(_) => RawControls::default(),
    };
    let shuffle = info
        .IsShuffleActive()
        .ok()
        .and_then(|value| value.Value().ok())
        .unwrap_or(false);
    let repeat = info
        .AutoRepeatMode()
        .ok()
        .and_then(|value| value.Value().ok())
        .map(raw_repeat)
        .unwrap_or(RawRepeat::None);

    let (position_ticks, end_ticks, last_updated_ms) = match session.GetTimelineProperties() {
        Ok(timeline) => (
            timeline.Position().map(|span| span.duration).unwrap_or(0),
            timeline.EndTime().map(|span| span.duration).unwrap_or(0),
            timeline
                .LastUpdatedTime()
                .map(|time| universal_ticks_to_unix_ms(time.universal_time))
                .unwrap_or(0),
        ),
        Err(_) => (0, 0, 0),
    };

    Some(RawSession {
        app_id,
        is_current,
        title,
        artist,
        album,
        status,
        controls,
        shuffle,
        repeat,
        position_ticks,
        end_ticks,
        last_updated_ms,
    })
}

fn text(value: ::windows::core::Result<HSTRING>) -> String {
    value.map(|text| text.to_string_lossy()).unwrap_or_default()
}

fn flag(value: ::windows::core::Result<bool>) -> bool {
    value.unwrap_or(false)
}

fn raw_status(
    status: Option<GlobalSystemMediaTransportControlsSessionPlaybackStatus>,
) -> RawStatus {
    let Some(status) = status else {
        return RawStatus::Stopped;
    };
    if status == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing {
        RawStatus::Playing
    } else if status == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Paused {
        RawStatus::Paused
    } else if status == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Stopped {
        RawStatus::Stopped
    } else if status == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Opened {
        RawStatus::Opened
    } else if status == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Changing {
        RawStatus::Changing
    } else {
        RawStatus::Closed
    }
}

fn raw_repeat(mode: MediaPlaybackAutoRepeatMode) -> RawRepeat {
    if mode == MediaPlaybackAutoRepeatMode::Track {
        RawRepeat::Track
    } else if mode == MediaPlaybackAutoRepeatMode::List {
        RawRepeat::List
    } else {
        RawRepeat::None
    }
}

fn windows_repeat(mode: RawRepeat) -> MediaPlaybackAutoRepeatMode {
    match mode {
        RawRepeat::None => MediaPlaybackAutoRepeatMode::None,
        RawRepeat::Track => MediaPlaybackAutoRepeatMode::Track,
        RawRepeat::List => MediaPlaybackAutoRepeatMode::List,
    }
}

/// The session with this app id, if the manager still lists it.
fn find_session(
    manager: &GlobalSystemMediaTransportControlsSessionManager,
    app_id: &str,
) -> Option<GlobalSystemMediaTransportControlsSession> {
    let list = manager.GetSessions().ok()?;
    let count = list.Size().ok()?;
    (0..count)
        .filter_map(|index| list.GetAt(index).ok())
        .find(|session| {
            session.SourceAppUserModelId().ok().is_some_and(|id| {
                let id = id.to_string_lossy();
                id == app_id
            })
        })
}

fn read_thumbnail(state: &mut SessionState, app_id: &str) -> Result<Option<Vec<u8>>, MediaError> {
    with_manager(state, |manager| {
        let Some(session) = find_session(manager, app_id) else {
            return Ok(None);
        };
        let properties = session.TryGetMediaPropertiesAsync()?.join()?;
        let Ok(reference) = properties.Thumbnail() else {
            return Ok(None);
        };
        let stream = reference.OpenReadAsync()?.join()?;
        let size = stream.Size()?;
        if size == 0 || size > MAX_THUMBNAIL_BYTES as u64 {
            return Ok(None);
        }
        let reader = DataReader::CreateDataReader(&stream)?;
        let loaded = reader.LoadAsync(size as u32)?.join()?;
        let mut bytes = vec![0u8; loaded as usize];
        reader.ReadBytes(&mut bytes)?;
        Ok(Some(bytes))
    })
}

/// Runs one call on the session with this app id. `Ok(false)` from Windows
/// means the session refused it.
fn control_session(
    state: &mut SessionState,
    app_id: &str,
    call: SessionCall,
) -> Result<(), MediaError> {
    let accepted = with_manager(state, |manager| {
        let Some(session) = find_session(manager, app_id) else {
            return Ok(None);
        };
        let operation = match call {
            SessionCall::Play => session.TryPlayAsync(),
            SessionCall::Pause => session.TryPauseAsync(),
            SessionCall::TogglePlayPause => session.TryTogglePlayPauseAsync(),
            SessionCall::Stop => session.TryStopAsync(),
            SessionCall::Next => session.TrySkipNextAsync(),
            SessionCall::Previous => session.TrySkipPreviousAsync(),
            SessionCall::SeekTo(ticks) => session.TryChangePlaybackPositionAsync(ticks),
            SessionCall::SetShuffle(on) => session.TryChangeShuffleActiveAsync(on),
            SessionCall::SetRepeat(mode) => {
                session.TryChangeAutoRepeatModeAsync(windows_repeat(mode))
            }
        };
        Ok(Some(operation?.join()?))
    })?;
    match accepted {
        None => Err(MediaError::NotFound),
        Some(true) => Ok(()),
        Some(false) => Err(MediaError::Unavailable(
            "the player did not accept the command".into(),
        )),
    }
}

/// Media sessions through the sessions thread.
struct WinSessions {
    thread: OwnedThread<SessionState>,
}

#[async_trait]
impl SessionApi for WinSessions {
    async fn sessions(&self) -> Result<Vec<RawSession>, MediaError> {
        self.thread.run(read_sessions).await?
    }

    async fn thumbnail(&self, app_id: &str) -> Result<Option<Vec<u8>>, MediaError> {
        let app_id = app_id.to_string();
        self.thread
            .run(move |state| read_thumbnail(state, &app_id))
            .await?
    }

    async fn control(&self, app_id: &str, call: SessionCall) -> Result<(), MediaError> {
        let app_id = app_id.to_string();
        self.thread
            .run(move |state| control_session(state, &app_id, call))
            .await?
    }
}

/// State owned by the Core Audio thread. The endpoint is acquired on first use
/// and dropped after a failure, so a changed default device is picked up.
#[derive(Default)]
struct AudioState {
    endpoint: Option<IAudioEndpointVolume>,
}

fn endpoint(state: &mut AudioState) -> ::windows::core::Result<IAudioEndpointVolume> {
    if let Some(endpoint) = &state.endpoint {
        return Ok(endpoint.clone());
    }
    let endpoint = acquire_endpoint()?;
    state.endpoint = Some(endpoint.clone());
    Ok(endpoint)
}

fn acquire_endpoint() -> ::windows::core::Result<IAudioEndpointVolume> {
    // SAFETY: COM is initialised on this thread (see `com_initialise`). The
    // calls take valid class ids and enum values and no raw buffers.
    unsafe {
        let enumerator: IMMDeviceEnumerator = CoCreateInstance(
            &MM_DEVICE_ENUMERATOR,
            None::<&::windows::core::IUnknown>,
            CLSCTX_ALL,
        )?;
        let device = enumerator.GetDefaultAudioEndpoint(eRender, eConsole)?;
        device.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None)
    }
}

/// Runs one Core Audio call on the endpoint. A failure drops the endpoint.
fn with_endpoint<R>(
    state: &mut AudioState,
    call: impl FnOnce(&IAudioEndpointVolume) -> ::windows::core::Result<R>,
) -> Result<R, MediaError> {
    let outcome = endpoint(state).and_then(|endpoint| call(&endpoint));
    outcome.map_err(|_| {
        state.endpoint = None;
        MediaError::Unavailable("system volume is not available".into())
    })
}

fn read_level(state: &mut AudioState) -> Result<VolumeLevel, MediaError> {
    with_endpoint(state, |endpoint| {
        // SAFETY: the endpoint is a live interface owned by this thread. The
        // getters take no buffers.
        unsafe {
            Ok(VolumeLevel {
                volume: f64::from(endpoint.GetMasterVolumeLevelScalar()?),
                muted: endpoint.GetMute()?.as_bool(),
            })
        }
    })
}

fn write_volume(state: &mut AudioState, volume: f64) -> Result<(), MediaError> {
    with_endpoint(state, |endpoint| {
        // SAFETY: the endpoint is a live interface owned by this thread. A null
        // event context means no change notification is tagged.
        unsafe { endpoint.SetMasterVolumeLevelScalar(volume as f32, std::ptr::null()) }
    })
}

fn write_mute(state: &mut AudioState, muted: bool) -> Result<(), MediaError> {
    with_endpoint(state, |endpoint| {
        // SAFETY: as in `write_volume`.
        unsafe { endpoint.SetMute(muted, std::ptr::null()) }
    })
}

/// The mute of a microphone or an output, for the buttons that show it, on a
/// thread of its own. A device is looked up at every call, so that a changed
/// default device is the one meant.
pub struct Mutes {
    thread: OwnedThread<()>,
}

/// The volume control of the named device, else of the one the PC uses now.
fn device_endpoint(
    side: Side,
    device: Option<&str>,
) -> ::windows::core::Result<IAudioEndpointVolume> {
    // SAFETY: COM is initialised on this thread (see `com_initialise`). The
    // calls take valid class ids, enum values and a string that outlives them.
    unsafe {
        let enumerator: IMMDeviceEnumerator = CoCreateInstance(
            &MM_DEVICE_ENUMERATOR,
            None::<&::windows::core::IUnknown>,
            CLSCTX_ALL,
        )?;
        let flow = match side {
            Side::Mic => eCapture,
            Side::Sound => eRender,
        };
        let device = match device {
            Some(id) => enumerator.GetDevice(&HSTRING::from(id))?,
            None => enumerator.GetDefaultAudioEndpoint(flow, eConsole)?,
        };
        device.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None)
    }
}

/// The processes with a session on an active microphone that is active now,
/// one entry per session (a process may appear more than once).
fn capturing_pids() -> ::windows::core::Result<Vec<u32>> {
    let mut pids = Vec::new();
    // SAFETY: COM is initialised on this thread (see `Mutes::start` and
    // `microphone_session_pids`). The calls take valid class ids and enum values,
    // and every interface stays here.
    unsafe {
        let enumerator: IMMDeviceEnumerator = CoCreateInstance(
            &MM_DEVICE_ENUMERATOR,
            None::<&::windows::core::IUnknown>,
            CLSCTX_ALL,
        )?;
        let devices = enumerator.EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE)?;
        // A device that cannot be read is skipped; a session that cannot be read too.
        let device_pids = |device_index: u32| -> ::windows::core::Result<Vec<u32>> {
            let mut found = Vec::new();
            let device = devices.Item(device_index)?;
            let manager = device.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None)?;
            let sessions = manager.GetSessionEnumerator()?;
            for session_index in 0..sessions.GetCount()? {
                let Ok(control) = sessions
                    .GetSession(session_index)
                    .and_then(|session| session.cast::<IAudioSessionControl2>())
                else {
                    continue;
                };
                if let (Ok(pid), Ok(state)) = (control.GetProcessId(), control.GetState())
                    && state == AudioSessionStateActive
                    && pid != 0
                {
                    found.push(pid);
                }
            }
            Ok(found)
        };
        let count = devices.GetCount()?;
        let mut failed = 0;
        let mut last_error = None;
        for device_index in 0..count {
            match device_pids(device_index) {
                Ok(found) => pids.extend(found),
                Err(error) => {
                    failed += 1;
                    last_error = Some(error);
                }
            }
        }
        if let Some(error) = last_error
            && failed == count
        {
            return Err(error);
        }
    }
    Ok(pids)
}

/// For each program, whether a capture session of an active microphone belongs
/// to a process of that name. One pass over the sessions answers for all of them.
fn capturing(programs: &[String]) -> ::windows::core::Result<Vec<bool>> {
    let pids = capturing_pids()?;
    let mut found = vec![false; programs.len()];
    // The processes are read once for the whole pass.
    let mut system = System::new();
    system.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing());
    for pid in pids {
        let Some(process) = system.process(Pid::from_u32(pid)) else {
            continue;
        };
        let full = process.name().to_string_lossy();
        let name = full.strip_suffix(".exe").unwrap_or(&full);
        for (program, found) in programs.iter().zip(found.iter_mut()) {
            *found |= crate::programs::records::same_name(program, name)
                || crate::programs::records::same_name(program, &full);
        }
    }
    Ok(found)
}

/// The processes with a session on an active microphone now, for the pass of
/// the window. The calling thread is set up for COM here, as the sessions thread
/// is; None when the sessions cannot be read.
pub fn microphone_session_pids() -> Option<Vec<u32>> {
    com_initialise();
    capturing_pids().ok()
}

/// The id of a capture session: its process, its device and its place in the
/// device's sessions, so that the session is found again by its id.
fn capture_session_id(pid: u32, device: u32, session: u32) -> u64 {
    (u64::from(pid) << 32) | (u64::from(device & 0xFFFF) << 16) | u64::from(session & 0xFFFF)
}

/// Runs `visit` on each session with an active microphone that is active now,
/// with its id, its process and its volume control. `visit` returns false to stop.
fn each_capture_session(
    visit: &mut dyn FnMut(u64, u32, &ISimpleAudioVolume) -> ::windows::core::Result<bool>,
) -> ::windows::core::Result<()> {
    // SAFETY: COM is initialised on this thread (see `Mutes::start`). The calls take
    // valid class ids and enum values, and every interface stays here.
    unsafe {
        let enumerator: IMMDeviceEnumerator = CoCreateInstance(
            &MM_DEVICE_ENUMERATOR,
            None::<&::windows::core::IUnknown>,
            CLSCTX_ALL,
        )?;
        let devices = enumerator.EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE)?;
        for device_index in 0..devices.GetCount()? {
            let device = devices.Item(device_index)?;
            let manager = device.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None)?;
            let sessions = manager.GetSessionEnumerator()?;
            for session_index in 0..sessions.GetCount()? {
                let control: IAudioSessionControl2 = sessions.GetSession(session_index)?.cast()?;
                let pid = control.GetProcessId()?;
                // DrawerDeck's own mic level is no program that uses the microphone.
                if pid == 0
                    || pid == std::process::id()
                    || control.GetState()? != AudioSessionStateActive
                {
                    continue;
                }
                let volume: ISimpleAudioVolume = control.cast()?;
                let id = capture_session_id(pid, device_index, session_index as u32);
                if !visit(id, pid, &volume)? {
                    return Ok(());
                }
            }
        }
    }
    Ok(())
}

/// The capture sessions with an active microphone now: id, process and whether muted.
fn capture_sessions() -> ::windows::core::Result<Vec<(u64, u32, bool)>> {
    let mut found = Vec::new();
    each_capture_session(&mut |id, pid, volume| {
        // SAFETY: the volume is a live interface owned by this thread. The getter takes no buffers.
        let muted = unsafe { volume.GetMute() }?.as_bool();
        found.push((id, pid, muted));
        Ok(true)
    })?;
    Ok(found)
}

/// Mutes or unmutes the capture session `id`. False when no such session is active.
fn set_capture_mute(id: u64, muted: bool) -> ::windows::core::Result<bool> {
    let mut done = false;
    each_capture_session(&mut |found, _, volume| {
        if found != id {
            return Ok(true);
        }
        // SAFETY: as in `capture_sessions`. A null event context tags no change notification.
        unsafe { volume.SetMute(muted, std::ptr::null()) }?;
        done = true;
        Ok(false)
    })?;
    Ok(done)
}

impl Mutes {
    pub fn start() -> Option<Self> {
        let thread = OwnedThread::spawn("deck-mute-audio", com_initialise).ok()?;
        Some(Self { thread })
    }

    pub async fn muted(&self, side: Side, device: Option<String>) -> Option<bool> {
        let read = move |_: &mut ()| {
            let endpoint = device_endpoint(side, device.as_deref())?;
            // SAFETY: the endpoint is a live interface owned by this thread.
            unsafe { endpoint.GetMute() }.map(|muted| muted.as_bool())
        };
        self.thread.run(read).await.ok()?.ok()
    }

    /// For each program, whether one of its sessions records from a microphone
    /// now. None when the sessions cannot be read.
    pub async fn recording(&self, programs: Vec<String>) -> Option<Vec<bool>> {
        let read = move |_: &mut ()| capturing(&programs);
        self.thread.run(read).await.ok()?.ok()
    }

    /// The capture sessions of the active microphones now, each with its process
    /// and whether it is muted. None when they cannot be read.
    pub async fn capture_sessions(&self) -> Option<Vec<(u64, u32, bool)>> {
        let read = |_: &mut ()| capture_sessions();
        self.thread.run(read).await.ok()?.ok()
    }

    /// Mutes or unmutes the capture session `id`. False when it is not active or refused.
    pub async fn set_capture_muted(&self, id: u64, muted: bool) -> bool {
        let turn = move |_: &mut ()| set_capture_mute(id, muted);
        matches!(self.thread.run(turn).await, Ok(Ok(true)))
    }

    pub async fn toggle(&self, side: Side, device: Option<String>) -> bool {
        let turn = move |_: &mut ()| {
            let endpoint = device_endpoint(side, device.as_deref())?;
            // SAFETY: the endpoint is a live interface owned by this thread. A
            // null event context means no change notification is tagged.
            unsafe {
                let muted = endpoint.GetMute()?.as_bool();
                endpoint.SetMute(!muted, std::ptr::null())
            }
        };
        matches!(self.thread.run(turn).await, Ok(Ok(())))
    }
}

/// Core Audio volume through the audio thread.
struct WinVolume {
    thread: OwnedThread<AudioState>,
}

#[async_trait]
impl VolumeApi for WinVolume {
    async fn level(&self) -> Result<VolumeLevel, MediaError> {
        self.thread.run(read_level).await?
    }

    async fn set_volume(&self, volume: f64) -> Result<(), MediaError> {
        self.thread
            .run(move |state| write_volume(state, volume))
            .await?
    }

    async fn set_mute(&self, muted: bool) -> Result<(), MediaError> {
        self.thread
            .run(move |state| write_mute(state, muted))
            .await?
    }
}
