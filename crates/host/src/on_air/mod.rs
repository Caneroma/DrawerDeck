//! On air: which programs use the PC's mic or a camera now, and whether the mic is muted, for the
//! line under the PC's name and the On air sheet. The PC looks only while a device watches, at most
//! every two seconds, and sends a change only. The app's own microphone is never listed. Only names
//! and times leave the PC: nothing of the sound, the picture or the windows.

pub mod camera;
#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use async_trait::async_trait;
use deck_protocol::{OnAir, OnAirUse};
use tokio::sync::watch;
use tokio::time::{Instant, sleep};

use crate::macros::MacroService;
use crate::media::mute::Side;
use crate::programs::look::Way;
use crate::programs::{self, Program};

/// How often the PC looks while a device watches: at most this often.
pub const EVERY: Duration = Duration::from_secs(2);
/// How many looks in a row may fail to read a list before the PC says it does not know who uses it.
const UNKNOWN_AFTER: u32 = 3;
/// How long the list of programs is kept before it is read again.
const PROGRAMS_EVERY: Duration = Duration::from_secs(60);
/// The names of the app itself, whatever its case: its own microphone is never shown.
const OWN: [&str; 4] = ["drawerdeck", "deckhost", "deck-host", "deck-desktop"];

/// What one look of the PC shows: the programs with the mic and with a camera, as the programs list
/// writes them, and the mic's mute when it can be read.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Reading {
    /// The programs that use the mic, or None where the PC cannot tell.
    pub mic: Option<Vec<String>>,
    /// The programs that have a camera open, or None where the PC cannot tell.
    pub camera: Option<Vec<String>>,
    pub mic_muted: Option<bool>,
}

/// Looks at the PC: the programs that use the mic or a camera now.
#[async_trait]
pub trait OnAirReader: Send + Sync + 'static {
    async fn read(&self) -> Reading;
}

/// Reads nothing: no program uses the mic or a camera. For tests.
pub struct NoPrograms;

#[async_trait]
impl OnAirReader for NoPrograms {
    async fn read(&self) -> Reading {
        Reading {
            mic: Some(Vec::new()),
            camera: Some(Vec::new()),
            mic_muted: None,
        }
    }
}

/// Whether a name is the app's own.
fn is_own(name: &str) -> bool {
    OWN.iter().any(|own| name.eq_ignore_ascii_case(own))
        || name.to_ascii_lowercase().starts_with("drawerdeck")
}

/// The names without the app's own, each once, in their order.
pub fn without_own(names: Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for name in names {
        if !is_own(&name) && !out.contains(&name) {
            out.push(name);
        }
    }
    out
}

/// The last list of one kind that could be read, and how many looks in a row could not read it.
#[derive(Default)]
struct Kept {
    names: Vec<String>,
    failed: u32,
}

impl Kept {
    /// The list this look shows: the one read now; the last known one for the first looks that fail;
    /// None once `UNKNOWN_AFTER` looks in a row have failed.
    fn settle(&mut self, read: Option<Vec<String>>) -> Option<Vec<String>> {
        match read {
            Some(names) => {
                self.failed = 0;
                self.names.clone_from(&names);
                Some(names)
            }
            None => {
                self.failed = self.failed.saturating_add(1);
                if self.failed < UNKNOWN_AFTER {
                    return Some(self.names.clone());
                }
                self.names.clear();
                None
            }
        }
    }
}

/// The time each program was first seen with the mic or a camera, since the watch began, and the
/// last lists that could be read.
#[derive(Default)]
struct Since {
    mic: HashMap<String, u64>,
    camera: HashMap<String, u64>,
    mic_kept: Kept,
    camera_kept: Kept,
}

