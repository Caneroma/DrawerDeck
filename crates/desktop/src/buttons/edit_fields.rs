//! The fields of the column that depend on what the button does: only those of
//! its choice, and under each what is missing, in plain words. A change of a
//! field is reported as typed or chosen; what needs a window of its own is
//! reported as a wish.

use deck_host::media::mute::{Device, Side};
use deck_host::programs::Program;
use eframe::egui::{Id, Rect, Ui, pos2, vec2};

use super::devices::Devices;
use super::edit::{EditState, Menu, Touch};
use super::edit_model::{cap_words, chord_from_events};
use super::edit_parts::{self, INNER_GAP, NOTE_SIZE, note, place, row};
use super::programs::Programs;
use crate::look::chooser;
use crate::look::colors::{BLUE, SLATE, SOFT, TEXT};
use crate::look::fonts;
use crate::look::key::{self, Button, KEYCAP, Width};
use crate::macros::command_line::{join_line, split_line};

/// The keys' row, and the keys in it.
const KEYS_HEIGHT: f32 = 48.0;
const CAP_HEIGHT: f32 = 34.0 + KEYCAP.lip;
const CAP_GAP: f32 = 6.0;
/// What a field asks the column to do: a program list for the way a switch
/// knows that it is on, or for what a press for off starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wish {
    /// A program for the way of a switch.
    ChooseSwitchWay,
    /// A program for the press of a switch that is turned off.
    ChooseSwitchOff,
}

/// What the fields need besides the button's own.
pub struct Around<'a> {
    pub programs: &'a mut Programs,
    /// The microphones and outputs that can be chosen.
    pub devices: &'a mut Devices,
    /// The first field is to take the keyboard.
    pub take_keyboard: &'a mut bool,
}

/// What the column shows between the card and the name: nothing but the soft
/// line that says what is missing, or why a save failed. What a choice needs
/// is set with "Change" on the way (`way/change.rs`); the settings for people
/// who know them are under "More ways" (`edit.rs`).
pub fn show(ui: &mut Ui, edit: &mut EditState, _around: &mut Around) -> (Touch, Option<Wish>) {
    note_under(ui, edit);
    (Touch::default(), None)
}

/// The soft line under a field that says what is missing, or why a save failed.
pub fn note_under(ui: &mut Ui, edit: &EditState) {
    if let Some(line) = &edit.note {
        note(ui, line, SOFT);
    }
}

/// The part of a command that "Which program" and "Open this with it" show:
/// the program of the list it starts, how many of its arguments are that
/// program's own, and the command and arguments.
pub struct Command<'a> {
    pub program: Option<&'a Program>,
    pub own: usize,
    pub command: String,
    pub args: Vec<String>,
}

impl<'a> Command<'a> {
    pub fn of(line: &str, programs: &'a Programs) -> Self {
        let mut words = split_line(line).unwrap_or_default().into_iter();
        let command = words.next().unwrap_or_default();
        let args: Vec<String> = words.collect();
        let found = programs.of(&command, &args);
        Self {
            program: found.map(|(program, _)| program),
            own: found.map_or(0, |(_, own)| own),
            command,
            args,
        }
    }

    /// What is opened with the program.
    pub fn extra(&self) -> &[String] {
        &self.args[self.own.min(self.args.len())..]
    }

    /// The line with `extra` opened with the program in place of what is.
    pub fn with_extra(&self, extra: &[String]) -> String {
        let mut args = self.args[..self.own.min(self.args.len())].to_vec();
        args.extend_from_slice(extra);
        join_line(&self.command, &args)
    }
}

/// The words for the device the PC uses, and for a chosen one that is not there.
pub const OWN_DEVICE: &str = "The one this PC uses now";
pub const GONE_DEVICE: &str = "One that is not here now";

/// What the chooser of a device shows for the chosen one.
pub fn device_words(chosen: Option<&str>, devices: &[Device]) -> String {
    match chosen {
        None => OWN_DEVICE.to_string(),
        Some(name) => devices
            .iter()
            .find(|device| device.name == name)
            .map_or_else(|| GONE_DEVICE.to_string(), |device| device.label.clone()),
    }
}

/// "Which mic" or "Which speakers": the list of them opens from the button.
pub fn device(
    ui: &mut Ui,
    edit: &mut EditState,
    around: &mut Around,
    words: &str,
    side: Side,
) -> Touch {
    let devices = around.devices.of(ui.ctx(), side);
    let shown = device_words(edit.form.device.as_deref(), devices);
    edit_parts::label(ui, words);
    let at = row(ui, chooser::HEIGHT);
    let hit = chooser::chooser(
        &mut place(ui, at),
        Id::NULL.with("buttons-edit-device"),
        words,
        &shown,
        at.width(),
        edit.menu == Some(Menu::Device),
    );
    if hit.acted {
        edit.open_menu(Menu::Device, hit.response.rect);
    }
    note_under(ui, edit);
    Touch::default()
}

