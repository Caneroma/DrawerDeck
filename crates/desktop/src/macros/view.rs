//! The Macros section: the state that the list and the editor share, and the
//! actions that change the file. The wide window draws the list and the editor

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui::{self, TextureHandle, vec2};

use super::editor_state::Editor;
use super::form::{FormAction, FormInputs, show as show_form};
use super::icon_backfill;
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

/// One site-icon fetch running in the window, and whether a failure must clear
/// the saved icon because the fetch followed a changed web address.
struct IconJobEntry {
    job: IconJob,
    clear_on_failure: bool,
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
    jobs: Vec<IconJobEntry>,
    /// A failed icon fetch, shown on the Icon row of the open button.
    icon_note: Option<Note>,
    /// True after a deliberate Remove icon in this editor session. It stops a
    /// missing icon from fetching again until the address changes or the
    /// editor is opened again.
    icon_removed: bool,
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
            icon_removed: false,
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
                            "Choose a button on the left to change it, or add one. Changes are saved on this PC and reach every connected phone at once.",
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
            .is_some_and(|id| self.jobs.iter().any(|entry| &entry.job.macro_id == id));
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
                    icon_backfill::request(Arc::clone(&handles.store), Some(ctx.clone()));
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
                    icon_backfill::request(Arc::clone(&handles.store), Some(ctx.clone()));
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
                let url_changed = editor
                    .original_id
                    .as_deref()
                    .and_then(|id| existing.iter().find(|definition| definition.id == id))
                    .is_some_and(|stored| site_icon::url_changed(&editor.form, stored));
                if url_changed {
                    self.icon_removed = false;
                }
                let icon_removed = self.icon_removed;
                match ops::save(&handles.store, &editor.form, existing) {
                    Ok(id) => {
                        if site_icon::tries_icon_on_save(&editor.form, url_changed, icon_removed) {
                            start_icon_job(&mut self.jobs, ctx, handles, &id, true, url_changed);
                        }
                        icon_backfill::request(Arc::clone(&handles.store), Some(ctx.clone()));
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
                if site_icon::tries_icon_on_save(&editor.form, false, false) {
                    start_icon_job(&mut self.jobs, ctx, handles, &id, true, false);
                }
                icon_backfill::request(Arc::clone(&handles.store), Some(ctx.clone()));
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
        start_icon_job(&mut self.jobs, ctx, handles, &id, false, false);
    }

    fn remove_icon(&mut self, handles: &MacroHandles) {
        let Some(id) = self
            .editor
            .as_ref()
            .and_then(|editor| editor.original_id.clone())
        else {
            return;
        };
        match self.clear_saved_icon(handles, &id) {
            Ok(()) => {
                self.icon_removed = true;
                self.icon_note = None;
            }
            Err(message) => self.icon_note = Some(Note::error(message)),
        }
    }

    /// Removes the stored site icon of `id` and clears it from the open editor
    /// when that button is the one open.
    fn clear_saved_icon(&mut self, handles: &MacroHandles, id: &str) -> Result<(), String> {
        match ops::clear_icon(&handles.store, id) {
            Ok(()) => {
                if let Some(editor) = self
                    .editor
                    .as_mut()
                    .filter(|editor| editor.original_id.as_deref() == Some(id))
                {
                    editor.set_site_icon(None);
                }
                Ok(())
            }
            Err(message) => Err(message),
        }
    }

    /// Stores the fetches that have finished. A failure is shown unless the
    /// fetch was silent. A failed fetch that followed a changed web address
    /// clears the saved icon so the old site's icon does not linger.
    fn poll_icon_jobs(&mut self, handles: &MacroHandles) {
        let mut finished = Vec::new();
        self.jobs.retain(|entry| match entry.job.poll() {
            Some(result) => {
                finished.push((
                    entry.job.macro_id.clone(),
                    entry.job.silent,
                    entry.clear_on_failure,
                    result,
                ));
                false
            }
            None => true,
        });
        for (id, silent, clear_on_failure, result) in finished {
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
                Err(message) => {
                    if clear_on_failure {
                        let _ = self.clear_saved_icon(handles, &id);
                    }
                    if !silent {
                        self.icon_note = Some(Note::error(message));
                    }
                }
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
        self.icon_removed = false;
        self.confirm_delete = None;
        self.recording = false;
        self.group_typing = false;
        self.form_note = None;
    }

    fn close_editor(&mut self) {
        self.editor = None;
        self.icon_note = None;
        self.icon_removed = false;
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
    jobs: &mut Vec<IconJobEntry>,
    ctx: &egui::Context,
    handles: &MacroHandles,
    id: &str,
    silent: bool,
    clear_on_failure: bool,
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
    jobs.retain(|entry| entry.job.macro_id != id);
    jobs.push(IconJobEntry {
        job: IconJob::start(
            id.to_string(),
            silent,
            move || fetch_site_icon_blocking(&url),
            move || repaint.request_repaint(),
        ),
        clear_on_failure,
    });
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

    fn png_icon() -> deck_host::macros::icons::SiteIcon {
        let mut data = Vec::new();
        image::RgbaImage::new(2, 2)
            .write_to(
                &mut std::io::Cursor::new(&mut data),
                image::ImageFormat::Png,
            )
            .expect("encode png");
        deck_host::macros::icons::SiteIcon {
            mime_type: "image/png",
            data,
        }
    }

    fn handles_in(dir: &std::path::Path) -> MacroHandles {
        let registry =
            deck_host::macros::MacroRegistry::from_definitions(Vec::new()).expect("empty registry");
        let service = deck_host::macros::MacroService::with_icon_dir(
            registry,
            deck_host::macros::MacroSettings::default(),
            std::sync::Arc::new(deck_host::macros::SystemMacroActions::without_input()),
            dir.join("macro-icons"),
        );
        let store = deck_host::macros::MacroStore::new(dir.join("macros.toml"), service.clone());
        MacroHandles {
            store: std::sync::Arc::new(store),
            service,
        }
    }

    fn saved_web_with_icon(handles: &MacroHandles, url: &str) -> String {
        let form = MacroForm {
            label: "Docs".into(),
            kind: deck_host::macros::MacroKind::Url,
            url: url.into(),
            ..MacroForm::default()
        };
        let id = ops::save(&handles.store, &form, &[]).expect("saved");
        ops::set_icon(&handles.store, &id, &png_icon()).expect("icon stored");
        id
    }

    fn open_saved(view: &mut MacrosView, handles: &MacroHandles, id: &str) {
        let definition = handles
            .store
            .list()
            .into_iter()
            .find(|definition| definition.id == id)
            .expect("saved macro");
        view.open(Editor::editing(&definition));
    }

    fn finish_jobs(view: &mut MacrosView, handles: &MacroHandles) {
        for _ in 0..500 {
            view.poll_icon_jobs(handles);
            if view.jobs.is_empty() {
                return;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!("icon job did not finish");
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

    #[test]
    fn opening_the_editor_clears_the_removed_icon_flag() {
        let mut view = MacrosView::new();
        view.icon_removed = true;
        view.open(Editor::blank());
        assert!(!view.icon_removed);
    }

    #[test]
    fn removing_the_icon_blocks_a_save_until_the_url_changes() {
        let dir = tempfile::tempdir().expect("temp dir");
        let handles = handles_in(dir.path());
        let id = saved_web_with_icon(&handles, "http://127.0.0.1:1/docs");
        let mut view = MacrosView::new();
        open_saved(&mut view, &handles, &id);
        let ctx = egui::Context::default();

        view.remove_icon(&handles);
        assert!(view.icon_removed);
        let existing = handles.store.list();
        view.apply_form(FormAction::Save, &handles, &existing, &ctx);
        assert!(
            view.jobs.is_empty(),
            "a deliberate removal stops the automatic fetch"
        );

        view.editor.as_mut().expect("editor").form.url = "http://127.0.0.1:1/other".into();
        let existing = handles.store.list();
        view.apply_form(FormAction::Save, &handles, &existing, &ctx);
        assert_eq!(view.jobs.len(), 1, "a new address fetches again");
        assert!(view.jobs[0].job.silent);
    }

    #[test]
    fn a_failed_fetch_after_a_url_change_clears_the_stored_icon() {
        let dir = tempfile::tempdir().expect("temp dir");
        let handles = handles_in(dir.path());
        let id = saved_web_with_icon(&handles, "http://127.0.0.1:1/docs");
        let old_hash = handles.store.list()[0].site_icon.clone().expect("old icon");
        let mut view = MacrosView::new();
        open_saved(&mut view, &handles, &id);
        view.editor.as_mut().expect("editor").form.url = "http://127.0.0.1:1/other".into();
        let ctx = egui::Context::default();
        let existing = handles.store.list();
        view.apply_form(FormAction::Save, &handles, &existing, &ctx);
        assert_eq!(view.jobs.len(), 1);
        assert!(view.jobs[0].clear_on_failure);
        assert_eq!(
            handles.store.list()[0].site_icon.as_deref(),
            Some(old_hash.as_str())
        );

        view.jobs.clear();
        view.jobs.push(IconJobEntry {
            job: IconJob::start(
                id.clone(),
                true,
                || Err(deck_host::macros::icons::IconError::Unavailable),
                || {},
            ),
            clear_on_failure: true,
        });
        finish_jobs(&mut view, &handles);
        assert_eq!(handles.store.list()[0].site_icon, None);
        assert_eq!(view.editor.as_ref().expect("editor").form.site_icon, None);
        assert!(view.icon_note.is_none());
    }

    #[test]
    fn a_url_change_clears_the_removed_icon_flag_so_a_later_save_tries_again() {
        let dir = tempfile::tempdir().expect("temp dir");
        let handles = handles_in(dir.path());
        let id = saved_web_with_icon(&handles, "http://127.0.0.1:1/docs");
        let mut view = MacrosView::new();
        open_saved(&mut view, &handles, &id);
        let ctx = egui::Context::default();

        view.remove_icon(&handles);
        assert!(view.icon_removed);
        view.editor.as_mut().expect("editor").form.url = "http://127.0.0.1:1/other".into();
        let existing = handles.store.list();
        view.apply_form(FormAction::Save, &handles, &existing, &ctx);
        assert_eq!(view.jobs.len(), 1, "a new address fetches again");
        assert!(
            !view.icon_removed,
            "the address change replaces the removal"
        );

        view.jobs.clear();
        view.jobs.push(IconJobEntry {
            job: IconJob::start(
                id.clone(),
                true,
                || Err(deck_host::macros::icons::IconError::Unavailable),
                || {},
            ),
            clear_on_failure: true,
        });
        finish_jobs(&mut view, &handles);
        assert_eq!(handles.store.list()[0].site_icon, None);

        let existing = handles.store.list();
        view.apply_form(FormAction::Save, &handles, &existing, &ctx);
        assert_eq!(
            view.jobs.len(),
            1,
            "a later save without editing the address tries the missing icon again"
        );
        assert!(!view.jobs[0].clear_on_failure);
    }

    #[test]
    fn a_newer_icon_job_replaces_an_older_one_for_the_same_button() {
        use std::sync::Arc;
        use std::sync::atomic::{AtomicBool, Ordering};

        let dir = tempfile::tempdir().expect("temp dir");
        let handles = handles_in(dir.path());
        let id = saved_web_with_icon(&handles, "http://127.0.0.1:1/docs");
        let mut view = MacrosView::new();
        open_saved(&mut view, &handles, &id);
        let ctx = egui::Context::default();

        let release = Arc::new(AtomicBool::new(false));
        let old_done = Arc::new(AtomicBool::new(false));
        let release_old = release.clone();
        let mark_done = old_done.clone();
        let older = IconJob::start(
            id.clone(),
            true,
            move || {
                while !release_old.load(Ordering::SeqCst) {
                    std::thread::sleep(Duration::from_millis(1));
                }
                Ok(png_icon())
            },
            move || mark_done.store(true, Ordering::SeqCst),
        );
        view.jobs.push(IconJobEntry {
            job: older,
            clear_on_failure: false,
        });

        start_icon_job(&mut view.jobs, &ctx, &handles, &id, true, true);
        assert_eq!(
            view.jobs.len(),
            1,
            "only the latest job for a button is kept"
        );

        finish_jobs(&mut view, &handles);
        assert_eq!(handles.store.list()[0].site_icon, None);

        release.store(true, Ordering::SeqCst);
        for _ in 0..500 {
            if old_done.load(Ordering::SeqCst) {
                break;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        view.poll_icon_jobs(&handles);
        assert_eq!(
            handles.store.list()[0].site_icon,
            None,
            "a replaced job's success must not restore an old icon"
        );
    }

    #[test]
    fn saving_an_existing_web_button_without_an_icon_starts_a_fetch() {
        let dir = tempfile::tempdir().expect("temp dir");
        let handles = handles_in(dir.path());
        let form = MacroForm {
            label: "Docs".into(),
            kind: deck_host::macros::MacroKind::Url,
            url: "http://127.0.0.1:1/docs".into(),
            ..MacroForm::default()
        };
        let id = ops::save(&handles.store, &form, &[]).expect("saved");
        let mut view = MacrosView::new();
        open_saved(&mut view, &handles, &id);
        let ctx = egui::Context::default();
        let existing = handles.store.list();

        view.apply_form(FormAction::Save, &handles, &existing, &ctx);
        assert_eq!(view.jobs.len(), 1, "a missing icon fetches on a plain save");
        assert_eq!(view.jobs[0].job.macro_id, id);
        assert!(view.jobs[0].job.silent);
        assert!(!view.jobs[0].clear_on_failure);
    }

    #[test]
    fn a_failed_automatic_fetch_stays_silent_while_a_manual_fetch_reports() {
        let dir = tempfile::tempdir().expect("temp dir");
        let handles = handles_in(dir.path());
        let id = saved_web_with_icon(&handles, "http://127.0.0.1:1/docs");
        let mut view = MacrosView::new();
        open_saved(&mut view, &handles, &id);

        view.jobs.push(IconJobEntry {
            job: IconJob::start(
                id.clone(),
                true,
                || Err(deck_host::macros::icons::IconError::Unavailable),
                || {},
            ),
            clear_on_failure: false,
        });
        finish_jobs(&mut view, &handles);
        assert!(view.icon_note.is_none());
        assert!(handles.store.list()[0].site_icon.is_some());

        view.jobs.push(IconJobEntry {
            job: IconJob::start(
                id.clone(),
                false,
                || Err(deck_host::macros::icons::IconError::Unavailable),
                || {},
            ),
            clear_on_failure: false,
        });
        finish_jobs(&mut view, &handles);
        assert!(view.icon_note.as_ref().is_some_and(|note| note.is_error));
        assert!(handles.store.list()[0].site_icon.is_some());
    }
}
