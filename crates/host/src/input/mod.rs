//! Input event validation, dispatch, and platform input injection.

#[cfg(target_os = "linux")]
mod linux;
mod mock;
#[cfg(windows)]
mod windows;

use std::sync::Arc;

#[cfg(target_os = "linux")]
pub use linux::LinuxUinputSink;
pub use mock::{InputCall, MockInputSink};
#[cfg(windows)]
pub use windows::WindowsInputSink;

use deck_protocol::{InputEvent, Modifier, MouseButton, input_event};
use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum InputError {
    #[error("invalid key: {0}")]
    InvalidKey(String),

    #[error("invalid text: {0}")]
    InvalidText(String),

    #[error("invalid input event: {0}")]
    InvalidEvent(String),

    #[error("input unsupported: {0}")]
    Unsupported(String),

    #[error("input backend error: {0}")]
    Backend(String),
}

/// Destination for validated input calls.
pub trait InputSink: Send + Sync {
    fn pointer_move(&self, dx: i32, dy: i32) -> Result<(), InputError>;
    fn pointer_button(&self, button: MouseButton, pressed: bool) -> Result<(), InputError>;
    fn pointer_scroll(&self, dx: i32, dy: i32) -> Result<(), InputError>;
    fn key_chord(&self, modifiers: &[Modifier], key: &str) -> Result<(), InputError>;
    fn text(&self, text: &str) -> Result<(), InputError>;
}

const MAX_TEXT_BYTES: usize = 4096;

/// Named logical keys accepted by `KeyChord`, besides single lowercase letters
/// and digits (`a`-`z`, `0`-`9`).
const NAMED_KEYS: &[&str] = &[
    "enter",
    "escape",
    "tab",
    "backspace",
    "delete",
    "insert",
    "home",
    "end",
    "page_up",
    "page_down",
    "up",
    "down",
    "left",
    "right",
    "space",
    "f1",
    "f2",
    "f3",
    "f4",
    "f5",
    "f6",
    "f7",
    "f8",
    "f9",
    "f10",
    "f11",
    "f12",
    "volume_up",
    "volume_down",
    "mute",
    "play_pause",
    "next_track",
    "prev_track",
    "stop_media",
];

/// Logical key names accepted by `KeyChord`.
pub fn validate_key(key: &str) -> bool {
    if key.len() == 1 {
        let byte = key.as_bytes()[0];
        return byte.is_ascii_lowercase() || byte.is_ascii_digit();
    }

    NAMED_KEYS.contains(&key)
}

/// Every key name `validate_key` accepts: `a`-`z`, `0`-`9`, then the named keys.
pub fn accepted_key_names() -> Vec<String> {
    ('a'..='z')
        .chain('0'..='9')
        .map(String::from)
        .chain(NAMED_KEYS.iter().map(|name| (*name).to_string()))
        .collect()
}

/// Validates UTF-8 text length (1..=4096 bytes) without echoing its contents.
pub fn validate_text(text: &str) -> Result<(), InputError> {
    if text.is_empty() {
        return Err(InputError::InvalidText(
            "text must not be empty".to_string(),
        ));
    }
    if text.len() > MAX_TEXT_BYTES {
        return Err(InputError::InvalidText(format!(
            "text exceeds {MAX_TEXT_BYTES} bytes"
        )));
    }
    Ok(())
}

/// Validates an incoming input event and dispatches it to an `InputSink`.
#[derive(Clone)]
pub struct InputController {
    sink: Arc<dyn InputSink>,
}

impl InputController {
    pub fn new(sink: Arc<dyn InputSink>) -> Self {
        Self { sink }
    }

    /// Presses one chord without a protocol event. Used by hotkey macros.
    pub fn press_chord(&self, modifiers: &[Modifier], key: &str) -> Result<(), InputError> {
        if !validate_key(key) {
            return Err(InputError::InvalidKey(key.to_string()));
        }
        self.sink.key_chord(modifiers, key)
    }

