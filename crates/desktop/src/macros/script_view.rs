//! The Script action: interpreter dropdown with what this PC has, a monospace
//! editor with a byte counter, and the note that the script never leaves this PC.

use eframe::egui::{self, Margin, RichText, TextEdit, vec2};

use super::editor_state::error_for;
use super::fields::{error_line, field_label, well_frame};
use super::layout::SCRIPT_EDITOR_ROWS;
use super::model::{Field, FieldError, MacroForm};
use super::script_form::{interpreter_choices, interpreter_name, interpreter_note, size_text};
use crate::theme::{self, danger, muted, warning};
use deck_host::macros::script::{Interpreter, MAX_SCRIPT_BYTES};

/// Draws the interpreter, the script text and their messages. Returns true when
/// the form changed.
pub fn script_fields(
    ui: &mut egui::Ui,
    form: &mut MacroForm,
    available: &[(Interpreter, bool)],
    errors: &[FieldError],
) -> bool {
    let mut changed = false;
    let interpreter_error = error_for(errors, Field::Interpreter);
    let script_error = error_for(errors, Field::Script);

    field_label(ui, "Interpreter");
    changed |= interpreter_dropdown(ui, form, available);
    error_line(ui, interpreter_error);
    if let Some(note) = interpreter_note(form.interpreter, available) {
        ui.add_space(4.0);
        ui.add(egui::Label::new(RichText::new(note).size(13.0).color(warning())).wrap());
    }

    ui.add_space(14.0);
    field_label(ui, "Script");
    well_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        let response = ui.add(
            TextEdit::multiline(&mut form.script)
                .font(egui::FontId::new(13.0, egui::FontFamily::Monospace))
                .desired_width(f32::INFINITY)
                .desired_rows(SCRIPT_EDITOR_ROWS)
                .code_editor()
                .margin(Margin::symmetric(4, 4))
                .hint_text("Write the script this button runs"),
        );
        changed |= response.changed();
    });
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        let over = form.script.len() > MAX_SCRIPT_BYTES;
        let color = if over { danger() } else { muted() };
        ui.label(
            RichText::new(size_text(&form.script))
                .font(egui::FontId::new(12.0, egui::FontFamily::Monospace))
                .color(color),
        );
    });
    error_line(ui, script_error);
    ui.add_space(8.0);
    ui.label(
        RichText::new(
            "Runs on this PC only. The script stays in macros.toml and is never sent to phones.",
        )
        .size(12.5)
        .color(theme::text()),
    );
    changed
}

fn interpreter_dropdown(
    ui: &mut egui::Ui,
    form: &mut MacroForm,
    available: &[(Interpreter, bool)],
) -> bool {
    let mut changed = false;
    let selected = form
        .interpreter
        .map(interpreter_name)
        .unwrap_or("Choose an interpreter");
    egui::ComboBox::from_id_salt("macro_interpreter")
        .width(ui.available_width().min(360.0))
        .selected_text(selected)
        .show_ui(ui, |ui| {
            for choice in interpreter_choices(available) {
                ui.horizontal(|ui| {
                    let row = ui.add_enabled(
                        choice.found,
                        egui::Button::new(choice.name)
                            .selected(form.interpreter == Some(choice.interpreter))
                            .min_size(vec2(200.0, 26.0)),
                    );
                    if let Some(reason) = choice.reason {
                        ui.label(RichText::new(reason).size(12.0).color(muted()));
                    }
                    if row.clicked() {
                        form.interpreter = Some(choice.interpreter);
                        changed = true;
                        ui.close();
                    }
                });
            }
        });
    changed
}
