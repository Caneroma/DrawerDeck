//! "Show it once": the dialog's watching as a plain state machine. It takes the
//! looks of the PC in turn and says which card it is on: the switch that is on
//! at the start, turning it on, turning it off, the program that was found, the
//! programs that changed at once, or nothing seen. No clock and no window here:
//! the caller passes the time and the looks.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use deck_host::programs::Program;
use deck_host::programs::look::{self, Look, Seen, Verdict, Way};

/// The time the person has to do each part, and the time a change must stay to be certain.
pub const WAIT_SECS: f64 = 60.0;
pub const HOLD_SECS: f64 = 1.5;
/// Times of the window's clock are sums of frame steps: a tiny allowance keeps
/// a time of exactly the length given from being one rounding step short.
const ROUNDING: f64 = 1e-6;
/// How often the looks are read while the dialog is open.
const INTERVAL: Duration = Duration::from_millis(500);

/// The card the dialog is on.
#[derive(Clone, Debug, PartialEq)]
pub enum Stage {
    /// Before the first look at the PC: "Turn it on now" with the bar empty. The
    /// first look that can be read says which card comes next.
    Waiting,
    /// Something is on already: it must be turned off before the watching starts.
    OffFirst,
    /// "Turn it on now".
    TurnOn,
    /// "Now turn it off again": the change has been seen and held.
    TurnOff,
    /// The program that changed, as the watching found it.
    Found(Seen),
    /// Several programs changed at once, to be chosen from.
    Several(Vec<Seen>),
    /// Nothing was seen in time.
    Unseen,
}

/// The watching of one press: the look before, the looks since, and the card.
pub struct Session {
    stage: Stage,
    before: Option<Look>,
    log: Vec<Look>,
    /// When the current card began, on the window's clock.
    stage_at: f64,
    /// Since when the change that is seen now has been there.
    held_since: Option<f64>,
    /// The programs that changed when the card "Turn it on now" was left.
    on_seen: Vec<Seen>,
}

impl Session {
    /// A session that starts with the look of the PC as it is.
    pub fn new(now: f64) -> Self {
        Self {
            stage: Stage::Waiting,
            before: None,
            log: Vec::new(),
            stage_at: now,
            held_since: None,
            on_seen: Vec::new(),
        }
    }

    pub fn stage(&self) -> &Stage {
        &self.stage
    }

    /// How much of the time of the card is gone, from 0 to 1.
    pub fn fraction(&self, now: f64) -> f32 {
        if self.stage == Stage::Waiting {
            return 0.0;
        }
        ((now - self.stage_at) / WAIT_SECS).clamp(0.0, 1.0) as f32
    }

    /// "None of these": the card that says nothing could be seen.
    pub fn give_up(&mut self, now: f64) {
        self.begin(Stage::Unseen, now);
    }

    /// Back to the start, with the look of the PC taken again.
    pub fn restart(&mut self, now: f64) {
        *self = Self::new(now);
    }

    /// One look of the PC at `now`, seconds on the window's clock.
    pub fn feed(&mut self, now: f64, look: Look) {
        if !look::readable(&look) {
            return;
        }
        match self.stage.clone() {
            Stage::Waiting => {
                // The minute of the card begins with this look.
                self.begin(Stage::OffFirst, now);
                self.feed(now, look);
            }
            Stage::OffFirst => {
                if !on_now(&look) {
                    self.before = Some(look);
                    self.log.clear();
                    self.begin(Stage::TurnOn, now);
                }
            }
            Stage::TurnOn => self.watch_on(now, look),
            Stage::TurnOff => self.watch_off(now, look),
            Stage::Found(_) | Stage::Several(_) | Stage::Unseen => {}
        }
    }

    fn begin(&mut self, stage: Stage, now: f64) {
        self.stage = stage;
        self.stage_at = now;
        self.held_since = None;
    }

