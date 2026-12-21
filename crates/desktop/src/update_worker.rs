//! Background update work for the window. One thread owns a small Tokio runtime
//! and answers commands from the window; it also runs an automatic check when
//! the window's switch allows it. The window only sends and polls channels.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::Duration;

use deck_host::update::{
    CheckMode, CheckOutcome, DownloadProgress, UpdateChecker, UpdateError, UpdateInfo, Verified,
    replace_appimage,
};

/// How often the worker wakes to consider an automatic check. The host library
/// allows one automatic check per 24 hours, so most wake-ups make no request.
pub const AUTO_TICK: Duration = Duration::from_secs(60 * 60);

pub enum Command {
    /// A check the person asked for.
    CheckNow,
    /// Download and verify `asset` from `info` into `target`. Installs nothing.
    Download {
        info: UpdateInfo,
        asset: String,
        target: PathBuf,
    },
    /// Put a verified AppImage in place of `appimage`, keeping the old file.
    InstallAppImage {
        verified: Verified,
        appimage: PathBuf,
    },
}

pub enum Event {
    Checked {
        manual: bool,
        result: Result<CheckOutcome, UpdateError>,
    },
    Progress(DownloadProgress),
    Downloaded(Result<Verified, UpdateError>),
    /// The AppImage replacement finished; the path is the kept previous file.
    Installed(Result<PathBuf, UpdateError>),
}

pub struct UpdateWorker {
    commands: Sender<Command>,
    events: Receiver<Event>,
}

impl UpdateWorker {
    /// Starts the worker. `auto` is read before each automatic check, so the
    /// window can switch automatic checks off or on without restarting it.
    pub fn spawn(data_dir: PathBuf, auto: Arc<AtomicBool>) -> Option<Self> {
        let (commands, command_rx) = mpsc::channel::<Command>();
        let (event_tx, events) = mpsc::channel::<Event>();
        std::thread::Builder::new()
            .name("deck-update-check".to_string())
            .spawn(move || run(&data_dir, &auto, &command_rx, &event_tx))
            .ok()?;
        Some(Self { commands, events })
    }

    pub fn send(&self, command: Command) {
        // A dead worker has nothing to answer; the window keeps its last state.
        let _ = self.commands.send(command);
    }

    /// Every event that arrived since the last call.
    pub fn drain(&self) -> Vec<Event> {
        self.events.try_iter().collect()
    }
}

fn run(
    data_dir: &std::path::Path,
    auto: &AtomicBool,
    commands: &Receiver<Command>,
    events: &Sender<Event>,
) {
    let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    else {
        return;
    };
    let checker = UpdateChecker::new(data_dir);
    let mut wait = Duration::ZERO;
    loop {
        match commands.recv_timeout(wait) {
            Ok(Command::CheckNow) => {
                let result = match &checker {
                    Ok(checker) => runtime.block_on(checker.check(CheckMode::Manual)),
                    Err(error) => Err(error.clone()),
                };
                let _ = events.send(Event::Checked {
                    manual: true,
                    result,
                });
            }
            Ok(Command::Download {
                info,
                asset,
                target,
            }) => {
                let result = match &checker {
                    Ok(checker) => {
                        let progress_tx = events.clone();
                        runtime.block_on(checker.download_verified(
                            &info,
                            &asset,
                            &target,
                            move |progress| {
                                let _ = progress_tx.send(Event::Progress(progress));
                            },
                        ))
                    }
                    Err(error) => Err(error.clone()),
                };
                let _ = events.send(Event::Downloaded(result));
            }
            Ok(Command::InstallAppImage { verified, appimage }) => {
                let _ = events.send(Event::Installed(replace_appimage(&verified, &appimage)));
            }
            Err(RecvTimeoutError::Timeout) => {
                if let Ok(checker) = &checker
                    && auto.load(Ordering::Relaxed)
                {
                    let result = runtime.block_on(checker.check(CheckMode::Automatic));
                    let _ = events.send(Event::Checked {
                        manual: false,
                        result,
                    });
                }
            }
            Err(RecvTimeoutError::Disconnected) => return,
        }
        wait = AUTO_TICK;
    }
}
