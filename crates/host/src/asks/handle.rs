//! The window's handle for the asks: whether they are switched on (and why not, when they
//! could not be), switching them on and off, the devices that may answer, and the last five
//! answers. Switching on starts the local listener and writes the entry into Claude Code's
//! settings; switching off takes the entry out first, then stops the listener and ends the
//! asks that wait. The entry is the truth: after a restart the switch stands as the file has
//! it. Switches run one at a time, in the order asked. Nothing of an ask is logged.

use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use deck_protocol::Scope;
use rand::RngCore;
use tokio::sync::mpsc;

use super::claude_settings::{self, Change, Status};
use super::listen::PATH;
use super::service::{AskService, RecentAnswer};
use crate::server::DeviceAdmin;

/// The file in the data folder that keeps the listener's port.
pub const PORT_FILE: &str = "asks-port";

/// Whether the asks are on, for the window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SwitchState {
    Off {
        note: Option<&'static str>,
    },
    On {
        note: Option<&'static str>,
    },
    /// Switching on or off is under way.
    Working,
    /// The switch did not work: the sentence says why.
    Refused(String),
}

/// A paired device as the asks list it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AskDevice {
    pub id: String,
    pub name: String,
    pub chats: bool,
    pub answers: bool,
}

/// What a switch does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Job {
    On,
    Off,
    Resume,
}

/// The state, and how many switches are asked and not yet done.
struct Slot {
    state: SwitchState,
    queued: usize,
}

/// The window's handle for the asks. Cheap to clone.
#[derive(Clone)]
pub struct AskHandle {
    inner: Arc<Inner>,
}

struct Inner {
    service: AskService,
    devices: DeviceAdmin,
    slot: Arc<Mutex<Slot>>,
    jobs: mpsc::UnboundedSender<Job>,
}

/// What the worker needs to run a switch.
struct Worker {
    service: AskService,
    config_dir: PathBuf,
    data_dir: PathBuf,
}

impl AskHandle {
    /// Needs a running tokio runtime: switching on and off runs on it.
    pub fn new(
        service: AskService,
        devices: DeviceAdmin,
        config_dir: PathBuf,
        data_dir: PathBuf,
    ) -> Self {
        let (jobs, received) = mpsc::unbounded_channel();
        let slot = Arc::new(Mutex::new(Slot {
            state: SwitchState::Off { note: None },
            queued: 0,
        }));
        let worker = Worker {
            service: service.clone(),
            config_dir,
            data_dir,
        };
        tokio::runtime::Handle::current().spawn(run_jobs(received, worker, Arc::clone(&slot)));
        Self {
            inner: Arc::new(Inner {
                service,
                devices,
                slot,
                jobs,
            }),
        }
    }

    /// The state now.
    pub fn state(&self) -> SwitchState {
        lock(&self.inner.slot).state.clone()
    }

    /// Switches the asks on or off. The work runs in the background, after the switches asked
    /// before it; the state says how it ended.
    pub fn set_on(&self, on: bool) {
        self.ask(if on { Job::On } else { Job::Off });
    }

    /// After a restart: the switch stands as the settings file has it. Our entry there keeps
    /// the listener on its port and secret, without writing the file again; a taken port gets a
    /// new entry, as switching on does; no entry means off.
    pub fn resume(&self) {
        self.ask(Job::Resume);
    }

    fn ask(&self, job: Job) {
        {
            let mut slot = lock(&self.inner.slot);
            slot.queued += 1;
            slot.state = SwitchState::Working;
        }
        // The worker runs as long as a handle does, so the job is always taken.
        let _ = self.inner.jobs.send(job);
    }

    /// Every paired device, with whether it may see and answer the asks.
    pub fn devices(&self) -> Vec<AskDevice> {
        self.inner
            .devices
            .paired_devices()
            .into_iter()
            .map(|device| AskDevice {
                id: device.id,
                name: device.name,
                chats: device.chats_read,
                answers: device.answers,
            })
            .collect()
    }

