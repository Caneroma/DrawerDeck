//! The script of a script tile: the last line its script prints. It runs the way a check
//! runs (an owner-only file, the interpreter's own argv, the same environment, the file
//! removed at the end), only while a device watches the buttons. A run is at most 10
//! seconds; at most four run at once. The text of the script never leaves this module:
//! not to a device, not into a log, not into an error.

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use deck_protocol::InfoValue;
use tokio::sync::{Notify, Semaphore};
use tokio::time::Instant;

use super::values::{self, ScriptReading};
use crate::macros::info::InfoSpec;
use crate::macros::script::Interpreter;
use crate::macros::script_run::{self, Ended, Finished};
use crate::macros::service::script_process;

/// The most seconds a script may run; then its whole process tree is ended.
pub const LIMIT: Duration = Duration::from_secs(10);
/// The most scripts that run at once, for all the tiles together.
pub const AT_ONCE: usize = 4;
/// After this many failed tries in a row, a script runs every `FAILED_EVERY` only.
pub const FAILURES_BEFORE_SLOW: u32 = 3;
pub const FAILED_EVERY: Duration = Duration::from_secs(300);
/// The last of what a script printed that is read: the line is at the end.
const TAIL_BYTES: usize = 4096;

/// What makes a script the same one: a changed interpreter, text or interval starts anew.
#[derive(Clone, PartialEq, Eq)]
pub struct ScriptKey {
    interpreter: Interpreter,
    text: String,
    every: Duration,
}

impl ScriptKey {
    pub fn new(interpreter: Interpreter, text: String, every: Duration) -> Self {
        Self {
            interpreter,
            text,
            every,
        }
    }

    /// The key of a script tile; None for a tile that has no script.
    pub fn of(spec: &InfoSpec) -> Option<Self> {
        Some(Self::new(
            spec.interpreter?,
            spec.script.clone()?,
            Duration::from_secs(spec.every_secs()),
        ))
    }
}

/// The text is never shown, not even in a Debug output.
impl fmt::Debug for ScriptKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ScriptKey")
            .field("interpreter", &self.interpreter)
            .field("text", &"<hidden>")
            .field("every", &self.every)
            .finish()
    }
}

/// A script tile that is wanted now: its id, its key and its `warn_over`.
#[derive(Debug, Clone)]
pub struct Wanted {
    pub id: String,
    pub key: ScriptKey,
    pub warn_over: Option<u32>,
}

/// How one run ended.
enum Outcome {
    /// It ended well and printed this line.
    Good(String),
    /// It ended badly, or printed no line.
    Failed,
    /// It was ended from outside: no try, nothing changes.
    Stopped,
}

/// What is kept for one script tile.
struct Slot {
    key: ScriptKey,
    warn_over: Option<u32>,
    /// Counts the runs of this tile; a run that ends after its slot changed does nothing.
    generation: u64,
    /// Set while a run is going: it stops the run when notified.
    stop: Option<Arc<Notify>>,
    /// The start of the last run: the next one is counted from here.
    started: Option<Instant>,
    /// The last good line and the PC's time of its run.
    last: Option<(String, u64)>,
    failures: u32,
    last_try_ms: Option<u64>,
}

impl Slot {
    fn new(wanted: &Wanted) -> Self {
        Self {
            key: wanted.key.clone(),
            warn_over: wanted.warn_over,
            generation: 0,
            stop: None,
            started: None,
            last: None,
            failures: 0,
            last_try_ms: None,
        }
    }

    /// The time between two runs: the interval, or 5 minutes after failures in a row.
    fn interval(&self) -> Duration {
        if self.failures >= FAILURES_BEFORE_SLOW {
            FAILED_EVERY
        } else {
            self.key.every
        }
    }

    fn due(&self, now: Instant) -> bool {
        self.stop.is_none()
            && self
                .started
                .is_none_or(|at| now.saturating_duration_since(at) >= self.interval())
    }
}

