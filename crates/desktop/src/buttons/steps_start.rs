//! A button of several steps is started without waiting for the host. Its checks and its start
//! run on the host's runtime, and the window takes the answer in a later frame, while "One moment"
//! stands in place of Try it. Forgetting a start (the sheet closes, or the column shows another
//! button) ends a run that had already started.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use deck_host::macros::{MacroDefinition, MacroError, MacroService};
use eframe::egui::Context;
use tokio::runtime::Handle;

/// The answer of a start: the run it began, or why it did not begin.
type Answer = Result<String, MacroError>;

struct Inner {
    /// The answer, until the window takes it.
    reply: Mutex<Option<Answer>>,
    /// Set when the start is forgotten: a run that starts after that is ended at once.
    cancelled: AtomicBool,
    service: MacroService,
}

/// A start on its way, shared with the task that makes it.
#[derive(Clone)]
pub struct Start(Arc<Inner>);

impl std::fmt::Debug for Start {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Start")
    }
}

impl PartialEq for Start {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Starts the steps of `definition` on `runtime`: they are checked as a press checks them, and
/// `ctx` wakes the window when the answer is in.
pub fn begin(
    runtime: &Handle,
    service: MacroService,
    definition: MacroDefinition,
    confirmed: bool,
    ctx: Context,
) -> Start {
    let inner = Arc::new(Inner {
        reply: Mutex::new(None),
        cancelled: AtomicBool::new(false),
        service: service.clone(),
    });
    let shared = Arc::clone(&inner);
    runtime.spawn(async move {
        let answer = service
            .try_steps(definition, confirmed)
            .await
            .map(|ack| ack.run_id);
        let mut slot = lock(&shared.reply);
        if shared.cancelled.load(Ordering::SeqCst) {
            // Forgotten meanwhile: a run that began is ended, and nothing is kept.
            if let Ok(run_id) = &answer {
                shared.service.stop_run(run_id);
            }
        } else {
            *slot = Some(answer);
        }
        drop(slot);
        ctx.request_repaint();
    });
    Start(inner)
}

impl Start {
    /// The answer, once it is in. It is taken once.
    pub fn poll(&self) -> Option<Answer> {
        lock(&self.0.reply).take()
    }

    /// The start is forgotten: a run that has begun is ended, and one that begins later is too.
    pub fn cancel(&self) {
        let mut slot = lock(&self.0.reply);
        self.0.cancelled.store(true, Ordering::SeqCst);
        if let Some(Ok(run_id)) = slot.take() {
            self.0.service.stop_run(&run_id);
        }
    }
}
