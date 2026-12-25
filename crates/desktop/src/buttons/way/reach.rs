//! What this PC can do with one program, as the way offers it: pressing keys in
//! one program (needs the desk that brings a program forward, KWin on Linux), and
//! muting one program's mic (needs its recordings to be read). Two answers, asked
//! in the background when a way opens or another button is chosen. A "works" is
//! kept; a "no" is asked again after `RETRY`. Nothing is offered until its answer
//! says it works; a frame never waits for an answer.

#[cfg(test)]
use std::cell::Cell;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use deck_host::levels::Offers;
use deck_host::levels::few::Offered;
use deck_host::macros::program_keys;
use eframe::egui::Context;

/// What a probe found: not asked yet or still going, it works, or it does not.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Answer {
    #[default]
    Unknown,
    Works,
    Fails,
}

/// What this PC offers when nothing is known yet: no level at all.
pub const NOT_OFFERED: Offers = Offers {
    pc: false,
    mic: false,
    program: false,
    light: false,
    keys: false,
    few: false,
};

/// What the way may offer: keys in one program, a mic of one program, and the
/// levels this PC offers (`LevelService::offers`; nothing is offered until it is known).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Reach {
    pub keys: bool,
    pub mic: bool,
    pub levels: Offers,
}

impl Reach {
    /// Keys and a mic are offered only when their answers say they work; an answer
    /// that is not known yet is no.
    pub fn from_answers(keys: Answer, mic: Answer) -> Self {
        Self {
            keys: keys == Answer::Works,
            mic: mic == Answer::Works,
            levels: NOT_OFFERED,
        }
    }
}

/// How long a "no" waits before it is asked again.
pub const RETRY: Duration = Duration::from_secs(10);

/// One of the two answers: what it is, and when it was last asked.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Kind {
    answer: Answer,
    asked: Option<Instant>,
}

/// The answers, kept for the life of the app, and whether a probe is going.
#[derive(Debug, Default)]
struct State {
    keys: Kind,
    mic: Kind,
    running: bool,
}

static STATE: Mutex<State> = Mutex::new(State {
    keys: Kind {
        answer: Answer::Unknown,
        asked: None,
    },
    mic: Kind {
        answer: Answer::Unknown,
        asked: None,
    },
    running: false,
});

fn state() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Whether a probe is due now: never while one is going, never again for an answer
/// that works, and otherwise when it was never asked or was last asked at least
/// `RETRY` ago. Pure: the time is given to it.
pub fn due(answer: Answer, asked: Option<Instant>, running: bool, now: Instant) -> bool {
    if running || answer == Answer::Works {
        return false;
    }
    match asked {
        None => true,
        Some(at) => now.saturating_duration_since(at) >= RETRY,
    }
}

/// The keys and the mic answers as they are now.
pub fn answers_now() -> (Answer, Answer) {
    let state = state();
    (state.keys.answer, state.mic.answer)
}

/// The levels this PC offers, as the window last read them. Set every frame, so
/// that a kind that is asked again shows when it works.
static OFFERS: Mutex<Option<Offers>> = Mutex::new(None);

/// Keeps what this PC offers for the way (None: not known yet).
pub fn set_offers(offers: Option<Offers>) {
    *OFFERS.lock().unwrap_or_else(PoisonError::into_inner) = offers;
}

/// The outputs the sound server lists, as the window last read them (None: not known,
/// or not asked: only a way that is open asks). The tile of "Speakers or headset" is
/// offered from them (`few_pick::offered`).
static OUTPUTS: Mutex<Option<Vec<Offered>>> = Mutex::new(None);

/// Keeps the outputs the way may offer (None: not known now).
pub fn set_outputs(outputs: Option<Vec<Offered>>) {
    *OUTPUTS.lock().unwrap_or_else(PoisonError::into_inner) = outputs;
}

/// The outputs the way may choose from now, as the window last read them.
pub fn outputs() -> Option<Vec<Offered>> {
    OUTPUTS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
}

/// What the way may offer now.
pub fn now() -> Reach {
    #[cfg(test)]
    if let Some(reach) = TEST_ANSWER.with(Cell::get) {
        return reach;
    }
    let (keys, mic) = answers_now();
    let mut levels = OFFERS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .unwrap_or_default();
    // "Speakers or headset" is offered only where the listed outputs allow a choice.
    levels.few = outputs().is_some_and(|listed| super::few_pick::offered(&listed));
    Reach {
        levels,
        ..Reach::from_answers(keys, mic)
    }
}

/// Gives the tests of this thread the answers they ask for: each test has its own
/// thread, so the answers of one test never reach another.
#[cfg(test)]
pub fn answer_for_this_test(reach: Reach) {
    TEST_ANSWER.with(|cell| cell.set(Some(reach)));
}

#[cfg(test)]
thread_local! {
    static TEST_ANSWER: Cell<Option<Reach>> = const { Cell::new(None) };
}

/// Asks the probes that are due, in one background thread, one after the other;
/// the window goes on drawing meanwhile. When the answers are in, the window is
/// asked to draw again. Called when a way opens and when another button is chosen.
pub fn ask_if_due(ctx: &Context) {
    let now = Instant::now();
    let (keys_due, mic_due) = {
        let mut state = state();
        let keys_due = due(state.keys.answer, state.keys.asked, state.running, now);
        let mic_due = due(state.mic.answer, state.mic.asked, state.running, now);
        if state.running || (!keys_due && !mic_due) {
            return;
        }
        if keys_due {
            state.keys.asked = Some(now);
        }
        if mic_due {
            state.mic.asked = Some(now);
        }
        state.running = true;
        (keys_due, mic_due)
    };
    let ctx = ctx.clone();
    let started = thread::Builder::new()
        .name("deck-reach".to_string())
        .spawn(move || {
            let answers = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .ok()
                .map(|runtime| {
                    let keys = keys_due.then(|| runtime.block_on(probe_keys()));
                    let mic = mic_due.then(|| runtime.block_on(probe_mic()));
                    (keys, mic)
                });
            let mut state = state();
            if let Some((keys, mic)) = answers {
                if let Some(keys) = keys {
                    state.keys.answer = keys;
                }
                if let Some(mic) = mic {
                    state.mic.answer = mic;
                }
            }
            state.running = false;
            drop(state);
            ctx.request_repaint();
        });
    if started.is_err() {
        // The thread did not start: nothing is going, and the kinds are asked again after the wait.
        state().running = false;
    }
}

/// The keys answer: the desk answers when it can list the windows.
async fn probe_keys() -> Answer {
    let Some(desk) = program_keys::this_pc_desk() else {
        return Answer::Fails;
    };
    match desk.windows().await {
        Ok(_) => Answer::Works,
        Err(_) => Answer::Fails,
    }
}

/// The mic answer: the PC's recordings can be read.
async fn probe_mic() -> Answer {
    match deck_host::programs::mic_users(&[]).await {
        Some(_) => Answer::Works,
        None => Answer::Fails,
    }
}

#[cfg(test)]
#[path = "reach_tests.rs"]
mod tests;
