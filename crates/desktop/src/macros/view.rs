//! The Macros section: the state that the list and the editor share, and the
//! actions that change the file. The wide window draws the list and the editor

use std::collections::HashMap;
use std::time::{Duration, Instant};

use eframe::egui::{self, TextureHandle, vec2};

use super::editor_state::Editor;
use super::form::{FormAction, FormInputs, show as show_form};
use super::icon_job::IconJob;
use super::list::{ListAction, ListInputs, show as show_list};
use super::model::MacroForm;
use super::ops::{self, SAVED_NOTE};
use super::script_presets::{TargetOs, offered_script_presets};
use super::site_icon::{self, NO_ICON};
use crate::host::MacroHandles;
use crate::theme::muted;
use crate::widgets::{Tone, card, pill_button, section_title};
use deck_host::macros::MacroDefinition;
use deck_host::macros::icons::fetch_site_icon_blocking;
use deck_host::macros::script::{Interpreter, available_interpreters};
use deck_protocol::MacroRunState;

const NOTE_DURATION: Duration = Duration::from_secs(3);

/// A line of feedback under the list or the form. Successes fade; errors stay
/// until the next action replaces them.
struct Note {
    text: String,
    is_error: bool,
    at: Instant,
}

impl Note {
    fn ok(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            is_error: false,
            at: Instant::now(),
        }
    }

    fn error(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            is_error: true,
            at: Instant::now(),
        }
    }

    fn visible(&self, now: Instant) -> bool {
        self.is_error || now.duration_since(self.at) < NOTE_DURATION
    }

    fn view(&self) -> (&str, bool) {
        (self.text.as_str(), self.is_error)
    }
}

pub struct MacrosView {
    /// The host's Tokio runtime, entered around the call that starts a test run.
    runtime: Option<tokio::runtime::Handle>,
    editor: Option<Editor>,
    confirm_delete: Option<String>,
    recording: bool,
    group_typing: bool,
    list_note: Option<Note>,
    form_note: Option<Note>,
    available: Vec<(Interpreter, bool)>,
    /// Site icon fetches running now, one per button at most.
    jobs: Vec<IconJob>,
    /// A failed icon fetch, shown on the Icon row of the open button.
    icon_note: Option<Note>,
    /// Decoded site icons by hash, so each is uploaded to the GPU once.
    textures: HashMap<String, TextureHandle>,
}

impl Default for MacrosView {
    fn default() -> Self {
        Self::new()
    }
}

impl MacrosView {
    pub fn new() -> Self {
        Self {
            runtime: None,
            editor: None,
            confirm_delete: None,
            recording: false,
            group_typing: false,
            list_note: None,
            form_note: None,
            available: available_interpreters(),
            jobs: Vec::new(),
            icon_note: None,
            textures: HashMap::new(),
        }
    }

    /// Set once per frame from the host. `None` while the host is not running.
    pub fn set_runtime(&mut self, runtime: Option<tokio::runtime::Handle>) {
        self.runtime = runtime;
    }

    /// Wide window, left column: the list.
    pub fn list_column(&mut self, ui: &mut egui::Ui, handles: &MacroHandles) {
        self.expire_notes(Instant::now());
        self.poll_icon_jobs(handles);
        let ctx = ui.ctx().clone();
        let macros = handles.store.list();
        let script_presets = offered_script_presets(TargetOs::current(), &self.available);
        let action = show_list(
            ui,
            &ListInputs {
                macros: &macros,
                selected: self
                    .editor
                    .as_ref()
                    .and_then(|editor| editor.original_id.as_deref()),
                confirm_delete: self.confirm_delete.as_deref(),
                script_presets: &script_presets,
                note: self.list_note.as_ref().map(Note::view),
            },
        );
        if let Some(action) = action {
            self.apply_list(action, handles, &ctx);
        }
    }

