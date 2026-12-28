//! Changes to the macro file made from the window. Each one goes through the
//! host's `MacroStore`, which validates the whole set, writes the file and
//! publishes it to phones. Errors come back as plain sentences.

use deck_host::macros::registry::MacroKind;
use deck_host::macros::{MacroDefinition, MacroError, MacroStore};

use super::command_line::stored_line;
use super::model::MacroForm;

/// Saves `form` and returns the id of the saved macro. A new button gets an id
/// made from its name, unique among `existing`.
pub fn save(
    store: &MacroStore,
    form: &MacroForm,
    existing: &[MacroDefinition],
) -> Result<String, String> {
    let ids: Vec<String> = existing
        .iter()
        .map(|definition| definition.id.clone())
        .collect();
    let mut form = form.clone();
    if form.kind == MacroKind::Command {
        // a program typed in capitals is stored in small letters when only that name is on the PC
        form.program = stored_line(&form.program);
    }
    let definition = form.to_definition(&ids);
    let id = definition.id.clone();
    store.upsert(definition).map_err(describe)?;
    Ok(id)
}

/// The sentence shown for a host error. Host messages that are already plain
/// sentences are kept; the rest get a general wording.
pub fn describe(error: MacroError) -> String {
    match error {
        MacroError::InvalidConfig(message) => capitalise(&message),
        MacroError::NotFound(_) => "That button is no longer in the file".to_string(),
        MacroError::ConfirmRequired => "Confirm this button before it runs".to_string(),
        MacroError::Busy => "This button is already running".to_string(),
        MacroError::NotReady(message) | MacroError::InvalidStep(message) => capitalise(&message),
        MacroError::NotAllowed => "Not allowed yet. Allow it on the PC.".to_string(),
        MacroError::Internal(_) => "Something went wrong. Try again.".to_string(),
    }
}

fn capitalise(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::macros::model::MacroForm;
    use deck_host::macros::registry::MacroKind;
    use deck_host::macros::{MacroRegistry, MacroService, MacroSettings};

    fn store_in(dir: &std::path::Path) -> MacroStore {
        let path = dir.join("macros.toml");
        let registry = MacroRegistry::from_definitions(Vec::new()).expect("empty registry");
        let service = MacroService::new(registry, MacroSettings::default());
        MacroStore::new(path, service)
    }

    fn hotkey_form(label: &str, chord: &[&str]) -> MacroForm {
        MacroForm {
            label: label.to_string(),
            kind: MacroKind::Hotkey,
            chord: chord.iter().map(|key| (*key).to_string()).collect(),
            ..MacroForm::default()
        }
    }

    #[test]
    fn save_adds_a_new_macro_with_an_id_from_its_name() {
        let dir = tempfile::tempdir().expect("temp dir");
        let store = store_in(dir.path());
        let id = save(&store, &hotkey_form("Mute mic", &["m"]), &[]).expect("saved");
        assert_eq!(id, "mute-mic");
        let list = store.list();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].label, "Mute mic");
        assert!(dir.path().join("macros.toml").exists());
    }

    #[test]
    fn save_gives_a_second_button_with_the_same_name_a_new_id() {
        let dir = tempfile::tempdir().expect("temp dir");
        let store = store_in(dir.path());
        let first = save(&store, &hotkey_form("Mute", &["m"]), &[]).expect("first");
        let existing = store.list();
        let second = save(&store, &hotkey_form("Mute", &["n"]), &existing).expect("second");
        assert_ne!(first, second);
        assert_eq!(store.list().len(), 2);
    }

    #[test]
    fn save_refuses_an_invalid_button_and_keeps_the_file() {
        let dir = tempfile::tempdir().expect("temp dir");
        let store = store_in(dir.path());
        let form = hotkey_form("Broken", &["not-a-key"]);
        assert!(save(&store, &form, &[]).is_err());
        assert!(store.list().is_empty());
    }

    #[test]
    fn describe_keeps_host_sentences_and_words_the_rest() {
        assert_eq!(
            describe(MacroError::InvalidConfig("keys are unknown".to_string())),
            "Keys are unknown"
        );
        assert_eq!(describe(MacroError::Busy), "This button is already running");
        assert_eq!(
            describe(MacroError::Internal("secret detail".to_string())),
            "Something went wrong. Try again."
        );
    }
}