    pub fn handle(&self, event: &InputEvent) -> Result<(), InputError> {
        let Some(body) = &event.body else {
            return Err(InputError::InvalidEvent(
                "missing input event body".to_string(),
            ));
        };

        match body {
            input_event::Body::PointerMove(m) => self.sink.pointer_move(m.dx, m.dy),
            input_event::Body::PointerButton(button) => {
                let parsed = MouseButton::try_from(button.button).map_err(|_| {
                    InputError::InvalidEvent(format!("invalid mouse button: {}", button.button))
                })?;
                if parsed == MouseButton::Unspecified {
                    return Err(InputError::InvalidEvent(
                        "mouse button must be specified".to_string(),
                    ));
                }
                self.sink.pointer_button(parsed, button.pressed)
            }
            input_event::Body::PointerScroll(s) => self.sink.pointer_scroll(s.dx, s.dy),
            input_event::Body::KeyChord(chord) => {
                let mut modifiers = Vec::with_capacity(chord.modifiers.len());
                for raw in &chord.modifiers {
                    let modifier = Modifier::try_from(*raw)
                        .map_err(|_| InputError::InvalidKey(format!("invalid modifier: {raw}")))?;
                    if modifier == Modifier::Unspecified {
                        return Err(InputError::InvalidKey(
                            "modifier must be specified".to_string(),
                        ));
                    }
                    modifiers.push(modifier);
                }
                if !validate_key(&chord.key) {
                    return Err(InputError::InvalidKey(chord.key.clone()));
                }
                self.sink.key_chord(&modifiers, &chord.key)
            }
            input_event::Body::TextInput(input) => {
                validate_text(&input.text)?;
                self.sink.text(&input.text)
            }
        }
    }
}

/// Sink used on platforms without a native input backend.
#[derive(Debug, Clone, Copy, Default)]
pub struct UnsupportedInputSink;

impl UnsupportedInputSink {
    fn unsupported<T>() -> Result<T, InputError> {
        Err(InputError::Unsupported(
            "system input requires Windows SendInput or Linux /dev/uinput access".to_string(),
        ))
    }
}

impl InputSink for UnsupportedInputSink {
    fn pointer_move(&self, _dx: i32, _dy: i32) -> Result<(), InputError> {
        Self::unsupported()
    }

    fn pointer_button(&self, _button: MouseButton, _pressed: bool) -> Result<(), InputError> {
        Self::unsupported()
    }

    fn pointer_scroll(&self, _dx: i32, _dy: i32) -> Result<(), InputError> {
        Self::unsupported()
    }

    fn key_chord(&self, _modifiers: &[Modifier], _key: &str) -> Result<(), InputError> {
        Self::unsupported()
    }

    fn text(&self, _text: &str) -> Result<(), InputError> {
        Self::unsupported()
    }
}

/// Returns the native input sink for the current platform.
#[cfg(windows)]
pub fn platform_sink() -> Arc<dyn InputSink> {
    Arc::new(WindowsInputSink::new())
}

/// Returns the native input sink for the current platform.
#[cfg(target_os = "linux")]
pub fn platform_sink() -> Arc<dyn InputSink> {
    match LinuxUinputSink::new() {
        Ok(sink) => Arc::new(sink),
        Err(_) => Arc::new(UnsupportedInputSink),
    }
}

/// Returns the native input sink for the current platform.
#[cfg(not(any(windows, target_os = "linux")))]
pub fn platform_sink() -> Arc<dyn InputSink> {
    Arc::new(UnsupportedInputSink)
}

#[cfg(test)]
mod tests {
    use super::{accepted_key_names, validate_key};

    #[test]
    fn validate_key_accepts_exact_set_and_rejects_boundaries() {
        for key in [
            "a",
            "z",
            "0",
            "9",
            "enter",
            "escape",
            "tab",
            "backspace",
            "delete",
            "insert",
            "home",
            "end",
            "page_up",
            "page_down",
            "up",
            "down",
            "left",
            "right",
            "space",
            "f1",
            "f12",
            "volume_up",
            "volume_down",
            "mute",
            "play_pause",
            "next_track",
            "prev_track",
            "stop_media",
        ] {
            assert!(validate_key(key), "expected {key:?} to be valid");
        }

        for key in [
            "",
            "A",
            "Z",
            "ab",
            "aa",
            "f0",
            "f13",
            "F1",
            "F12",
            "ctrl",
            "page up",
            "page-down",
            "back space",
            "spacebar",
            "return",
            "esc",
            "1 ",
            " a",
            "!",
            "é",
            "volume",
            "VOLUME_UP",
            "play",
            "media_play",
            "media_next",
            "stop",
            "mute ",
            "Mute",
        ] {
            assert!(!validate_key(key), "expected {key:?} to be rejected");
        }
    }

    #[test]
    fn accepted_key_names_are_exactly_the_names_validate_key_accepts() {
        let names = accepted_key_names();
        assert_eq!(names.len(), 26 + 10 + 34);
        for name in &names {
            assert!(validate_key(name), "expected {name:?} to be valid");
        }
        assert!(names.contains(&"a".to_string()));
        assert!(names.contains(&"9".to_string()));
        assert!(names.contains(&"stop_media".to_string()));
        assert!(!names.contains(&"A".to_string()));
    }
}
