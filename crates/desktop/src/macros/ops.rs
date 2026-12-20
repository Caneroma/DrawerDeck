//! Changes to the macro file made from the window. Each one goes through the
//! host's `MacroStore`, which validates the whole set, writes the file and
//! publishes it to phones. Errors come back as plain sentences.

use deck_host::macros::icons::{SiteIcon, icon_hash};
use deck_host::macros::{MacroDefinition, MacroError, MacroStore};

use super::model::MacroForm;

pub const SAVED_NOTE: &str = "Saved. Phones updated.";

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
    let definition = form.to_definition(&ids);
    let id = definition.id.clone();
    store.upsert(definition).map_err(describe)?;
    Ok(id)
}

pub fn remove(store: &MacroStore, id: &str) -> Result<(), String> {
    store.remove(id).map_err(describe)
}

/// Moves the macro one place up or down in the file order. Moving past the
/// first or last place does nothing.
pub fn move_by(
    store: &MacroStore,
    existing: &[MacroDefinition],
    id: &str,
    up: bool,
) -> Result<(), String> {
    let mut ids: Vec<String> = existing
        .iter()
        .map(|definition| definition.id.clone())
        .collect();
    let Some(index) = ids.iter().position(|current| current == id) else {
        return Err(describe(MacroError::NotFound(id.to_string())));
    };
    let target = if up {
        match index.checked_sub(1) {
            Some(target) => target,
            None => return Ok(()),
        }
    } else if index + 1 < ids.len() {
        index + 1
    } else {
        return Ok(());
    };
    ids.swap(index, target);
    store.reorder(&ids).map_err(describe)
}

/// Stores a fetched site icon for the saved macro `id`. Returns the icon's hash,
/// which the form keeps.
pub fn set_icon(store: &MacroStore, id: &str, icon: &SiteIcon) -> Result<String, String> {
    store
        .set_site_icon(id, &icon.data, icon.mime_type)
        .map_err(describe)?;
    Ok(icon_hash(&icon.data))
}

/// Removes the site icon of the saved macro `id`; the symbol shows again.
pub fn clear_icon(store: &MacroStore, id: &str) -> Result<(), String> {
    store.clear_site_icon(id).map_err(describe)
}

pub fn duplicate(store: &MacroStore, id: &str) -> Result<String, String> {
    store.duplicate(id).map_err(describe)
}

pub fn reload(store: &MacroStore) -> Result<(), String> {
    store.reload_from_file().map_err(describe)
}

/// The sentence shown for a host error. Host messages that are already plain
/// sentences are kept; the rest get a general wording.
pub fn describe(error: MacroError) -> String {
    match error {
        MacroError::InvalidConfig(message) => capitalise(&message),
        MacroError::NotFound(_) => "That button is no longer in the file".to_string(),
        MacroError::ConfirmRequired => "Confirm this button before it runs".to_string(),
        MacroError::Busy => "This button is already running".to_string(),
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
    fn move_by_swaps_neighbours_and_stops_at_the_ends() {
        let dir = tempfile::tempdir().expect("temp dir");
        let store = store_in(dir.path());
        for label in ["One", "Two", "Three"] {
            save(&store, &hotkey_form(label, &["m"]), &store.list()).expect("save");
        }
        let ids = |store: &MacroStore| -> Vec<String> {
            store
                .list()
                .into_iter()
                .map(|definition| definition.label)
                .collect()
        };
        assert_eq!(ids(&store), ["One", "Two", "Three"]);

        let existing = store.list();
        move_by(&store, &existing, &existing[1].id, false).expect("move down");
        assert_eq!(ids(&store), ["One", "Three", "Two"]);

        let existing = store.list();
        move_by(&store, &existing, &existing[0].id, true).expect("first cannot move up");
        assert_eq!(ids(&store), ["One", "Three", "Two"]);

        let existing = store.list();
        move_by(&store, &existing, &existing[2].id, false).expect("last cannot move down");
        assert_eq!(ids(&store), ["One", "Three", "Two"]);
    }

    #[test]
    fn duplicate_and_remove_work_on_the_file() {
        let dir = tempfile::tempdir().expect("temp dir");
        let store = store_in(dir.path());
        let id = save(&store, &hotkey_form("Mute", &["m"]), &[]).expect("save");
        let copy = duplicate(&store, &id).expect("duplicate");
        assert_ne!(copy, id);
        assert_eq!(store.list()[1].label, "Mute copy");
        remove(&store, &copy).expect("remove");
        assert_eq!(store.list().len(), 1);
        assert!(remove(&store, "missing").is_err());
    }

    fn png_icon() -> SiteIcon {
        let mut data = Vec::new();
        image::RgbaImage::new(2, 2)
            .write_to(
                &mut std::io::Cursor::new(&mut data),
                image::ImageFormat::Png,
            )
            .expect("encode png");
        SiteIcon {
            mime_type: "image/png",
            data,
        }
    }

    fn store_with_icons(dir: &std::path::Path) -> MacroStore {
        use deck_host::macros::MacroService;
        use deck_host::macros::registry::MacroRegistry as Registry;
        let registry = Registry::from_definitions(Vec::new()).expect("empty registry");
        let service = MacroService::with_icon_dir(
            registry,
            MacroSettings::default(),
            std::sync::Arc::new(deck_host::macros::SystemMacroActions::without_input()),
            dir.join("macro-icons"),
        );
        MacroStore::new(dir.join("macros.toml"), service)
    }

    #[test]
    fn a_site_icon_is_stored_kept_by_the_form_and_removed_with_its_file() {
        let dir = tempfile::tempdir().expect("temp dir");
        let store = store_with_icons(dir.path());
        let web = MacroForm {
            label: "Docs".into(),
            kind: deck_host::macros::MacroKind::Url,
            url: "https://example.com/docs".into(),
            ..MacroForm::default()
        };
        let id = save(&store, &web, &[]).expect("saved");

        let icon = png_icon();
        let hash = set_icon(&store, &id, &icon).expect("icon stored");
        assert_eq!(store.list()[0].site_icon.as_deref(), Some(hash.as_str()));
        let icon_file = dir.path().join("macro-icons").join(format!("{hash}.bin"));
        assert!(icon_file.exists());

        // Saving the form again with the icon it was given keeps the icon.
        let mut edited = MacroForm::from_definition(&store.list()[0]);
        edited.label = "Docs page".into();
        save(&store, &edited, &store.list()).expect("saved again");
        assert_eq!(store.list()[0].site_icon.as_deref(), Some(hash.as_str()));

        clear_icon(&store, &id).expect("cleared");
        assert_eq!(store.list()[0].site_icon, None);
        assert!(!icon_file.exists());

        set_icon(&store, &id, &icon).expect("stored again");
        remove(&store, &id).expect("removed");
        assert!(!icon_file.exists(), "removing a macro deletes its icon");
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