/// The uses of one kind now, each with the time it was first seen; the times of the programs that
/// are gone are forgotten.
fn uses(names: &[String], since: &mut HashMap<String, u64>, now_ms: u64) -> Vec<OnAirUse> {
    let uses = names
        .iter()
        .map(|name| OnAirUse {
            program: name.clone(),
            since_ms: *since.entry(name.to_lowercase()).or_insert(now_ms),
        })
        .collect();
    since.retain(|key, _| names.iter().any(|name| name.to_lowercase() == *key));
    uses
}

fn on_air_of(reading: Reading, now_ms: u64, since: &mut Since) -> OnAir {
    let mic = since.mic_kept.settle(reading.mic);
    let camera = since.camera_kept.settle(reading.camera);
    OnAir {
        mic: uses(mic.as_deref().unwrap_or_default(), &mut since.mic, now_ms),
        camera: uses(
            camera.as_deref().unwrap_or_default(),
            &mut since.camera,
            now_ms,
        ),
        mic_muted: reading.mic_muted == Some(true),
        mic_unknown: mic.is_none(),
        camera_unknown: camera.is_none(),
    }
}

struct Shared {
    state: watch::Sender<OnAir>,
    watchers: watch::Sender<usize>,
    /// Whether a driver runs; set and cleared under this lock, as the network's is.
    running: Mutex<bool>,
    reader: Arc<dyn OnAirReader>,
}

/// The On air state of this PC, read while a device or the window watches it.
#[derive(Clone)]
pub struct OnAirService {
    shared: Arc<Shared>,
}

/// One watcher of On air, until it is dropped.
pub struct OnAirWatch {
    shared: Arc<Shared>,
}

impl Drop for OnAirWatch {
    fn drop(&mut self) {
        self.shared
            .watchers
            .send_modify(|count| *count = count.saturating_sub(1));
    }
}

impl OnAirService {
    /// The service that reads the PC with `reader`. Nothing is read until a watcher comes.
    pub fn new(reader: Arc<dyn OnAirReader>) -> Self {
        let (state, _) = watch::channel(OnAir::default());
        let (watchers, _) = watch::channel(0usize);
        Self {
            shared: Arc::new(Shared {
                state,
                watchers,
                running: Mutex::new(false),
                reader,
            }),
        }
    }

    /// Counts one watcher until the guard is dropped. The first one starts the reads.
    pub fn watch(&self) -> OnAirWatch {
        let mut running = lock(&self.shared.running);
        self.shared.watchers.send_modify(|count| *count += 1);
        if !*running {
            *running = true;
            tokio::spawn(drive(Arc::clone(&self.shared)));
        }
        OnAirWatch {
            shared: Arc::clone(&self.shared),
        }
    }

    /// The state as it is now; empty while nobody watches.
    pub fn latest(&self) -> OnAir {
        self.shared.state.borrow().clone()
    }

