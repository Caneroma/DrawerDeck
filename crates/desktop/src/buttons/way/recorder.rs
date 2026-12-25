//! "Press the keys now": the chord the page records, as a pure state machine.
//! A modifier held shows as caps while it is down. A key that is not a modifier
//! is recorded when it is let go, with the modifiers held when it was pressed:
//! Ctrl, then C, then letting go of Ctrl first still gives Ctrl + C. A plain Esc
//! is not a chord (the sheet takes it, and goes back), and a key the host does
//! not know is said in a sentence. The window feeds it the frame's events
//! (`crate::macros::hotkey` names the keys); nothing here draws.

use eframe::egui::{Event, Key, Modifiers};

use crate::macros::hotkey;

/// What the page says when a key cannot be recorded.
pub const CANNOT_RECORD: &str = "This key cannot be recorded here.";
/// What the page says of the Windows or Super key, which no button can hold.
pub const CANNOT_RECORD_SUPER: &str = "The Windows or Super key cannot be recorded here.";

/// The modifier keys: they are shown as caps while held and never recorded on their own.
fn is_modifier(key: &Key) -> bool {
    matches!(
        key,
        Key::ShiftLeft
            | Key::ShiftRight
            | Key::ControlLeft
            | Key::ControlRight
            | Key::AltLeft
            | Key::AltRight
            | Key::SuperLeft
            | Key::SuperRight
    )
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Recorder {
    /// The page takes the keys pressed while it has the keyboard.
    listening: bool,
    /// The chord shown: the modifiers held while nothing is pressed, the chord of
    /// the key that is down, or the chord that was recorded.
    keys: Vec<String>,
    /// The place of the key that is down (see `hotkey::place_of`), whose chord is `keys`.
    down: Option<Key>,
    /// The chord is recorded: the key was let go.
    recorded: bool,
    /// The last key could not be recorded, and why.
    refused: Option<&'static str>,
    /// The keys shown are the ones the button has, not yet replaced by a press:
    /// only the modifiers held replace them, and a letting go keeps them.
    preset: bool,
}

impl Recorder {
    /// A recorder that listens at once, as the page does when it opens.
    pub fn listening() -> Self {
        Self {
            listening: true,
            ..Self::default()
        }
    }

    /// A recorder that listens at once and shows `keys` until a key is pressed: the
    /// keys a button has when its keys are changed. Nothing is recorded yet, so
    /// "Use these keys" is not there until a new recording.
    pub fn with_keys(keys: Vec<String>) -> Self {
        Self {
            listening: true,
            keys,
            preset: true,
            ..Self::default()
        }
    }

    /// Listens again: the chord that was recorded is cleared.
    pub fn listen(&mut self) {
        *self = Self::listening();
    }

    pub fn is_listening(&self) -> bool {
        self.listening
    }

    pub fn recorded(&self) -> bool {
        self.recorded
    }

    /// The chord shown now.
    pub fn keys(&self) -> &[String] {
        &self.keys
    }

    /// Why the last key was not recorded, if it was not.
    pub fn refused(&self) -> Option<&'static str> {
        self.refused
    }

    /// One frame of input: its events, and the modifiers held at its end. Returns
    /// the chord when this frame records one. A recorder that is not listening
    /// takes nothing.
    pub fn frame(&mut self, events: &[Event], held: Modifiers) -> Option<Vec<String>> {
        if !self.listening {
            return None;
        }
        let mut recorded = None;
        for event in events {
            match event {
                // Ctrl + C, Ctrl + X and Ctrl + V come as these events, with the modifiers of the frame.
                Event::Copy => recorded = self.clipboard(Key::C, held),
                Event::Cut => recorded = self.clipboard(Key::X, held),
                Event::Paste(_) | Event::PasteImage(_) => recorded = self.clipboard(Key::V, held),
                Event::Key {
                    key,
                    physical_key,
                    pressed: true,
                    repeat: false,
                    modifiers,
                } => {
                    // A plain Esc and a plain Tab belong to the sheet, not to the keys.
                    if modifiers.is_none() && matches!(key, Key::Escape | Key::Tab) {
                        continue;
                    }
                    if is_modifier(key) {
                        if matches!(key, Key::SuperLeft | Key::SuperRight) {
                            self.refused = Some(CANNOT_RECORD_SUPER);
                        }
                        continue;
                    }
                    match hotkey::chord_at(*key, *physical_key, *modifiers) {
                        Some(chord) => {
                            self.keys = chord;
                            self.preset = false;
                            self.down = hotkey::place_of(*key, *physical_key);
                            self.refused = None;
                        }
                        None => {
                            self.refused = Some(CANNOT_RECORD);
                        }
                    }
                }
                Event::Key {
                    key,
                    physical_key,
                    pressed: false,
                    modifiers,
                    ..
                } => {
                    // The release is matched by the key's place: its logical key may differ (Plus is let go as Equals).
                    if self.down.is_some() && self.down == hotkey::place_of(*key, *physical_key) {
                        self.down = None;
                        self.listening = false;
                        self.recorded = true;
                        recorded = Some(self.keys.clone());
                    } else if *key == Key::V && (modifiers.ctrl || held.ctrl) {
                        // With nothing to paste, Ctrl + V sends only its release.
                        recorded = self.clipboard(
                            Key::V,
                            Modifiers {
                                shift: held.shift || modifiers.shift,
                                alt: held.alt || modifiers.alt,
                                ..held
                            },
                        );
                    }
                }
                _ => {}
            }
        }
        if recorded.is_some() {
            return recorded;
        }
        if self.listening && self.down.is_none() {
            let held_now: Vec<String> = hotkey::modifier_names(held)
                .into_iter()
                .map(String::from)
                .collect();
            if self.preset && held_now.is_empty() {
                return recorded;
            }
            self.keys = held_now;
            self.preset = false;
        }
        recorded
    }
}

impl Recorder {
    /// The clipboard keys, Ctrl with `key` and the other modifiers held, recorded at once.
    fn clipboard(&mut self, key: Key, held: Modifiers) -> Option<Vec<String>> {
        let chord = hotkey::chord(key, Modifiers { ctrl: true, ..held })?;
        self.refused = None;
        self.down = None;
        self.listening = false;
        self.recorded = true;
        self.keys = chord.clone();
        Some(chord)
    }
}

#[cfg(test)]
#[path = "recorder_tests.rs"]
mod tests;