    /// Gives a device the right to answer, or takes it away. A device gets it only with the
    /// AI chats right, and keeps the other rights it has.
    pub fn set_device(&self, device: &str, answers: bool) -> Result<(), String> {
        let known = self
            .inner
            .devices
            .paired_devices()
            .into_iter()
            .find(|candidate| candidate.id == device)
            .ok_or_else(|| "That device is not paired.".to_string())?;
        if answers && !known.chats_read {
            return Err("Give this device the AI chats right first.".to_string());
        }
        self.inner
            .devices
            .set_rights(device, &[(Scope::ChatsAnswer, answers)])
            .map(|_| ())
            .map_err(|_| "The device's rights could not be saved.".to_string())
    }

    /// The last five answers, oldest first.
    pub fn recent(&self) -> Vec<RecentAnswer> {
        self.inner.service.recent()
    }
}

/// Runs the switches one after another, in the order they were asked. The state is written
/// when the last one asked is done.
async fn run_jobs(
    mut received: mpsc::UnboundedReceiver<Job>,
    worker: Worker,
    slot: Arc<Mutex<Slot>>,
) {
    while let Some(job) = received.recv().await {
        let state = match job {
            Job::On => switch_on(&worker).await,
            Job::Off => switch_off(&worker),
            Job::Resume => resume(&worker).await,
        };
        let mut slot = lock(&slot);
        slot.queued = slot.queued.saturating_sub(1);
        if slot.queued == 0 {
            slot.state = state;
        }
    }
}

async fn switch_on(worker: &Worker) -> SwitchState {
    let secret = random_secret();
    let port_file = worker.data_dir.join(PORT_FILE);
    let addr = match worker.service.listen(Some(port_file), secret.clone()).await {
        Ok(addr) => addr,
        Err(_) => {
            return SwitchState::Refused(
                "The local address for the asks could not be opened.".to_string(),
            );
        }
    };
    let url = format!("http://127.0.0.1:{}{PATH}", addr.port());
    let path = claude_settings::settings_path(&worker.config_dir);
    match claude_settings::apply(&path, &Change::On { url, secret }) {
        Ok(()) => match claude_settings::read_status(&path, None) {
            Status::On { note } | Status::Off { note } => SwitchState::On { note },
            Status::Refused(line) => {
                worker.service.stop_listening();
                SwitchState::Refused(line)
            }
        },
        Err(error) => {
            worker.service.stop_listening();
            SwitchState::Refused(error.sentence())
        }
    }
}

async fn resume(worker: &Worker) -> SwitchState {
    let path = claude_settings::settings_path(&worker.config_dir);
    match claude_settings::read_status(&path, None) {
        Status::Refused(line) => SwitchState::Refused(line),
        Status::Off { note } => {
            worker.service.stop_listening();
            SwitchState::Off { note }
        }
        Status::On { note } => {
            if let Some((port, secret)) = claude_settings::our_entry(&path)
                && worker.service.listen_at(port, secret).await.is_ok()
            {
                return SwitchState::On { note };
            }
            // The port is taken, or the entry cannot be read: a new entry, as switching on writes.
            switch_on(worker).await
        }
    }
}

fn switch_off(worker: &Worker) -> SwitchState {
    let path = claude_settings::settings_path(&worker.config_dir);
    // The entry goes first, so that Claude Code stops asking before the listener stops.
    let removed = claude_settings::apply(&path, &Change::Off);
    worker.service.stop_listening();
    worker.service.close();
    match removed {
        Ok(()) => SwitchState::Off { note: None },
        Err(error) => SwitchState::Refused(error.sentence()),
    }
}

fn random_secret() -> String {
    let mut bytes = [0u8; 32];
    rand::rngs::OsRng.fill_bytes(&mut bytes);
    hex::encode(bytes)
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The folder of Claude Code's settings: `CLAUDE_CONFIG_DIR`, or `~/.claude`.
pub fn default_config_dir() -> Option<PathBuf> {
    std::env::var_os("CLAUDE_CONFIG_DIR")
        .map(PathBuf::from)
        .or_else(|| dirs::home_dir().map(|home| home.join(".claude")))
}
