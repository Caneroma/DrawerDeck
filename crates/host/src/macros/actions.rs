//! Built-in macro actions: key chords and web links. Neither one runs through a shell.

use std::sync::Arc;

use deck_protocol::Modifier;

use super::program_keys::{self, Desk};
use crate::input::{HoldTimes, Holding, InputController, InputError};
use crate::power::{PowerAction, PowerBackend, PowerError};

/// Side effects a hotkey or url macro asks the host to perform.
///
/// Production uses [`SystemMacroActions`]; tests supply fakes so no real key is
/// pressed and no real browser or opener is started.
pub trait MacroActions: Send + Sync {
    /// Presses one chord on this PC.
    fn press_chord(&self, modifiers: &[Modifier], key: &str) -> Result<(), InputError>;

    /// Program and arguments that open `url` in the default browser. The URL is
    /// always its own argv element; it is never part of a shell line.
    fn open_url_command(&self, url: &str) -> (String, Vec<String>);

    /// Locks the PC or puts it to sleep. The power backend blocks, so the caller
    /// runs this on a blocking thread. Actions that never power anything say so.
    fn power(&self, _action: PowerAction) -> Result<(), PowerError> {
        Err(PowerError::Unavailable)
    }

    /// The desktop that a program can be brought forward on; none: this desktop
    /// does not let a program be brought forward.
    fn desk(&self) -> Option<Arc<dyn Desk>> {
        None
    }

    /// Whether this is a dev host: the steps of a button of several steps are pretended
    /// (each one waits a second and succeeds) and nothing real is done.
    fn pretend(&self) -> bool {
        false
    }

    /// Whether keys can be pressed on this PC at all.
    fn keys_ready(&self) -> bool {
        false
    }

    /// Holds one chord down until the returned value is dropped.
    fn hold_chord(
        &self,
        _modifiers: &[Modifier],
        _key: &str,
        _times: HoldTimes,
    ) -> Result<Box<dyn Holding>, InputError> {
        Err(InputError::Unsupported(
            "keys cannot be held here".to_string(),
        ))
    }
}

/// Production actions. Chords go through the same input controller the server uses.
#[derive(Clone)]
pub struct SystemMacroActions {
    input: Option<InputController>,
    power: Arc<dyn PowerBackend>,
    /// The desk of this PC, made once: its connection to the desktop is kept.
    desk: Option<Arc<dyn Desk>>,
    /// A dev host: the steps of a button of several steps are pretended.
    pretend: bool,
}

impl SystemMacroActions {
    /// Actions that press through `input` and power the PC through `power`, the
    /// same backend the server's power requests use.
    pub fn new(input: InputController, power: Arc<dyn PowerBackend>) -> Self {
        Self {
            input: Some(input),
            power,
            desk: program_keys::this_pc_desk(),
            pretend: false,
        }
    }

    /// Actions for a dev host: the same as `new`, but the steps of a button of several
    /// steps are pretended, and no desk of this PC is used for them.
    pub fn pretending(input: InputController, power: Arc<dyn PowerBackend>) -> Self {
        Self {
            input: Some(input),
            power,
            desk: None,
            pretend: true,
        }
    }

    /// Actions without an input controller. Chords report input as unsupported.
    pub fn without_input(power: Arc<dyn PowerBackend>) -> Self {
        Self {
            input: None,
            power,
            desk: program_keys::this_pc_desk(),
            pretend: false,
        }
    }
}

impl MacroActions for SystemMacroActions {
    fn press_chord(&self, modifiers: &[Modifier], key: &str) -> Result<(), InputError> {
        match &self.input {
            Some(input) => input.press_chord(modifiers, key),
            None => Err(InputError::Unsupported(
                "no input controller is configured".to_string(),
            )),
        }
    }

    fn open_url_command(&self, url: &str) -> (String, Vec<String>) {
        platform_open_command(url)
    }

    fn pretend(&self) -> bool {
        self.pretend
    }

    fn keys_ready(&self) -> bool {
        self.input.is_some()
    }

    fn power(&self, action: PowerAction) -> Result<(), PowerError> {
        self.power.perform(action)
    }

    fn desk(&self) -> Option<Arc<dyn Desk>> {
        self.desk.clone()
    }

    fn hold_chord(
        &self,
        modifiers: &[Modifier],
        key: &str,
        times: HoldTimes,
    ) -> Result<Box<dyn Holding>, InputError> {
        match &self.input {
            Some(input) => input
                .hold_keys(modifiers, key, times)
                .map(|hold| Box::new(hold) as Box<dyn Holding>),
            None => Err(InputError::Unsupported(
                "no input controller is configured".to_string(),
            )),
        }
    }
}

/// Splits validated hotkey entries into modifiers and the final key name.
pub fn chord_from_keys(keys: &[String]) -> Option<(Vec<Modifier>, &str)> {
    let (last, modifiers) = keys.split_last()?;
    let mut parsed = Vec::with_capacity(modifiers.len());
    for key in modifiers {
        parsed.push(match key.as_str() {
            "ctrl" => Modifier::Ctrl,
            "alt" => Modifier::Alt,
            "shift" => Modifier::Shift,
            "meta" => Modifier::Meta,
            _ => return None,
        });
    }
    Some((parsed, last.as_str()))
}

#[cfg(windows)]
fn platform_open_command(url: &str) -> (String, Vec<String>) {
    (
        "rundll32".to_string(),
        vec!["url.dll,FileProtocolHandler".to_string(), url.to_string()],
    )
}

#[cfg(target_os = "macos")]
fn platform_open_command(url: &str) -> (String, Vec<String>) {
    ("open".to_string(), vec![url.to_string()])
}

#[cfg(not(any(windows, target_os = "macos")))]
fn platform_open_command(url: &str) -> (String, Vec<String>) {
    ("xdg-open".to_string(), vec![url.to_string()])
}

#[cfg(test)]
mod tests {
    use super::chord_from_keys;
    use deck_protocol::Modifier;

    #[test]
    fn chord_splits_modifiers_and_final_key() {
        let keys: Vec<String> = ["ctrl", "alt", "t"].iter().map(|s| s.to_string()).collect();
        let (modifiers, key) = chord_from_keys(&keys).expect("chord");
        assert_eq!(modifiers, vec![Modifier::Ctrl, Modifier::Alt]);
        assert_eq!(key, "t");

        let single: Vec<String> = vec!["volume_up".to_string()];
        let (modifiers, key) = chord_from_keys(&single).expect("single key");
        assert!(modifiers.is_empty());
        assert_eq!(key, "volume_up");

        assert!(chord_from_keys(&[]).is_none());
    }
}
