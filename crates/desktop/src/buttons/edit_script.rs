//! The Script part of the Edit button column (the "Write" part only): an editor with line numbers, the kind it looks
//! like (changeable), Larger, the safety line, and Stop after. Ready-made scripts,
//! files, folders and "After a press" are not in the app yet and are not here.

use deck_host::macros::script::{Interpreter, available_interpreters};
use eframe::egui::text::{LayoutJob, TextFormat};
use eframe::egui::{
    self, Align2, Frame, Id, Margin, Rect, RichText, ScrollArea, Sense, TextBuffer, TextEdit, Ui,
    pos2, vec2,
};

use super::edit::{EditState, Menu, Touch};
use super::edit_model::{STOP_AFTER, interpreter_name};
use super::edit_parts::{self, place, row};
use crate::look::chooser::{self, chooser};
use crate::look::colors::{LINE_NUMBER, TEXT, TRAY};
use crate::look::field;
use crate::look::fonts;
use crate::look::key::{self};
use crate::macros::model::MacroForm;

/// The small editor: 96 points high, 13px text on 20px lines, with a gutter of line numbers.
pub const SMALL_SIZE: f32 = 13.0;
pub const SMALL_LINE: f32 = 20.0;
/// The large editor: 15px text on 24px lines, in a page with 28px at the sides and
/// 24px at the top and bottom, as the page's own margins.
/// The row with "Script" and Done, its title's size, and the room between the parts.
/// The room of the line numbers, and theirs from the left and to the text.
const GUTTER: f32 = 20.0;
const GUTTER_LEFT: i8 = 12;
const GUTTER_GAP: f32 = 12.0;
/// Between the editor and its kind.
const EXAMPLE: &str = "# Each line is one step\nfirefox twitch.tv/your-name";

/// The interpreter the script runs with: the one chosen, else the one its text looks like.
pub fn effective(form: &MacroForm) -> Interpreter {
    form.interpreter
        .unwrap_or_else(|| super::edit_model::looks_like(&form.script))
}

/// "Language", under "More ways": the kind the script runs as. When it is stopped
/// after a time is one of the options of the button (`way/options`).
pub fn more(ui: &mut Ui, edit: &mut EditState) -> Touch {
    let touch = Touch::default();
    if edit.interpreters.is_empty() {
        edit.interpreters = available_interpreters();
    }
    edit_parts::label(ui, "Language");
    let at = row(ui, chooser::HEIGHT);
    kind_chooser(ui, edit, at);
    touch
}

/// The kind the script looks like, as a list to choose from, at the left of `at`.
fn kind_chooser(ui: &mut Ui, edit: &mut EditState, at: Rect) {
    let name = format!("Looks like {}", interpreter_name(effective(&edit.form)));
    let kind_width = chooser::fitted(ui, &name);
    let kind = chooser(
        &mut place(ui, at),
        Id::NULL.with("buttons-edit-kind"),
        "Kind of script",
        &name,
        kind_width,
        edit.menu == Some(Menu::Interpreter),
    );
    if kind.acted {
        edit.open_menu(Menu::Interpreter, kind.response.rect);
    }
}

/// The "Stop after" choices for the form, and which is chosen. A stored other
/// value is offered as it is, and kept until another is chosen.
pub fn stop_choices(form: &MacroForm) -> (Vec<u64>, usize) {
    let stored = form.timeout.trim().parse::<u64>().unwrap_or(0);
    let mut choices = STOP_AFTER.to_vec();
    let chosen = choices
        .iter()
        .position(|&secs| secs == stored)
        .unwrap_or_else(|| {
            choices.push(stored);
            choices.len() - 1
        });
    (choices, chosen)
}

/// A fixed-width editor with line numbers that fills its place; longer scripts
/// and lines scroll inside it.
pub fn editor(ui: &mut Ui, text: &mut String, size: f32, line: f32, salt: &str) -> egui::Response {
    let area = ui.max_rect();
    ui.painter().rect_filled(area, key::corners(14.0), TRAY);
    let inside = area.shrink2(vec2(0.0, 8.0));
    let font = fonts::fixed(size);
    let layout_font = font.clone();
    let mut layouter = move |ui: &Ui, buffer: &dyn TextBuffer, _wrap: f32| {
        let mut job = LayoutJob::default();
        job.wrap.max_width = f32::INFINITY;
        job.append(
            buffer.as_str(),
            0.0,
            TextFormat {
                font_id: layout_font.clone(),
                color: TEXT,
                line_height: Some(line),
                ..TextFormat::default()
            },
        );
        ui.ctx().fonts_mut(|fonts| fonts.layout_job(job))
    };
    let mut response = None;
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inside));
    // egui paints the example of a text edit with its own layouter in the weak colour.
    child.visuals_mut().weak_text_color = Some(field::example_colour());
    ScrollArea::both()
        .id_salt(salt)
        .auto_shrink([false, false])
        .min_scrolled_height(inside.height())
        .max_height(inside.height())
        .show(&mut child, |ui| {
            let room = vec2(ui.available_width(), ui.available_height());
            Frame::NONE
                .inner_margin(Margin {
                    left: GUTTER_LEFT,
                    right: GUTTER_LEFT,
                    ..Margin::ZERO
                })
                .show(ui, |ui| {
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = GUTTER_GAP;
                        let lines = text.split('\n').count().max(2);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 0.0;
                            for number in 1..=lines {
                                let (rect, _) =
                                    ui.allocate_exact_size(vec2(GUTTER, line), Sense::hover());
                                ui.painter().text(
                                    pos2(rect.right(), rect.center().y),
                                    Align2::RIGHT_CENTER,
                                    number.to_string(),
                                    font.clone(),
                                    LINE_NUMBER,
                                );
                            }
                        });
                        let example = RichText::new(EXAMPLE)
                            .font(font.clone())
                            .line_height(Some(line));
                        let edit = TextEdit::multiline(text)
                            .id(Id::NULL.with(salt))
                            .font(font.clone())
                            .text_color(TEXT)
                            .frame(Frame::NONE)
                            .margin(Margin::ZERO)
                            .desired_width(f32::INFINITY)
                            // As high as the place, so that a press anywhere in it writes.
                            .min_size(vec2(0.0, room.y))
                            .lock_focus(true)
                            .layouter(&mut layouter)
                            .hint_text(example);
                        response = Some(ui.add(edit));
                    });
                });
        });
    let response = response.unwrap_or_else(|| ui.allocate_response(vec2(0.0, 0.0), Sense::hover()));
    if response.has_focus() {
        key::outline(ui.painter(), area, 14.0);
    }
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Script"));
    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use deck_host::macros::registry::MacroKind;

    #[test]
    fn a_script_without_a_chosen_interpreter_is_run_as_its_text_looks() {
        let form = MacroForm {
            kind: MacroKind::Script,
            script: "@echo off\ndir".into(),
            ..MacroForm::default()
        };
        assert_eq!(effective(&form), Interpreter::Cmd);
        let chosen = MacroForm {
            interpreter: Some(Interpreter::Python),
            ..form
        };
        assert_eq!(effective(&chosen), Interpreter::Python);
    }
}
