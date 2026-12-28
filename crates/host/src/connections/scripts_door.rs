//! The door of the person's own scripts on Windows: `drawerdeck alert` reaches the running app
//! over loopback, as Codex's hook does, its port and secret in `alert-door.json` in the data
//! folder. The door is open only while the connection "Your own scripts" is on. The words go to
//! the same service as on Linux (`alerts::service::script_alert`), which cleans them and counts
//! the minute. Nothing here runs on Linux, where the session bus does this.

use std::future::Future;
use std::io;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use serde_json::{Value, json};

use crate::asks::listen::{self, AskFn, Reply};
use crate::connections::scripts::{NO_ANSWER_LINE, NOT_RUNNING_OR_OFF_LINE, TAKEN_LINE};
use crate::local_hook;

/// The one path `drawerdeck alert` calls.
pub const PATH: &str = "/scripts/alert";
/// The file that keeps the port and the secret, owner-only, in the data folder.
pub const ADDRESS_FILE: &str = "alert-door.json";
/// How long `drawerdeck alert` waits for the app.
const WAIT: Duration = Duration::from_secs(2);

/// The words of the body the command sends; none when it is not right.
fn words_of(body: &[u8]) -> String {
    serde_json::from_slice::<Value>(body)
        .ok()
        .and_then(|value| value.get("words")?.as_str().map(str::to_string))
        .unwrap_or_default()
}

/// The answer to one alert: whether it was taken, and the line to say. The words are never in it.
fn answer(body: &[u8]) -> String {
    let (taken, line) = match crate::alerts::service::script_alert(&words_of(body)) {
        Ok(()) => (true, TAKEN_LINE),
        Err(line) => (false, line),
    };
    json!({"taken": taken, "line": line}).to_string()
}

fn handler() -> AskFn {
    Arc::new(move |body: Vec<u8>, _closed| {
        let reply: Pin<Box<dyn Future<Output = Reply> + Send>> =
            Box::pin(async move { Some(answer(&body)) });
        reply
    })
}

/// The running door: a listener on loopback, and the address file that the command reads. The
/// file is removed when this is dropped, and the listener stops with it.
pub struct ScriptDoor {
    _listener: listen::Listener,
    file: PathBuf,
}

impl ScriptDoor {
    pub async fn start(data_dir: &Path) -> io::Result<Self> {
        let secret = local_hook::random_secret();
        let listener = listen::start_path(PATH, None, secret.clone(), handler()).await?;
        let file = data_dir.join(ADDRESS_FILE);
        local_hook::write_address(&file, listener.addr.port(), &secret)?;
        Ok(Self {
            _listener: listener,
            file,
        })
    }
}

impl Drop for ScriptDoor {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.file);
    }
}

/// The door as the connection "Your own scripts" has it: open while it is on, and shut when it
/// is switched off or the app ends.
pub struct ScriptDoorSwitch {
    data_dir: PathBuf,
    runtime: tokio::runtime::Handle,
    /// Whether the connection is on now: a start that ends after a switch off does not open.
    wanted: AtomicBool,
    /// Whether a start is on its way.
    starting: AtomicBool,
    door: Mutex<Option<ScriptDoor>>,
}

impl ScriptDoorSwitch {
    pub fn new(data_dir: PathBuf, runtime: tokio::runtime::Handle) -> Self {
        Self {
            data_dir,
            runtime,
            wanted: AtomicBool::new(false),
            starting: AtomicBool::new(false),
            door: Mutex::new(None),
        }
    }

    fn door(&self) -> MutexGuard<'_, Option<ScriptDoor>> {
        self.door
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
    }

    /// Opens the door when `on`, and shuts it otherwise.
    pub fn set_on(self: &Arc<Self>, on: bool) {
        self.wanted.store(on, Ordering::SeqCst);
        if !on {
            self.door().take();
            return;
        }
        if self.door().is_some() || self.starting.swap(true, Ordering::SeqCst) {
            return;
        }
        let this = Arc::clone(self);
        self.runtime.spawn(async move {
            let started = ScriptDoor::start(&this.data_dir).await;
            this.starting.store(false, Ordering::SeqCst);
            if let Ok(door) = started {
                let mut slot = this.door();
                if this.wanted.load(Ordering::SeqCst) {
                    *slot = Some(door);
                }
            }
        });
    }
}

/// The command's side: sends the words to the running app and returns its answer, whether the
/// alert was taken and the line to say. The error is the line to say.
pub fn send(data_dir: &Path, words: &str) -> Result<(bool, String), String> {
    // No address file: the app is not running, or its door is shut because the connection is off.
    let Some((port, secret)) = local_hook::read_address(&data_dir.join(ADDRESS_FILE)) else {
        return Err(NOT_RUNNING_OR_OFF_LINE.to_string());
    };
    let body = json!({"words": words}).to_string();
    let reply = local_hook::ask(PATH, port, &secret, body.as_bytes(), WAIT)
        .ok_or_else(|| NO_ANSWER_LINE.to_string())?;
    let value: Value = serde_json::from_slice(&reply).map_err(|_| NO_ANSWER_LINE.to_string())?;
    let taken = value.get("taken").and_then(Value::as_bool);
    let line = value.get("line").and_then(Value::as_str);
    match (taken, line) {
        (Some(taken), Some(line)) => Ok((taken, line.to_string())),
        _ => Err(NO_ANSWER_LINE.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_words_are_read_from_the_body_and_nothing_else_is() {
        assert_eq!(words_of(br#"{"words":"Backup is done"}"#), "Backup is done");
        assert_eq!(words_of(b"not json"), "");
        assert_eq!(words_of(br#"{"words":5}"#), "");
    }

    #[test]
    fn without_an_address_file_the_app_is_not_running_or_its_scripts_are_off() {
        let dir = tempfile::tempdir().expect("temp dir");
        assert_eq!(
            send(dir.path(), "Backup is done"),
            Err(NOT_RUNNING_OR_OFF_LINE.to_string())
        );
    }
}
