//! The editor's working copy of one macro: what it was saved as, what the form
//! says now, and the problems that stop it saving. No egui types here.

use deck_host::macros::MacroDefinition;

use super::model::{Field, FieldError, MacroForm};

#[derive(Debug, Clone, PartialEq)]
pub struct Editor {
    /// Id of the saved macro being edited. `None` for a button not saved yet.
    pub original_id: Option<String>,
    pub form: MacroForm,
    saved: MacroForm,
}

impl Editor {
    /// A new, empty button.
    pub fn blank() -> Self {
        Self::unsaved(MacroForm::default())
    }

    /// A button that is not saved yet, such as a preset that needs a web address.
    pub fn unsaved(form: MacroForm) -> Self {
        Self {
            original_id: None,
            saved: form.clone(),
            form,
        }
    }

    /// The editor for a macro already in the file.
    pub fn editing(definition: &MacroDefinition) -> Self {
        let form = MacroForm::from_definition(definition);
        Self {
            original_id: Some(definition.id.clone()),
            saved: form.clone(),
            form,
        }
    }

    pub fn is_new(&self) -> bool {
        self.original_id.is_none()
    }

    pub fn is_dirty(&self) -> bool {
        self.form != self.saved
    }

    pub fn revert(&mut self) {
        self.form = self.saved.clone();
    }

    /// Problems that stop the button saving. `all` is every macro in the file;
    /// this button's own entry is left out of the duplicate checks.
    pub fn errors(&self, all: &[MacroDefinition]) -> Vec<FieldError> {
        let others: Vec<MacroDefinition> = all
            .iter()
            .filter(|definition| Some(&definition.id) != self.original_id.as_ref())
            .cloned()
            .collect();
        self.form.validate(&others)
    }

    /// Sets the stored site icon after an icon action. Both the form and the
    /// saved copy change, so the icon alone does not make the form dirty.
    pub fn set_site_icon(&mut self, hash: Option<String>) {
        self.form.site_icon = hash.clone();
        self.saved.site_icon = hash;
    }

    /// Records a successful save under `id`: the form now matches the file.
    pub fn mark_saved(&mut self, id: String) {
        self.form.id = id.clone();
        self.original_id = Some(id);
        self.saved = self.form.clone();
    }
}

/// The first message for `field`, if any.
pub fn error_for(errors: &[FieldError], field: Field) -> Option<&str> {
    errors
        .iter()
        .find(|error| error.field == field)
        .map(|error| error.message.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::macros::presets::PRESETS;
    use deck_host::macros::registry::MacroKind;

    fn saved_definition(label: &str, id: &str) -> MacroDefinition {
        let form = MacroForm {
            id: id.to_string(),
            label: label.to_string(),
            kind: MacroKind::Hotkey,
            chord: vec!["ctrl".to_string(), "m".to_string()],
            ..MacroForm::default()
        };
        form.to_definition(&[])
    }

    #[test]
    fn a_blank_editor_is_new_and_not_dirty_until_changed() {
        let mut editor = Editor::blank();
        assert!(editor.is_new());
        assert!(!editor.is_dirty());
        editor.form.label = "Mute".to_string();
        assert!(editor.is_dirty());
        editor.revert();
        assert!(!editor.is_dirty());
        assert_eq!(editor.form.label, "");
    }

    #[test]
    fn editing_starts_clean_and_revert_restores_the_saved_values() {
        let definition = saved_definition("Mute mic", "mute-mic");
        let mut editor = Editor::editing(&definition);
        assert_eq!(editor.original_id.as_deref(), Some("mute-mic"));
        editor.form.label = "Changed".to_string();
        assert!(editor.is_dirty());
        editor.revert();
        assert_eq!(editor.form.label, "Mute mic");
        assert!(!editor.is_dirty());
    }

    #[test]
    fn a_macro_does_not_clash_with_its_own_id() {
        let definition = saved_definition("Mute mic", "mute-mic");
        let editor = Editor::editing(&definition);
        assert!(editor.errors(std::slice::from_ref(&definition)).is_empty());
    }

    #[test]
    fn a_new_button_with_an_existing_id_is_reported_as_a_clash() {
        let definition = saved_definition("Mute mic", "mute-mic");
        let mut editor = Editor::blank();
        editor.form.label = "Mute mic".to_string();
        editor.form.kind = MacroKind::Hotkey;
        editor.form.chord = vec!["ctrl".to_string(), "m".to_string()];
        editor.form.id = "mute-mic".to_string();
        assert!(!editor.errors(std::slice::from_ref(&definition)).is_empty());
    }

    #[test]
    fn mark_saved_keeps_the_id_and_clears_dirty() {
        let mut editor = Editor::blank();
        editor.form.label = "Mute".to_string();
        editor.form.kind = MacroKind::Hotkey;
        editor.form.chord = vec!["mute".to_string()];
        assert!(editor.is_dirty());
        editor.mark_saved("mute".to_string());
        assert!(!editor.is_new());
        assert_eq!(editor.form.id, "mute");
        assert!(!editor.is_dirty());
    }

    #[test]
    fn a_web_preset_is_not_valid_until_it_has_an_address() {
        let website = PRESETS
            .iter()
            .find(|preset| preset.title.starts_with("Open"))
            .expect("a website preset");
        let editor = Editor::unsaved(website.to_form(&[]));
        assert!(!editor.errors(&[]).is_empty());
    }

    #[test]
    fn an_icon_change_is_saved_without_making_the_form_dirty() {
        let definition = saved_definition("Mute mic", "mute-mic");
        let mut editor = Editor::editing(&definition);
        editor.set_site_icon(Some("0123456789abcdef".into()));
        assert!(!editor.is_dirty());
        editor.form.label = "Changed".into();
        editor.revert();
        assert_eq!(editor.form.site_icon.as_deref(), Some("0123456789abcdef"));
    }

    #[test]
    fn error_for_finds_the_message_for_one_field() {
        let errors = vec![FieldError {
            field: Field::Label,
            message: "Give the button a name".to_string(),
        }];
        assert_eq!(
            error_for(&errors, Field::Label),
            Some("Give the button a name")
        );
        assert_eq!(error_for(&errors, Field::Url), None);
    }
}