#[derive(Default)]
struct Board {
    slots: HashMap<String, Slot>,
    /// Counts the changes of the values; the reader publishes when it moves.
    version: u64,
    /// The runs started so far, over all tiles: a run's generation is unique, so that a
    /// run of a slot that was replaced can never end into the new one.
    runs: u64,
}

struct Shared {
    board: Mutex<Board>,
    /// At most `AT_ONCE` runs hold a permit.
    permits: Arc<Semaphore>,
    /// The PC's time in milliseconds since 1970.
    clock: Box<dyn Fn() -> u64 + Send + Sync>,
    /// How long one run may take.
    limit: Duration,
    /// Woken when a run ends, so that the values are made again at once.
    changed: Notify,
}

/// The script tiles' runs and their last values. Kept by the info service; nothing runs
/// until `sync` is asked for a tile, and `stop_all` ends every run.
#[derive(Clone)]
pub struct ScriptRuns {
    shared: Arc<Shared>,
}

impl ScriptRuns {
    pub fn new(clock: Box<dyn Fn() -> u64 + Send + Sync>, limit: Duration) -> Self {
        Self {
            shared: Arc::new(Shared {
                board: Mutex::new(Board::default()),
                permits: Arc::new(Semaphore::new(AT_ONCE)),
                clock,
                limit,
                changed: Notify::new(),
            }),
        }
    }

    /// Brings the slots in line with the wanted tiles, and starts each run that is due.
    /// A tile that is not wanted any more is ended and forgotten.
    pub fn sync(&self, wanted: &[Wanted], now: Instant) {
        let mut board = lock(&self.shared.board);
        let before = board.slots.len();
        board.slots.retain(|id, slot| {
            let keep = wanted.iter().any(|tile| &tile.id == id);
            if !keep {
                stop(slot);
            }
            keep
        });
        let mut changed = board.slots.len() != before;
        for tile in wanted {
            match board.slots.get_mut(&tile.id) {
                Some(slot) if slot.key == tile.key => {
                    if slot.warn_over != tile.warn_over {
                        slot.warn_over = tile.warn_over;
                        changed = true;
                    }
                }
                Some(slot) => {
                    stop(slot);
                    *slot = Slot::new(tile);
                    changed = true;
                }
                None => {
                    board.slots.insert(tile.id.clone(), Slot::new(tile));
                    changed = true;
                }
            }
            let due = board.slots[&tile.id].due(now);
            if due {
                self.start(&mut board, &tile.id, now);
            }
        }
        if changed {
            board.version += 1;
        }
    }

    /// Starts the run of `id` now. It holds the slot's generation, so an older run that
    /// ends later does nothing.
    fn start(&self, board: &mut Board, id: &str, now: Instant) {
        let Some(slot) = board.slots.get_mut(id) else {
            return;
        };
        board.runs += 1;
        slot.generation = board.runs;
        let stop_it = Arc::new(Notify::new());
        slot.stop = Some(Arc::clone(&stop_it));
        slot.started = Some(now);
        let run = Run {
            runs: self.clone(),
            id: id.to_string(),
            generation: slot.generation,
            key: slot.key.clone(),
            stop: stop_it,
        };
        tokio::spawn(run.go());
    }

    /// The values of the script tiles as they are now, by tile id. A tile not tried yet
    /// has none.
    pub fn values(&self, offset_secs: i32) -> HashMap<String, InfoValue> {
        let board = lock(&self.shared.board);
        board
            .slots
            .iter()
            .filter_map(|(id, slot)| {
                let reading = ScriptReading {
                    last: slot.last.as_ref().map(|(line, at)| (line.as_str(), *at)),
                    failures: slot.failures,
                    last_try_ms: slot.last_try_ms,
                };
                values::script(&reading, slot.warn_over, offset_secs)
                    .map(|value| (id.clone(), value))
            })
            .collect()
    }