    /// Wide window, right column: the editor, or a sentence when nothing is open.
    pub fn editor_column(&mut self, ui: &mut egui::Ui, handles: &MacroHandles) {
        if self.editor.is_some() {
            self.form_screen(ui, handles);
        } else {
            card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                section_title(ui, "Edit a button");
                ui.add_space(8.0);
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(
                            "Choose a button on the left to change it, or add one. Changes are saved to macros.toml on this PC and reach every connected phone at once.",
                        )
                        .size(14.0)
                        .color(muted()),
                    )
                    .wrap(),
                );
            });
        }
    }

    /// Narrow window: the list, or the editor full width with a Back button.
    pub fn narrow(&mut self, ui: &mut egui::Ui, handles: &MacroHandles) {
        if self.editor.is_some() {
            ui.horizontal(|ui| {
                if pill_button(ui, "Back to buttons", Tone::Quiet, vec2(160.0, 40.0)).clicked()
                    && self.can_leave_editor()
                {
                    self.close_editor();
                }
            });
            ui.add_space(10.0);
            self.form_screen(ui, handles);
        } else {
            self.list_column(ui, handles);
        }
    }

    /// Unsaved edits are kept rather than dropped by a change of button. Returns
    /// false, with a note, while the open button has changes that are not saved.
    fn can_leave_editor(&mut self) -> bool {
        match self.editor.as_ref() {
            Some(editor) if editor.is_dirty() => {
                self.list_note = Some(Note::error("Save or revert the open button first."));
                false
            }
            _ => true,
        }
    }

    fn form_screen(&mut self, ui: &mut egui::Ui, handles: &MacroHandles) {
        self.expire_notes(Instant::now());
        self.poll_icon_jobs(handles);
        let ctx = ui.ctx().clone();
        let existing = handles.store.list();
        let runtime_ready = self.runtime.is_some();
        let Some(editor) = self.editor.as_ref() else {
            return;
        };
        let stored = editor
            .form
            .site_icon
            .clone()
            .zip(editor.original_id.clone());
        let fetching = editor
            .original_id
            .as_ref()
            .is_some_and(|id| self.jobs.iter().any(|job| &job.macro_id == id));
        let texture = stored.and_then(|(hash, id)| self.icon_texture(&ctx, handles, &hash, &id));
        let icon_note = self
            .icon_note
            .as_ref()
            .filter(|note| note.visible(Instant::now()))
            .map(|note| note.text.as_str());
        let Some(editor) = self.editor.as_mut() else {
            return;
        };
        let saved = !editor.is_new();
        let errors = editor.errors(&existing);
        let groups = group_names(&existing);
        let running = editor
            .original_id
            .as_deref()
            .is_some_and(|id| is_running(handles, id));
        let can_test = runtime_ready && !editor.is_new() && !editor.is_dirty() && !running;
        let note = self
            .form_note
            .as_ref()
            .filter(|note| note.visible(Instant::now()))
            .map(Note::view);
        let action = show_form(
            ui,
            editor,
            FormInputs {
                groups: &groups,
                available: &self.available,
                errors: &errors,
                recording: &mut self.recording,
                group_typing: &mut self.group_typing,
                note,
                can_test,
                saved,
                icon: texture.as_ref(),
                fetching,
                icon_note,
            },
        );
        self.apply_form(action, handles, &existing, &ctx);
    }

    fn apply_list(&mut self, action: ListAction, handles: &MacroHandles, ctx: &egui::Context) {
        let existing = handles.store.list();
        let leaving = matches!(
            action,
            ListAction::Blank
                | ListAction::Preset(_)
                | ListAction::Script(_)
                | ListAction::Duplicate(_)
        );
        if leaving && !self.can_leave_editor() {
            return;
        }
        match action {
            ListAction::Blank => self.open(Editor::blank()),
            ListAction::Preset(preset) => {
                self.add_form(preset.to_form(&ids(&existing)), handles, ctx);
            }
            ListAction::Script(preset) => {
                self.add_form(preset.to_form(&ids(&existing)), handles, ctx);
            }
            ListAction::Reload => match ops::reload(&handles.store) {
                Ok(()) => {
                    self.list_note = Some(Note::ok("Reloaded from macros.toml."));
                    self.drop_missing_editor(handles);
                }
                Err(message) => self.list_note = Some(Note::error(message)),
            },
            ListAction::Select(id) => {
                let same = self.editor.as_ref().and_then(|e| e.original_id.as_deref())
                    == Some(id.as_str());
                if !same && !self.can_leave_editor() {
                    return;
                }
                match existing.iter().find(|definition| definition.id == id) {
                    Some(definition) => self.open(Editor::editing(definition)),
                    None => {
                        self.list_note = Some(Note::error("That button is no longer in the file."))
                    }
                }
            }
            ListAction::Move { id, up } => {
                if let Err(message) = ops::move_by(&handles.store, &existing, &id, up) {
                    self.list_note = Some(Note::error(message));
                }
            }
            ListAction::Duplicate(id) => match ops::duplicate(&handles.store, &id) {
                Ok(copy) => {
                    if let Some(definition) =
                        handles.store.list().into_iter().find(|d| d.id == copy)
                    {
                        self.open(Editor::editing(&definition));
                    }
                }
                Err(message) => self.list_note = Some(Note::error(message)),
            },
            ListAction::AskDelete(id) => self.confirm_delete = Some(id),
            ListAction::CancelDelete => self.confirm_delete = None,
            ListAction::Delete(id) => {
                let label = existing
                    .iter()
                    .find(|definition| definition.id == id)
                    .map(|definition| definition.label.clone())
                    .unwrap_or_default();
                self.confirm_delete = None;
                match ops::remove(&handles.store, &id) {
                    Ok(()) => {
                        self.list_note =
                            Some(Note::ok(format!("Deleted {label}. Phones updated.")));
                        if self.editor.as_ref().and_then(|e| e.original_id.as_deref())
                            == Some(id.as_str())
                        {
                            self.close_editor();
                        }
                    }
                    Err(message) => self.list_note = Some(Note::error(message)),
                }
            }
        }
    }

    fn apply_form(
        &mut self,
        action: FormAction,
        handles: &MacroHandles,
        existing: &[MacroDefinition],
        ctx: &egui::Context,
    ) {
        match action {
            FormAction::None => {}
            FormAction::FetchIcon => self.fetch_icon(handles, ctx),
            FormAction::RemoveIcon => self.remove_icon(handles),
            FormAction::Revert => {
                if let Some(editor) = self.editor.as_mut() {
                    editor.revert();
                }
                self.form_note = None;
            }
            FormAction::Save => {
                let Some(editor) = self.editor.as_mut() else {
                    return;
                };
                let was_new = editor.is_new();
                match ops::save(&handles.store, &editor.form, existing) {
                    Ok(id) => {
                        if site_icon::tries_icon_on_first_save(&editor.form, was_new) {
                            start_icon_job(&mut self.jobs, ctx, handles, &id, true);
                        }
                        editor.mark_saved(id);
                        self.group_typing = false;
                        self.form_note = Some(Note::ok(SAVED_NOTE));
                        self.list_note = None;
                    }
                    Err(message) => self.form_note = Some(Note::error(message)),
                }
            }
            FormAction::Test => self.test(handles),
        }
    }

    fn test(&mut self, handles: &MacroHandles) {
        let Some(id) = self
            .editor
            .as_ref()
            .and_then(|editor| editor.original_id.clone())
        else {
            return;
        };
        let Some(runtime) = self.runtime.clone() else {
            self.form_note = Some(Note::error("Open Deck is not running."));
            return;
        };
        // Runs spawn tasks on the host runtime, so it must be entered here.
        let _entered = runtime.enter();
        let note = match handles.service.run(&id, true) {
            Ok(_) => Note::ok("Started on this PC."),
            Err(error) => Note::error(ops::describe(error)),
        };
        self.form_note = Some(note);
    }

    fn add_form(&mut self, form: MacroForm, handles: &MacroHandles, ctx: &egui::Context) {
        let existing = handles.store.list();
        let editor = Editor::unsaved(form);
        if !editor.errors(&existing).is_empty() {
            self.open(editor);
            return;
        }
        match ops::save(&handles.store, &editor.form, &existing) {
            Ok(id) => {
                if site_icon::tries_icon_on_first_save(&editor.form, true) {
                    start_icon_job(&mut self.jobs, ctx, handles, &id, true);
                }
                let label = editor.form.label.trim().to_string();
                if let Some(definition) = handles.store.list().into_iter().find(|d| d.id == id) {
                    self.open(Editor::editing(&definition));
                }
                self.list_note = Some(Note::ok(format!("Added {label}. Phones updated.")));
            }
            Err(message) => {
                self.open(editor);
                self.form_note = Some(Note::error(message));
            }
        }
    }

    /// Asks the site of the open web link for its icon. The fetch runs on a
    /// thread; `poll_icon_jobs` stores the result.
    fn fetch_icon(&mut self, handles: &MacroHandles, ctx: &egui::Context) {
        let Some(id) = self
            .editor
            .as_ref()
            .and_then(|editor| editor.original_id.clone())
        else {
            return;
        };
        self.icon_note = None;
        start_icon_job(&mut self.jobs, ctx, handles, &id, false);
    }

    fn remove_icon(&mut self, handles: &MacroHandles) {
        let Some(id) = self
            .editor
            .as_ref()
            .and_then(|editor| editor.original_id.clone())
        else {
            return;
        };
        match ops::clear_icon(&handles.store, &id) {
            Ok(()) => {
                if let Some(editor) = self.editor.as_mut() {
                    editor.set_site_icon(None);
                }
                self.icon_note = None;
            }
            Err(message) => self.icon_note = Some(Note::error(message)),
        }
    }

    /// Stores the fetches that have finished. A failure is shown unless the
    /// fetch was the silent try on the first save.
    fn poll_icon_jobs(&mut self, handles: &MacroHandles) {
        let mut finished = Vec::new();
        self.jobs.retain(|job| match job.poll() {
            Some(result) => {
                finished.push((job.macro_id.clone(), job.silent, result));
                false
            }
            None => true,
        });
        for (id, silent, result) in finished {
            let stored = match result {
                Ok(icon) if site_icon::decode(&icon.data).is_some() => {
                    ops::set_icon(&handles.store, &id, &icon)
                }
                _ => Err(NO_ICON.to_string()),
            };
            match stored {
                Ok(hash) => {
                    if let Some(editor) = self
                        .editor
                        .as_mut()
                        .filter(|editor| editor.original_id.as_deref() == Some(id.as_str()))
                    {
                        editor.set_site_icon(Some(hash));
                    }
                    self.icon_note = None;
                }
                Err(message) if !silent => self.icon_note = Some(Note::error(message)),
                Err(_) => {}
            }
        }
    }

    /// The decoded icon for a stored hash, uploaded once and then reused.
    fn icon_texture(
        &mut self,
        ctx: &egui::Context,
        handles: &MacroHandles,
        hash: &str,
        id: &str,
    ) -> Option<TextureHandle> {
        if let Some(texture) = self.textures.get(hash) {
            return Some(texture.clone());
        }
        let icon = handles.service.site_icon(id).ok()?;
        let decoded = site_icon::decode(&icon.data)?;
        let image = egui::ColorImage::from_rgba_unmultiplied(
            [decoded.width, decoded.height],
            &decoded.rgba,
        );
        let texture = ctx.load_texture(
            format!("site-icon-{hash}"),
            image,
            egui::TextureOptions::LINEAR,
        );
        self.textures.insert(hash.to_string(), texture.clone());
        Some(texture)
    }

    fn open(&mut self, editor: Editor) {
        self.editor = Some(editor);
        self.icon_note = None;
        self.confirm_delete = None;
        self.recording = false;
        self.group_typing = false;
        self.form_note = None;
    }

    fn close_editor(&mut self) {
        self.editor = None;
        self.icon_note = None;
        self.recording = false;
        self.group_typing = false;
        self.form_note = None;
    }

    fn drop_missing_editor(&mut self, handles: &MacroHandles) {
        let existing = handles.store.list();
        let missing = self
            .editor
            .as_ref()
            .and_then(|editor| editor.original_id.as_ref())
            .is_some_and(|id| !existing.iter().any(|definition| &definition.id == id));
        if missing {
            self.close_editor();
        }
    }

    fn expire_notes(&mut self, now: Instant) {
        if self
            .list_note
            .as_ref()
            .is_some_and(|note| !note.visible(now))
        {
            self.list_note = None;
        }
        if self
            .form_note
            .as_ref()
            .is_some_and(|note| !note.visible(now))
        {
            self.form_note = None;
        }
    }
}

