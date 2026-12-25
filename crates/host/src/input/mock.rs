use std::sync::Mutex;

use deck_protocol::{Modifier, MouseButton};

use super::{InputError, InputSink};

/// A recorded call made to an `InputSink`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InputCall {
    PointerMove(i32, i32),
    PointerButton(i32, bool),
    PointerScroll(i32, i32),
    KeyChord(Vec<i32>, String),
    Text(String),
    /// Keys put down (`true`) or lifted, and left so.
    Keys(Vec<i32>, Option<String>, bool),
}

/// In-memory sink that records input calls in order.
#[derive(Debug, Default)]
pub struct MockInputSink {
    calls: Mutex<Vec<InputCall>>,
}

impl MockInputSink {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn calls(&self) -> Vec<InputCall> {
        self.calls
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    pub fn clear(&self) {
        self.calls
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clear();
    }

    fn push(&self, call: InputCall) {
        self.calls
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .push(call);
    }
}

impl InputSink for MockInputSink {
    fn pointer_move(&self, dx: i32, dy: i32) -> Result<(), InputError> {
        self.push(InputCall::PointerMove(dx, dy));
        Ok(())
    }

    fn pointer_button(&self, button: MouseButton, pressed: bool) -> Result<(), InputError> {
        self.push(InputCall::PointerButton(button as i32, pressed));
        Ok(())
    }

    fn pointer_scroll(&self, dx: i32, dy: i32) -> Result<(), InputError> {
        self.push(InputCall::PointerScroll(dx, dy));
        Ok(())
    }

    fn key_chord(&self, modifiers: &[Modifier], key: &str) -> Result<(), InputError> {
        self.push(InputCall::KeyChord(
            modifiers.iter().map(|modifier| *modifier as i32).collect(),
            key.to_string(),
        ));
        Ok(())
    }

    fn keys(
        &self,
        modifiers: &[Modifier],
        key: Option<&str>,
        pressed: bool,
    ) -> Result<(), InputError> {
        self.push(InputCall::Keys(
            modifiers.iter().map(|modifier| *modifier as i32).collect(),
            key.map(str::to_string),
            pressed,
        ));
        Ok(())
    }

    fn text(&self, text: &str) -> Result<(), InputError> {
        self.push(InputCall::Text(text.to_string()));
        Ok(())
    }
}
