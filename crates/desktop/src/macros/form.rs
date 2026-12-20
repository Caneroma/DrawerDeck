//! The macro form: name, group, description, symbol, colour, the confirm switch,
//! the action with its own fields, the time limit, and the footer with Save,
//! Revert and Test on this PC. Drawing only; the rules live in `model.rs`.

use eframe::egui::{self, RichText, TextEdit, vec2};

use super::editor_state::{Editor, error_for};
use super::fields::{
    colour_field, error_line, field_label, group_field, icon_field, text_line, toggle,
};
use super::icon_row::{IconAction, IconRow, show as show_icon_row};
use super::keys_view::chord_field;
use super::model::{Field, FieldError, MacroForm};
use super::preview::phone_preview;
use super::script_view::script_fields;
use crate::theme::{accent, danger, muted};
use crate::widgets::{Tone, card, pill_button};
use deck_host::macros::MacroKind;
use deck_host::macros::script::Interpreter;
use eframe::egui::TextureHandle;

/// What the person asked for this frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormAction {
    None,
    Save,
    Revert,
    Test,
    /// Fetch the site's icon for the saved web link.
    FetchIcon,
    /// Remove the stored icon, so the symbol shows.
    RemoveIcon,
}

/// Everything the form reads besides the editor itself.
pub struct FormInputs<'a> {
    pub groups: &'a [String],
    pub available: &'a [(Interpreter, bool)],
    pub errors: &'a [FieldError],
    pub recording: &'a mut bool,
    pub group_typing: &'a mut bool,
    /// Saved or failed message for the footer.
    pub note: Option<(&'a str, bool)>,
    /// The Test button needs the button saved and no run in progress.
    pub can_test: bool,
    /// Whether the button is saved. Icons attach to saved buttons only.
    pub saved: bool,
    /// The stored site icon, decoded, when the saved button has one.
    pub icon: Option<&'a TextureHandle>,
    /// A site icon fetch for this button is running.
    pub fetching: bool,
    /// A failed icon fetch, to show on the Icon row.
    pub icon_note: Option<&'a str>,
}

const KINDS: [(MacroKind, &str); 4] = [
    (MacroKind::Hotkey, "Key combination"),
    (MacroKind::Url, "Open a web link"),
    (MacroKind::Command, "Run a program"),
    (MacroKind::Script, "Script"),
];

pub fn show(ui: &mut egui::Ui, editor: &mut Editor, mut inputs: FormInputs<'_>) -> FormAction {
    let errors = inputs.errors.to_vec();
    card()
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            phone_preview(ui, &editor.form, inputs.icon);
            ui.add_space(18.0);
            details(ui, &mut editor.form, &mut inputs, &errors);
            ui.add_space(18.0);
            let icon_action = action_block(ui, &mut editor.form, &mut inputs, &errors);
            ui.add_space(18.0);
            match icon_action {
                FormAction::None => footer(ui, editor, &inputs),
                requested => requested,
            }
        })
        .inner
}

fn details(
    ui: &mut egui::Ui,
    form: &mut MacroForm,
    inputs: &mut FormInputs<'_>,
    errors: &[FieldError],
) {
    field_label(ui, "Name");
    text_line(ui, &mut form.label, "Mute microphone");
    error_line(ui, error_for(errors, Field::Label));
    ui.add_space(12.0);

    field_label(ui, "Group");
    group_field(ui, &mut form.group, inputs.groups, inputs.group_typing);
    ui.add_space(12.0);

    field_label(ui, "Description");
    text_line(ui, &mut form.description, "Optional, shown on the phone");
    ui.add_space(12.0);

    field_label(ui, "Symbol");
    icon_field(ui, &mut form.icon);
    error_line(ui, error_for(errors, Field::Icon));
    ui.add_space(12.0);

    field_label(ui, "Colour");
    colour_field(ui, &mut form.colour);
    error_line(ui, error_for(errors, Field::Colour));
    ui.add_space(12.0);

    toggle(
        ui,
        "Ask before running",
        "The phone asks for a confirmation first.",
        &mut form.confirm,
    );
}