    fn watch_on(&mut self, now: f64, look: Look) {
        if passed(now, self.stage_at, WAIT_SECS) {
            self.begin(Stage::Unseen, now);
            return;
        }
        self.log.push(look);
        // A change counts when it is seen in two looks and is still there in the newest one.
        let seen: Vec<Seen> = match (self.before.as_ref(), self.log.last()) {
            (Some(before), Some(latest)) => look::appeared(before, &self.log)
                .into_iter()
                .filter(|change| present(latest, change))
                .collect(),
            _ => Vec::new(),
        };
        if seen.is_empty() {
            self.held_since = None;
            return;
        }
        let since = *self.held_since.get_or_insert(now);
        if passed(now, since, HOLD_SECS) {
            self.on_seen = seen;
            self.begin(Stage::TurnOff, now);
        }
    }

    fn watch_off(&mut self, now: f64, look: Look) {
        if passed(now, self.stage_at, WAIT_SECS) {
            self.begin(Stage::Unseen, now);
            return;
        }
        // A way that comes on while the change is watched joins the ones that must
        // go off, and the change is over as soon as one of them has gone.
        if let Some(before) = self.before.as_ref() {
            for seen in &look.seen {
                let new = !before.seen.iter().any(|old| look::same_program(old, seen));
                if new
                    && !self
                        .on_seen
                        .iter()
                        .any(|kept| look::same_program(kept, seen))
                {
                    self.on_seen.push(seen.clone());
                }
            }
        }
        let gone = self.on_seen.iter().any(|kept| !present(&look, kept));
        self.log.push(look.clone());
        if !gone {
            self.held_since = None;
            return;
        }
        let since = *self.held_since.get_or_insert(now);
        if !passed(now, since, HOLD_SECS) {
            return;
        }
        let Some(before) = self.before.as_ref() else {
            return;
        };
        let stage = match look::compare(before, &self.log, &look) {
            Verdict::One(seen) => Stage::Found(seen),
            Verdict::Several(seen) => Stage::Several(seen),
            Verdict::Nothing => Stage::Unseen,
        };
        self.begin(stage, now);
    }
}

/// Whether `secs` have passed from `since` to `now`.
fn passed(now: f64, since: f64, secs: f64) -> bool {
    now - since + ROUNDING >= secs
}

/// Whether the program of `change` is in `look`.
fn present(look: &Look, change: &Seen) -> bool {
    look.seen
        .iter()
        .any(|seen| look::same_program(seen, change))
}

/// Whether a recording, a camera or a sound is in use in this look: a switch that
/// is on already is turned off first.
fn on_now(look: &Look) -> bool {
    look.seen
        .iter()
        .any(|seen| matches!(seen.way, Way::Records | Way::Camera | Way::Plays))
}

/// How a way reads in a sentence: "uses the mic", "is running" and so on.
pub fn how_it_shows(way: Way) -> &'static str {
    match way {
        Way::Records => "uses the mic",
        Way::Camera => "uses the camera",
        Way::Running => "is running",
        Way::Plays => "plays sound",
    }
}

/// The sentence of a found program, with its name in quotes.
pub fn found_sentence(seen: &Seen) -> String {
    format!(
        "It is on while \"{}\" {}.",
        seen.shown,
        how_it_shows(seen.way)
    )
}

/// The looks of the PC as they come in: read on a thread of their own, twice a
/// second, while the dialog is open. Dropping them stops the thread.
pub struct Looks {
    rx: Receiver<Look>,
    stop: Arc<AtomicBool>,
}

impl Looks {
    /// Starts reading the looks of the PC, with the programs of its list.
    pub fn start(programs: Vec<Program>) -> Self {
        let (tx, rx) = channel();
        let stop = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&stop);
        // A thread that cannot start leaves the dialog waiting; Skip still leaves it.
        let _ = std::thread::Builder::new()
            .name("show-once-looks".into())
            .spawn(move || {
                let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                else {
                    return;
                };
                while !flag.load(Ordering::Relaxed) {
                    let look = runtime.block_on(look::look(&programs));
                    if tx.send(look).is_err() {
                        break;
                    }
                    std::thread::sleep(INTERVAL);
                }
            });
        Self { rx, stop }
    }

    /// Looks that were fed in by hand: for the tests of the window.
    #[cfg(test)]
    pub fn from_channel(rx: Receiver<Look>) -> Self {
        Self {
            rx,
            stop: Arc::new(AtomicBool::new(false)),
        }
    }

    /// The looks that have come in since the last call.
    pub fn take(&self) -> Vec<Look> {
        self.rx.try_iter().collect()
    }
}

impl Drop for Looks {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests;