    /// The states as they change.
    pub fn subscribe(&self) -> watch::Receiver<OnAir> {
        self.shared.state.subscribe()
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Milliseconds since 1970 now.
fn now_ms() -> u64 {
    crate::usage::now_ms()
}

/// Waits until nobody watches.
pub(crate) async fn until_nobody(watchers: &mut watch::Receiver<usize>) {
    loop {
        if *watchers.borrow_and_update() == 0 {
            return;
        }
        if watchers.changed().await.is_err() {
            std::future::pending::<()>().await;
        }
    }
}

/// Reads while somebody watches, and ends when nobody does; the times of a watch are kept for that
/// watch only.
async fn drive(shared: Arc<Shared>) {
    let mut watchers = shared.watchers.subscribe();
    loop {
        let mut since = Since::default();
        loop {
            let reading = tokio::select! {
                biased;
                () = until_nobody(&mut watchers) => break,
                reading = shared.reader.read() => reading,
            };
            let next = on_air_of(reading, now_ms(), &mut since);
            shared.state.send_if_modified(|current| {
                if *current == next {
                    false
                } else {
                    *current = next;
                    true
                }
            });
            tokio::select! {
                biased;
                () = until_nobody(&mut watchers) => break,
                () = sleep(EVERY) => {}
            }
        }
        shared.state.send_replace(OnAir::default());
        let mut running = lock(&shared.running);
        if *watchers.borrow() == 0 {
            *running = false;
            return;
        }
    }
}

/// Reads this PC: the programs of its list that record from the mic or have a camera open, and the
/// mic's mute. The list of programs is read again after a minute.
pub struct NativeReader {
    macros: MacroService,
    programs: tokio::sync::Mutex<Option<(Instant, Vec<Program>)>>,
}

impl NativeReader {
    pub fn new(macros: MacroService) -> Self {
        Self {
            macros,
            programs: tokio::sync::Mutex::new(None),
        }
    }

    async fn programs(&self) -> Vec<Program> {
        let mut known = self.programs.lock().await;
        if let Some((at, list)) = known.as_ref()
            && at.elapsed() < PROGRAMS_EVERY
        {
            return list.clone();
        }
        // Reading the programs' files: off the threads that serve the devices.
        let list = tokio::task::spawn_blocking(programs::without_icons)
            .await
            .unwrap_or_default();
        *known = Some((Instant::now(), list.clone()));
        list
    }
}

/// The cameras in use now, each as its name is shown: on Linux by the processes that hold a camera
/// device, on Windows by the desktop and store programs of the privacy settings. None where that cannot
/// be read.
async fn cameras_now(programs: &[Program]) -> Option<Vec<String>> {
    #[cfg(target_os = "linux")]
    {
        let programs = programs.to_vec();
        let holders = tokio::task::spawn_blocking(move || {
            programs::look::tasks::read_tasks(std::path::Path::new("/proc")).map(|tasks| {
                programs::look::tasks::camera_holders(&tasks, &programs, std::process::id())
            })
        })
        .await
        .ok()
        .flatten()?;
        Some(
            holders
                .iter()
                .map(|(process, listed)| camera::holder_label(process, listed.as_deref()))
                .collect(),
        )
    }
    #[cfg(windows)]
    {
        let cameras = tokio::task::spawn_blocking(camera::windows_cameras)
            .await
            .ok()
            .flatten()?;
        Some(
            cameras
                .iter()
                .map(|camera| camera::shown_name(camera, programs))
                .collect(),
        )
    }
    #[cfg(not(any(target_os = "linux", windows)))]
    {
        let _ = programs;
        None
    }
}

#[async_trait]
impl OnAirReader for NativeReader {
    async fn read(&self) -> Reading {
        let programs = self.programs().await;
        let look = programs::look::look(&programs).await;
        // The recordings that could not be read in this look are not known: no list.
        let mic = if look.unread.contains(&Way::Records) {
            None
        } else {
            let names: Vec<String> = look
                .seen
                .iter()
                .filter(|seen| seen.way == Way::Records && !is_own(&seen.name))
                .map(|seen| seen.shown.clone())
                .collect();
            Some(without_own(names))
        };
        let camera = cameras_now(&programs).await.map(without_own);
        let mic_muted = match self.macros.state_probes() {
            Some(probes) => probes.muted(Side::Mic, None).await,
            None => None,
        };
        Reading {
            mic,
            camera,
            mic_muted,
        }
    }
}

/// The pretended On air of a dev host: a program that talks on the mic and one with a camera. The
/// mute is the pretended one of the dev host's mic.
pub struct PretendReader {
    macros: MacroService,
}

impl PretendReader {
    pub fn new(macros: MacroService) -> Self {
        Self { macros }
    }
}

#[async_trait]
impl OnAirReader for PretendReader {
    async fn read(&self) -> Reading {
        let mic_muted = match self.macros.state_probes() {
            Some(probes) => probes.muted(Side::Mic, None).await,
            None => None,
        };
        Reading {
            mic: Some(vec!["Discord".to_string()]),
            camera: Some(vec!["Chrome".to_string()]),
            mic_muted,
        }
    }
}