/// Draws the action. Returns an icon request made on the Icon row, if any.
fn action_block(
    ui: &mut egui::Ui,
    form: &mut MacroForm,
    inputs: &mut FormInputs<'_>,
    errors: &[FieldError],
) -> FormAction {
    let mut requested = FormAction::None;
    field_label(ui, "Action");
    let before = form.kind;
    let current = KINDS
        .iter()
        .find(|(kind, _)| *kind == form.kind)
        .map_or("", |(_, name)| name);
    egui::ComboBox::from_id_salt("macro_kind")
        .width(ui.available_width())
        .selected_text(current)
        .show_ui(ui, |ui| {
            for (kind, name) in KINDS {
                if ui.selectable_label(form.kind == kind, name).clicked() {
                    form.kind = kind;
                }
            }
        });
    if form.kind == MacroKind::Script
        && form.interpreter.is_none()
        && before != MacroKind::Script
        && let Some((interpreter, _)) = inputs.available.iter().find(|(_, found)| *found)
    {
        form.interpreter = Some(*interpreter);
    }
    ui.add_space(12.0);

    match form.kind {
        MacroKind::Hotkey => {
            field_label(ui, "Keys");
            chord_field(
                ui,
                &mut form.chord,
                inputs.recording,
                error_for(errors, Field::Hotkey),
            );
        }
        MacroKind::Url => {
            field_label(ui, "Web address");
            text_line(ui, &mut form.url, "https://example.com");
            error_line(ui, error_for(errors, Field::Url));
            ui.add_space(12.0);
            requested = icon_row(ui, form, inputs, errors);
        }
        MacroKind::Command => command_fields(ui, form, errors),
        MacroKind::Script => {
            script_fields(ui, form, inputs.available, errors);
        }
    }

    ui.add_space(12.0);
    field_label(ui, "TIME LIMIT (SECONDS)");
    ui.horizontal(|ui| {
        ui.allocate_ui(vec2(120.0, 0.0), |ui| {
            text_line(ui, &mut form.timeout, "30");
        });
    });
    error_line(ui, error_for(errors, Field::Timeout));
    requested
}

fn icon_row(
    ui: &mut egui::Ui,
    form: &MacroForm,
    inputs: &FormInputs<'_>,
    errors: &[FieldError],
) -> FormAction {
    let row = IconRow {
        texture: inputs.icon,
        symbol: &form.icon,
        saved: inputs.saved,
        fetching: inputs.fetching,
        note: inputs.icon_note.or(error_for(errors, Field::Icon)),
    };
    match show_icon_row(ui, row) {
        IconAction::None => FormAction::None,
        IconAction::Fetch => FormAction::FetchIcon,
        IconAction::Remove | IconAction::UseSymbol => FormAction::RemoveIcon,
    }
}

fn command_fields(ui: &mut egui::Ui, form: &mut MacroForm, errors: &[FieldError]) {
    field_label(ui, "Program");
    text_line(ui, &mut form.program, "Program name or full path");
    error_line(ui, error_for(errors, Field::Program));
    ui.add_space(12.0);

    field_label(ui, "ARGUMENTS (ONE PER LINE)");
    ui.add(
        TextEdit::multiline(&mut form.arguments)
            .font(egui::FontId::new(13.0, egui::FontFamily::Monospace))
            .desired_width(f32::INFINITY)
            .desired_rows(3),
    );
    ui.add_space(12.0);

    field_label(ui, "WORKING FOLDER (OPTIONAL)");
    let mut folder = form.cwd.clone().unwrap_or_default();
    if text_line(ui, &mut folder, "Leave empty to use the default") {
        form.cwd = (!folder.trim().is_empty()).then_some(folder);
    }
}

fn footer(ui: &mut egui::Ui, editor: &mut Editor, inputs: &FormInputs<'_>) -> FormAction {
    let mut action = FormAction::None;
    let valid = inputs.errors.is_empty();
    let can_save = valid && (editor.is_new() || editor.is_dirty());
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(10.0, 10.0);
        ui.add_enabled_ui(can_save, |ui| {
            if pill_button(ui, "Save", Tone::Primary, vec2(120.0, 40.0)).clicked() {
                action = FormAction::Save;
            }
        });
        ui.add_enabled_ui(editor.is_dirty(), |ui| {
            if pill_button(ui, "Revert", Tone::Quiet, vec2(104.0, 40.0)).clicked() {
                action = FormAction::Revert;
            }
        });
        ui.add_enabled_ui(inputs.can_test, |ui| {
            if pill_button(ui, "Test on this PC", Tone::Quiet, vec2(164.0, 40.0)).clicked() {
                action = FormAction::Test;
            }
        });
    });
    ui.add_space(8.0);
    match inputs.note {
        Some((text, is_error)) => {
            let color = if is_error { danger() } else { accent() };
            ui.add(egui::Label::new(RichText::new(text).size(13.0).color(color)).wrap());
        }
        None if editor.is_dirty() => {
            ui.label(RichText::new("Unsaved changes").size(13.0).color(muted()));
        }
        None if editor.is_new() => {
            ui.label(
                RichText::new("Save the button to add it to the phones.")
                    .size(13.0)
                    .color(muted()),
            );
        }
        None => {}
    }
    action
}