/// Starts a fetch of the saved web link `id`'s site icon. The window is asked
/// to redraw when it finishes, so the result shows without a mouse move.
fn start_icon_job(
    jobs: &mut Vec<IconJob>,
    ctx: &egui::Context,
    handles: &MacroHandles,
    id: &str,
    silent: bool,
) {
    let Some(url) = handles
        .store
        .list()
        .into_iter()
        .find(|definition| definition.id == id)
        .map(|definition| definition.url)
    else {
        return;
    };
    let repaint = ctx.clone();
    jobs.push(IconJob::start(
        id.to_string(),
        silent,
        move || fetch_site_icon_blocking(&url),
        move || repaint.request_repaint(),
    ));
}

fn ids(definitions: &[MacroDefinition]) -> Vec<String> {
    definitions
        .iter()
        .map(|definition| definition.id.clone())
        .collect()
}

/// Distinct group names in file order, for the group dropdown.
fn group_names(definitions: &[MacroDefinition]) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for definition in definitions {
        let name = definition.group.trim();
        if !name.is_empty() && !names.iter().any(|existing| existing == name) {
            names.push(name.to_string());
        }
    }
    names
}

fn is_running(handles: &MacroHandles, id: &str) -> bool {
    handles
        .service
        .catalog()
        .runs
        .iter()
        .any(|run| run.macro_id == id && run.state == MacroRunState::Running as i32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn group_names_skip_blanks_and_repeats() {
        let definitions: Vec<MacroDefinition> = ["Media", "", "Apps", "Media"]
            .iter()
            .enumerate()
            .map(|(index, group)| {
                MacroForm {
                    label: format!("Button {index}"),
                    group: group.to_string(),
                    kind: deck_host::macros::MacroKind::Hotkey,
                    chord: vec!["m".to_string()],
                    ..Default::default()
                }
                .to_definition(&[])
            })
            .collect();
        assert_eq!(group_names(&definitions), ["Media", "Apps"]);
    }

    #[test]
    fn successes_fade_after_three_seconds_and_errors_stay() {
        let start = Instant::now();
        let ok = Note {
            text: "Saved".into(),
            is_error: false,
            at: start,
        };
        let error = Note {
            text: "Nope".into(),
            is_error: true,
            at: start,
        };
        assert!(ok.visible(start + Duration::from_secs(2)));
        assert!(!ok.visible(start + Duration::from_secs(3)));
        assert!(error.visible(start + Duration::from_secs(60)));
    }
}
