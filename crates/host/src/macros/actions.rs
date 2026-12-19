//! Built-in macro actions: key chords and web links. Neither one runs through a shell.

use deck_protocol::Modifier;

use crate::input::{InputController, InputError};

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
}

/// Production actions. Chords go through the same input controller the server uses.
#[derive(Clone)]
pub struct SystemMacroActions {
    input: Option<InputController>,
}

impl SystemMacroActions {
    pub fn new(input: InputController) -> Self {
        Self { input: Some(input) }
    }

    /// Actions without an input controller. Chords report input as unsupported.
    pub fn without_input() -> Self {
        Self { input: None }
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
