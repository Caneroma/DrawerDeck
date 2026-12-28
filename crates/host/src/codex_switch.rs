//! Codex's switch, for the chats: the hook's entry in Codex's hooks file, and the listener that the
//! entry's command asks. Switched on, the entry is written and the listener starts; switched off,
//! the entry is taken out and the listener stops. The command text does not change, so a start
//! that finds the entry goes on with the listener alone and Codex keeps its trust.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use crate::asks::listen::{AskFn, Reply};
use crate::asks::service::AskService;
use crate::chats::codex::{CodexBook, HookEvent};
use crate::codex_hook::CodexHook;
use crate::codex_hooks::{self, Change, HooksError, Status};

pub struct CodexSwitch {
    /// Codex's home folder: where `hooks.json` is.
    home: PathBuf,
    /// The runtime that runs the listener: a press does not wait for its start.
    runtime: tokio::runtime::Handle,
    /// Whether a start of the listener is on its way.
    starting: AtomicBool,
    /// The data folder: where the address file is.
    data_dir: PathBuf,
    book: Arc<CodexBook>,
    asks: AskService,
    hook: Mutex<Option<CodexHook>>,
}

impl CodexSwitch {
    pub fn new(
        home: PathBuf,
        data_dir: PathBuf,
        book: Arc<CodexBook>,
        asks: AskService,
        runtime: tokio::runtime::Handle,
    ) -> Self {
        Self {
            home,
            runtime,
            starting: AtomicBool::new(false),
            data_dir,
            book,
            asks,
            hook: Mutex::new(None),
        }
    }

    fn hook(&self) -> MutexGuard<'_, Option<CodexHook>> {
        self.hook
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
    }

    /// The state of the hooks file for the window.
    pub fn status(&self) -> Status {
        codex_hooks::read_status(&codex_hooks::hooks_path(&self.home))
    }

    /// Whether the listener runs now.
    pub fn listening(&self) -> bool {
        self.hook().is_some()
    }

    /// Switches on: the entry is written, then the listener starts on the runtime. Switched off,
    /// the listener stops and the entry is taken out.
    pub fn set_on(self: &Arc<Self>, on: bool, program: &Path) -> Result<(), String> {
        let path = codex_hooks::hooks_path(&self.home);
        if on {
            codex_hooks::apply(
                &path,
                &Change::On {
                    program: program.to_path_buf(),
                },
            )
            .map_err(|error: HooksError| error.sentence())?;
            self.spawn_listening();
            Ok(())
        } else {
            self.stop_listening();
            self.asks.set_codex_on(false);
            codex_hooks::apply(&path, &Change::Off).map_err(|error| error.sentence())
        }
    }

    /// Switches on and waits until the listener runs.
    pub async fn on(&self, program: PathBuf) -> Result<(), String> {
        codex_hooks::apply(
            &codex_hooks::hooks_path(&self.home),
            &Change::On { program },
        )
        .map_err(|error: HooksError| error.sentence())?;
        self.start_listening().await
    }

    /// Switches off: the listener stops, then the entry is taken out.
    pub fn off(&self) -> Result<(), String> {
        self.stop_listening();
        self.asks.set_codex_on(false);
        codex_hooks::apply(&codex_hooks::hooks_path(&self.home), &Change::Off)
            .map_err(|error| error.sentence())
    }

    /// Whether an event of Codex has come since the listener started (the trust is done).
    pub fn heard(&self) -> bool {
        self.book.heard()
    }

    /// Whether devices may answer Codex's asks now: the answer switch, which follows the rights.
    pub fn answers_on(&self) -> bool {
        self.asks.codex_on()
    }

    /// Sets the answer switch. Off, the waiting asks of Codex are dropped.
    pub fn set_answers(&self, on: bool) {
        self.asks.set_codex_on(on);
    }

    /// At start: the listener runs again when the entry is there.
    pub fn resume(self: &Arc<Self>) {
        if self.status() == Status::On {
            self.spawn_listening();
        }
    }

    fn spawn_listening(self: &Arc<Self>) {
        let this = Arc::clone(self);
        self.runtime.spawn(async move {
            let _ = this.start_listening().await;
        });
    }

    async fn start_listening(&self) -> Result<(), String> {
        // One start at a time: a second request while one runs is the same listener.
        if self.listening() || self.starting.swap(true, Ordering::SeqCst) {
            return Ok(());
        }
        let started = CodexHook::start(
            &self.data_dir,
            listener_handler(Arc::clone(&self.book), self.asks.clone()),
        )
        .await;
        self.starting.store(false, Ordering::SeqCst);
        let hook =
            started.map_err(|_| "The local address for Codex could not be opened.".to_string())?;
        *self.hook() = Some(hook);
        self.book.started();
        Ok(())
    }

    pub fn stop_listening(&self) {
        self.hook().take();
        self.book.stopped();
    }
}

/// The listener's handler: each event goes into the book; a permission request is asked of the
/// devices with the answer right when Codex's asks are on, and otherwise gets silence, so Codex
/// asks on the PC as before.
pub fn listener_handler(book: Arc<CodexBook>, asks: AskService) -> AskFn {
    Arc::new(move |body: Vec<u8>, closed| {
        let book = Arc::clone(&book);
        let asks = asks.clone();
        let reply: std::pin::Pin<Box<dyn std::future::Future<Output = Reply> + Send>> =
            Box::pin(async move {
                let event = serde_json::from_slice::<HookEvent>(&body).ok();
                if let Some(event) = &event {
                    book.record(event);
                }
                let reply = asks.ask_codex(body, closed).await;
                // An answer that was taken lets Codex go on: the chat works again at once.
                if let (Some(_), Some(event)) = (&reply, &event) {
                    book.answered(event);
                }
                reply
            });
        reply
    })
}

#[cfg(test)]
#[path = "codex_switch_tests.rs"]
mod tests;