    /// Runs a script once for a preview, with the rules of a run: it holds one of the
    /// permits and ends at its limit or when `stop` is notified. Nothing is stored, and no
    /// other tile is touched.
    pub async fn once(
        &self,
        key: &ScriptKey,
        warn_over: Option<u32>,
        now_ms: u64,
        offset_secs: i32,
        stop: &Notify,
    ) -> Option<InfoValue> {
        let permit = Arc::clone(&self.shared.permits)
            .acquire_owned()
            .await
            .ok()?;
        let outcome = run_text(key, stop, self.shared.limit).await;
        drop(permit);
        let (line, failed) = match outcome {
            Outcome::Good(line) => (Some(line), false),
            Outcome::Failed => (None, true),
            Outcome::Stopped => return None,
        };
        let reading = ScriptReading {
            last: line.as_deref().map(|line| (line, now_ms)),
            failures: u32::from(failed),
            last_try_ms: failed.then_some(now_ms),
        };
        values::script(&reading, warn_over, offset_secs)
    }

    /// The permits not held by a run now: at most `AT_ONCE`. For tests only.
    #[cfg(test)]
    pub fn permits_free(&self) -> usize {
        self.shared.permits.available_permits()
    }

    /// Counts the changes of the values.
    pub fn version(&self) -> u64 {
        lock(&self.shared.board).version
    }

    /// Woken when a run has ended.
    pub fn changed(&self) -> &Notify {
        &self.shared.changed
    }

    /// Ends every run that is going, as the app does when nobody watches or when it quits.
    pub fn stop_all(&self) {
        let board = lock(&self.shared.board);
        for slot in board.slots.values() {
            stop(slot);
        }
    }

    fn record(&self, id: &str, generation: u64, outcome: Outcome) {
        let now = (self.shared.clock)();
        let mut board = lock(&self.shared.board);
        let mut changed = false;
        if let Some(slot) = board.slots.get_mut(id)
            && slot.generation == generation
        {
            slot.stop = None;
            match outcome {
                Outcome::Good(line) => {
                    slot.last = Some((line, now));
                    slot.failures = 0;
                    changed = true;
                }
                Outcome::Failed => {
                    slot.failures += 1;
                    slot.last_try_ms = Some(now);
                    changed = true;
                }
                // Ended from outside: no try, and the next watcher starts it at once.
                Outcome::Stopped => slot.started = None,
            }
        }
        if changed {
            board.version += 1;
        }
        drop(board);
        self.shared.changed.notify_one();
    }
}

/// Ends the run of a slot, if one is going.
fn stop(slot: &Slot) {
    if let Some(stop) = &slot.stop {
        stop.notify_one();
    }
}

/// One run of one script tile.
struct Run {
    runs: ScriptRuns,
    id: String,
    generation: u64,
    key: ScriptKey,
    stop: Arc<Notify>,
}

impl Run {
    async fn go(self) {
        let permit = {
            let permits = Arc::clone(&self.runs.shared.permits);
            tokio::select! {
                permit = permits.acquire_owned() => permit.ok(),
                () = self.stop.notified() => None,
            }
        };
        let outcome = match permit {
            Some(permit) => {
                let outcome = run_text(&self.key, &self.stop, self.runs.shared.limit).await;
                drop(permit);
                outcome
            }
            None => Outcome::Stopped,
        };
        self.runs.record(&self.id, self.generation, outcome);
    }
}

/// Runs a script's text once, as a check runs; the outcome is what it printed last.
async fn run_text(key: &ScriptKey, stop: &Notify, limit: Duration) -> Outcome {
    let run_id = uuid::Uuid::new_v4().to_string();
    let Ok((script_file, command)) = script_process(key.interpreter, &key.text, &run_id) else {
        return Outcome::Failed;
    };
    let finished =
        script_run::run(command, script_file.path(), Some(limit), stop, TAIL_BYTES).await;
    drop(script_file);
    match finished {
        Ok(Finished {
            ended: Ended::Stopped,
            ..
        }) => Outcome::Stopped,
        Ok(Finished {
            ended: Ended::ByItself(Ok(status)),
            stdout,
            ..
        }) if status.success() => match values::last_line(&stdout) {
            Some(line) => Outcome::Good(line),
            None => Outcome::Failed,
        },
        _ => Outcome::Failed,
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
#[path = "script_tests.rs"]
mod tests;
