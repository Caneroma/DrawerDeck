//! What a wheel, a slider and one of a few show, and what a turn, a drag or a
//! press sends to the PC. Pure: the drawing and the runtime call these, and the
//! PC decides what happens. Nothing here names a program, a device or a key:
//! those stay on the PC.

use deck_host::levels::LevelError;
use deck_host::macros::MacroDefinition;
use deck_host::macros::level::{LevelHow, LevelOf};
use deck_protocol::{MacroState, SwitchState};
use eframe::egui::Key;

/// One step of a wheel: 2 % of its range.
pub const WHEEL_STEP: f64 = 0.02;
/// How far a wheel is dragged sideways for its whole range: 350 points.
pub const WHEEL_SPAN_PX: f32 = 350.0;
/// How far the wheel of keys is dragged sideways for one press: 7 points.
pub const KEY_STEP_PX: f32 = 7.0;
/// One notch of the mouse wheel is one step: 50 points of its delta, the size of a line.
pub const NOTCH: f32 = 50.0;

/// The kind of control a stored button is. A button of any other kind is None.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A wheel of the PC's level; `blind` is a wheel of keys, which has no number.
    Wheel {
        blind: bool,
    },
    Slider,
    /// One of a few, with this many outputs.
    Few(usize),
}

/// What kind of control a stored button is: a level's wheel or slider, a wheel of
/// keys, or one of a few. None for an ordinary button.
pub fn kind_of(def: &MacroDefinition) -> Option<Kind> {
    if let Some(few) = def.few.as_ref() {
        return Some(Kind::Few(few.outputs.len()));
    }
    let spec = def.level.as_ref()?;
    Some(match (spec.of, spec.how) {
        (LevelOf::Keys, _) => Kind::Wheel { blind: true },
        (_, LevelHow::Wheel) => Kind::Wheel { blind: false },
        (_, LevelHow::Slider) => Kind::Slider,
    })
}

/// What a control shows of the PC's state. Only `Level` has a number.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shown {
    /// Nothing has been read yet: no number, no word; nothing is claimed.
    Pending,
    /// The level now, from 0 to 1.
    Level(f64),
    /// A wheel of keys: it has no number, because the PC does not know how far it is.
    Blind,
    /// The program plays nothing now.
    NotPlaying,
    /// The PC has no such thing now.
    NotHere,
    /// The PC is asked but gave no number: the control is dimmed and says so.
    Unreadable,
}

impl Shown {
    /// The word on the control, when it says one.
    pub fn word(self) -> Option<&'static str> {
        match self {
            Shown::NotPlaying => Some("Not playing"),
            Shown::NotHere => Some("Not here"),
            Shown::Unreadable => None,
            _ => None,
        }
    }
}

/// The state of a wheel or a slider from its reading (None: none has come yet).
pub fn level_shown(reading: Option<&MacroState>) -> Shown {
    let Some(reading) = reading else {
        return Shown::Pending;
    };
    match reading.state() {
        SwitchState::Off => Shown::NotPlaying,
        SwitchState::Unknown => Shown::NotHere,
        SwitchState::On => match reading.value {
            Some(value) => Shown::Level(value.clamp(0.0, 1.0)),
            None => Shown::Unreadable,
        },
    }
}

/// What is shown of a control while the person turns it: the value they make
/// while a finger is on it, or while their last change is still with the PC;
/// otherwise what the PC has.
pub fn showing(holding: bool, sending: bool, local: f64, from_pc: Shown) -> Shown {
    if holding || sending {
        Shown::Level(local)
    } else {
        from_pc
    }
}

/// What a press, a drag or a key sends: one value, or steps of a wheel of keys,
/// or the number of an output of a button of one of a few.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Send {
    Level(f64),
    Steps(i32),
    Choice(u32),
}

/// Keeps the window's sends to the PC one at a time, newest value wins. A value
/// that comes while one is with the PC waits and goes when that one is answered;
/// steps of a wheel of keys add up while they wait, so none is lost.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Sender {
    in_flight: bool,
    waiting: Option<Send>,
}

impl Sender {
    /// Whether a send is with the PC now.
    pub fn sending(&self) -> bool {
        self.in_flight
    }

