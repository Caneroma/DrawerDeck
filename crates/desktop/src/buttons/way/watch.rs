//! "Show on and off": the watch that finds the way a button knows that it is
//! on, as the pages of the sheet show it. The watch is the one of `show_once`
//! (`Session`, its cards and times); this file says what each card reads.
//! Nothing is stored here.

use std::fmt;

use crate::buttons::show_once::{self, Looks, Session, Stage};

/// The watch of one button: the watch of the PC, and the looks it reads. The
/// looks stop when the watch is dropped.
pub struct Teach {
    pub session: Session,
    looks: Looks,
}

impl fmt::Debug for Teach {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.debug_struct("Teach")
            .field("stage", self.session.stage())
            .finish_non_exhaustive()
    }
}

impl Teach {
    /// A watch that starts now, reading `looks`.
    pub fn start(now: f64, looks: Looks) -> Self {
        Self {
            session: Session::new(now),
            looks,
        }
    }

    /// Feeds the looks that came in since the last frame to the watch.
    pub fn feed(&mut self, now: f64) {
        for look in self.looks.take() {
            self.session.feed(now, look);
        }
    }

    /// The card the watch is on.
    pub fn stage(&self) -> &Stage {
        self.session.stage()
    }
}

/// The buttons a card has. Each one is the answer the watch takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    /// Leaves the switch remembering its last press.
    Skip,
    /// "Found it" is right: the switch is made with the way that was found.
    Good,
    /// Watches again from the start.
    TryAgain,
    /// "That is fine": the switch remembers its last press.
    Fine,
    /// None of the programs that changed is the one: nothing was seen.
    NoneOfThese,
}

/// The label of a button.
pub fn label(button: Button) -> &'static str {
    match button {
        Button::Skip => "Skip this",
        Button::Good => "Good",
        Button::TryAgain => "Try again",
        Button::Fine => "That is fine",
        Button::NoneOfThese => "None of these",
    }
}

/// The buttons of a card, in the order the keyboard goes. "Skip this" stands
/// only while the PC is being watched.
pub fn buttons(stage: &Stage) -> &'static [Button] {
    match stage {
        Stage::Waiting | Stage::OffFirst | Stage::TurnOn | Stage::TurnOff => &[Button::Skip],
        Stage::Found(_) => &[Button::Good],
        Stage::Several(_) => &[Button::NoneOfThese],
        Stage::Unseen => &[Button::TryAgain, Button::Fine],
    }
}

/// The heading of a card.
pub fn heading(stage: &Stage) -> &'static str {
    match stage {
        Stage::OffFirst => "Turn it off first, then we start.",
        Stage::Waiting | Stage::TurnOn => "Turn it on now",
        Stage::TurnOff => "Now turn it off again",
        Stage::Found(_) => "Found it",
        Stage::Several(_) => "Which one is it?",
        Stage::Unseen => "DrawerDeck cannot see it",
    }
}

/// The words under the heading of a card.
pub fn sub(stage: &Stage) -> String {
    match stage {
        Stage::OffFirst => "It is on now. DrawerDeck starts when nothing is on any more.".into(),
        Stage::Waiting | Stage::TurnOn => "The way you always do. DrawerDeck watches what changes on your PC, so your button can show if it is on.".into(),
        Stage::TurnOff => "Then DrawerDeck is sure what to look for.".into(),
        Stage::Found(seen) => format!(
            "{} The button will always show the truth, also when you turn it on without it.",
            show_once::found_sentence(seen)
        ),
        Stage::Several(_) => "More than one changed at once. Click the one that is on while you use it.".into(),
        Stage::Unseen => "The button then remembers your last press. If you turn it on or off somewhere else, it can be wrong.".into(),
    }
}

#[cfg(test)]
#[path = "watch_tests.rs"]
mod tests;