/// The keys of `chord` as caps, with the button that records them: it reads
/// "Press keys" while it records. Esc cancels, and so does a press anywhere else.
/// Returns whether keys were recorded in this frame, and the button.
pub fn chord_field(
    ui: &mut Ui,
    salt: &str,
    chord: &mut Vec<String>,
    recording: &mut bool,
) -> (bool, egui::Response) {
    let mut recorded = false;
    if *recording {
        let (escape, keys) = ui.ctx().input(|input| {
            (
                super::edit::escape_pressed(&input.events),
                chord_from_events(&input.events, input.modifiers),
            )
        });
        if escape {
            *recording = false;
        } else if let Some(keys) = keys {
            *chord = keys;
            *recording = false;
            recorded = true;
        }
        ui.ctx().request_repaint();
    }
    let words = if *recording {
        "Press keys"
    } else if chord.is_empty() {
        "Record keys"
    } else {
        "Change keys"
    };
    let change_width = ui
        .painter()
        .layout_no_wrap(words.to_owned(), fonts::medium(15.0), TEXT)
        .size()
        .x
        .ceil()
        + 32.0;
    let change = caps(ui, chord, change_width);
    let button = Button {
        words: Some(words),
        lit: *recording,
        tint: if *recording { BLUE } else { SLATE },
        width: Width::Exact(change.width(), 44.0),
        ..Button::new(Id::NULL.with(salt), "Record keys")
    };
    let pressed_elsewhere = ui.input(|i| {
        i.pointer.any_pressed()
            && i.pointer
                .interact_pos()
                .is_some_and(|at| !change.contains(at))
    });
    let hit = key::button(&mut place(ui, change), &button);
    if hit.acted {
        *recording = !*recording;
    } else if pressed_elsewhere {
        *recording = false;
    }
    (recorded, hit.response)
}

/// The caps of `chord` from the left, on more rows if they need them, and the
/// place of the button at the right of the first row.
pub fn caps(ui: &mut Ui, chord: &[String], change_width: f32) -> Rect {
    let font = fonts::text(14.0);
    let widths: Vec<f32> = chord
        .iter()
        .map(|key| {
            let words = ui
                .painter()
                .layout_no_wrap(cap_words(key), font.clone(), TEXT)
                .size()
                .x;
            (words + 16.0).max(34.0)
        })
        .collect();
    let room = ui.available_width() - change_width - 8.0;
    let places = wrapped(&widths, room, CAP_GAP);
    let rows = places.last().map_or(1, |(_, line)| line + 1);
    let caps_height = rows as f32 * CAP_HEIGHT + (rows - 1) as f32 * CAP_GAP;
    let area = row(ui, caps_height.max(KEYS_HEIGHT));
    let top = area.center().y - caps_height / 2.0;
    for ((word, (x, line)), width) in chord.iter().zip(places).zip(&widths) {
        let at = Rect::from_min_size(
            pos2(area.left() + x, top + line as f32 * (CAP_HEIGHT + CAP_GAP)),
            vec2(*width, CAP_HEIGHT),
        );
        key::keycap(&mut place(ui, at), &cap_words(word));
    }
    Rect::from_min_size(
        pos2(
            area.right() - change_width,
            area.center().y - KEYS_HEIGHT / 2.0,
        ),
        vec2(change_width, KEYS_HEIGHT),
    )
}

/// The left edge and the row of each of `widths`, filled into rows `room` wide.
fn wrapped(widths: &[f32], room: f32, gap: f32) -> Vec<(f32, usize)> {
    let (mut x, mut line) = (0.0, 0);
    widths
        .iter()
        .map(|width| {
            if x > 0.0 && x + width > room {
                x = 0.0;
                line += 1;
            }
            let place = (x, line);
            x += width + gap;
            place
        })
        .collect()
}

/// A small soft line that stands close under a field.
pub fn hint(ui: &mut Ui, text: &str) {
    ui.add_space(INNER_GAP);
    edit_parts::line(
        ui,
        text,
        fonts::text(NOTE_SIZE),
        SOFT,
        edit_parts::NOTE_LINE,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_opened_with_a_program_goes_behind_its_own_arguments() {
        let program = Program {
            name: "Box".into(),
            command: "flatpak".into(),
            args: vec!["run".into(), "org.example.Box".into()],
            ..Program::default()
        };
        let programs = Programs::fixed(vec![program], Vec::new());
        let command = Command::of("flatpak run org.example.Box old", &programs);
        assert_eq!(command.program.map(|p| p.name.as_str()), Some("Box"));
        assert_eq!(command.extra(), ["old"]);
        assert_eq!(
            command.with_extra(&["a b".to_string()]),
            "flatpak run org.example.Box \"a b\""
        );
        // A command that no program of the list starts keeps only its file.
        let other = Command::of("tool x", &programs);
        assert!(other.program.is_none());
        assert_eq!(other.extra(), ["x"]);
        assert_eq!(other.with_extra(&[]), "tool");
    }
}