    /// The person made `what`: the send to make now, or None when it waits.
    pub fn offer(&mut self, what: Send) -> Option<Send> {
        if self.in_flight {
            self.waiting = Some(match (self.waiting, what) {
                (Some(Send::Steps(waiting)), Send::Steps(now)) => Send::Steps(waiting + now),
                (_, now) => now,
            });
            None
        } else {
            self.in_flight = true;
            Some(what)
        }
    }

    /// The PC answered the send in flight: the next one to make, if one waited.
    pub fn answered(&mut self) -> Option<Send> {
        match self.waiting.take() {
            Some(next) => Some(next),
            None => {
                self.in_flight = false;
                None
            }
        }
    }
}

/// The words for a change the PC did not make, in two words at most.
pub fn failure_words(error: &LevelError, few: bool) -> &'static str {
    match error {
        LevelError::NotPlaying => "Not playing",
        LevelError::NotThere if few => "Not connected",
        LevelError::NotThere => "Not here",
        LevelError::NotAllowed => "Not allowed yet. Allow it on the PC.",
        LevelError::Failed | LevelError::Invalid(_) => "Went wrong",
    }
}

/// How a control's word is drawn: a state (not playing, not here) in soft grey, a failure in coral, anything else in the text colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WordStyle {
    Plain,
    Soft,
    Bad,
}

/// The style of the word on a control: a failure says its word in coral, a state in soft grey.
pub fn word_style(shown: Shown, failed: bool) -> WordStyle {
    if failed {
        return WordStyle::Bad;
    }
    match shown {
        Shown::NotPlaying | Shown::NotHere => WordStyle::Soft,
        _ => WordStyle::Plain,
    }
}

/// How long without a scroll ends the holder of a scroll, in seconds.
pub const SCROLL_END_SECS: f64 = 0.3;

/// Who the mouse wheel's scroll belongs to: the deck's tray, or one wheel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scroller {
    Tray,
    Wheel(u64),
}

/// The holder of a mouse wheel's scroll across frames. A scroll that begins on the
/// tray keeps the tray while it goes on, even when a wheel comes under the pointer;
/// a scroll that begins over a wheel is that wheel's. Either ends after 300 ms
/// without a scroll.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ScrollOwner {
    owner: Option<Scroller>,
    last: f64,
}

impl ScrollOwner {
    /// This frame's owner of the scroll, at `now` seconds. `scrolling`: the wheel moved this frame.
    /// `allowed`: nothing covers the deck, no lifted control and no other layer is on top at the pointer.
    /// `under`: what the pointer is over (a wheel, or the tray); None outside the deck.
    pub fn take(
        &mut self,
        now: f64,
        scrolling: bool,
        allowed: bool,
        under: Option<Scroller>,
    ) -> Option<Scroller> {
        let active = self.owner.is_some() && now - self.last < SCROLL_END_SECS;
        if !scrolling {
            if !active {
                self.owner = None;
            }
            return if active { self.owner } else { None };
        }
        if !allowed {
            self.owner = None;
            return None;
        }
        if !active {
            self.owner = under;
        }
        self.last = now;
        self.owner
    }
}

/// The value a wheel has after `steps` steps from `value`.
pub fn wheel_after(value: f64, steps: i32) -> f64 {
    value + WHEEL_STEP * f64::from(steps)
}

/// The value of a wheel dragged `dx` points sideways from `start`.
pub fn wheel_after_drag(start: f64, dx: f32) -> f64 {
    start + f64::from(dx) / f64::from(WHEEL_SPAN_PX)
}

/// The value of a slider dragged to `x` on a track `width` points wide, with its
/// knob `knob` points wide: the knob's centre follows the pointer.
pub fn slider_at(x: f32, width: f32, knob: f32) -> f64 {
    let travel = (width - knob).max(1.0);
    f64::from(((x - knob / 2.0) / travel).clamp(0.0, 1.0))
}

/// A key on a slider or a wheel moves it: arrows by a small step, Page keys by a
/// fifth, Home and End to the ends.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Nudge {
    Small(i32),
    Page(i32),
    Home,
    End,
}

/// The value after a nudge from `value`, kept between 0 and 1.
pub fn slider_after(value: f64, nudge: Nudge) -> f64 {
    let next = match nudge {
        Nudge::Small(steps) => value + 0.05 * f64::from(steps),
        Nudge::Page(pages) => value + 0.2 * f64::from(pages),
        Nudge::Home => 0.0,
        Nudge::End => 1.0,
    };
    next.clamp(0.0, 1.0)
}

/// Steps of a wheel of keys for a sideways drag: the whole steps in `carry` plus
/// `dx`, and what is left over for the next move.
pub fn steps_after_drag(carry: f32, dx: f32) -> (i32, f32) {
    whole_steps(carry + dx, KEY_STEP_PX)
}

/// Steps of a wheel of keys for the mouse wheel's `delta`, with what is left over.
pub fn steps_after_notches(carry: f32, delta: f32) -> (i32, f32) {
    whole_steps(carry + delta, NOTCH)
}

/// The whole steps in `points` of `per_step` points, and the points left over (same sign).
fn whole_steps(points: f32, per_step: f32) -> (i32, f32) {
    let steps = (points / per_step).trunc();
    (steps as i32, points - steps * per_step)
}

/// The lamps of one of a few: the output `id` is lit when the PC has it chosen,
/// dimmed when the PC does not have it, and never lit when the PC's default is
/// another output.
pub fn output_lit(reading: Option<&MacroState>, id: u32) -> bool {
    reading.is_some_and(|reading| reading.chosen == Some(id))
}

/// Where a key goes while a control is in its place: to the deck (as it always
/// does), to the control while it has the keys, or the keys are given to it (Enter)
/// or taken back from it (Escape).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyRoute {
    Deck,
    Control,
    Give,
    Take,
}

/// The route of `key` on a control: `has_keys` is whether the control has the keys
/// now; `plain` is whether no Shift, Alt, Ctrl or Command is held.
pub fn key_route(covered: bool, has_keys: bool, key: Key, plain: bool) -> KeyRoute {
    if covered {
        // Behind a sheet or a menu a control gets no key, and the deck gets none either.
        return KeyRoute::Deck;
    }
    if has_keys {
        match key {
            Key::Escape => KeyRoute::Give,
            Key::ArrowLeft
            | Key::ArrowRight
            | Key::ArrowUp
            | Key::ArrowDown
            | Key::PageUp
            | Key::PageDown
            | Key::Home
            | Key::End => KeyRoute::Control,
            _ => KeyRoute::Deck,
        }
    } else if key == Key::Enter && plain {
        KeyRoute::Take
    } else {
        KeyRoute::Deck
    }
}

/// The steps a wheel takes for the keys pressed: Right and Up one step forward,
/// Left and Down one step back.
pub fn wheel_key_steps(pressed: &[Key]) -> i32 {
    pressed
        .iter()
        .map(|key| match key {
            Key::ArrowRight | Key::ArrowUp => 1,
            Key::ArrowLeft | Key::ArrowDown => -1,
            _ => 0,
        })
        .sum()
}

/// The nudge a slider takes for `key`: the arrows a small step, Page keys a fifth,
/// Home and End the ends.
pub fn slider_key(key: Key) -> Option<Nudge> {
    match key {
        Key::ArrowRight | Key::ArrowUp => Some(Nudge::Small(1)),
        Key::ArrowLeft | Key::ArrowDown => Some(Nudge::Small(-1)),
        Key::PageUp => Some(Nudge::Page(1)),
        Key::PageDown => Some(Nudge::Page(-1)),
        Key::Home => Some(Nudge::Home),
        Key::End => Some(Nudge::End),
        _ => None,
    }
}

/// The output a one-of-a-few chooses for `key`, from the output `current` (None when
/// none is chosen) of `count` outputs: Right and Down go to the next, Left and Up to
/// the one before, kept within the outputs. None for other keys.
pub fn few_key_choice(current: Option<u32>, count: usize, key: Key) -> Option<u32> {
    let step: i64 = match key {
        Key::ArrowRight | Key::ArrowDown => 1,
        Key::ArrowLeft | Key::ArrowUp => -1,
        _ => return None,
    };
    let last = count.max(1) as i64;
    let now = current.map_or(0, i64::from);
    let next = if current.is_none() && step > 0 {
        1
    } else {
        now + step
    };
    Some(next.clamp(1, last) as u32)
}

/// Whether an output of one of a few can be chosen now: not one the PC says is gone.
pub fn output_can_choose(reading: Option<&MacroState>, id: u32) -> bool {
    !reading.is_some_and(|reading| reading.gone.contains(&id))
}

#[cfg(test)]
#[path = "controls_tests.rs"]
mod tests;
