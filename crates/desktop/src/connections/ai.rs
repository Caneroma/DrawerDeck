//! The open part of an AI program: "On your devices" as one table (a line for each device with
//! "Sees the chats" and "Can answer"), "Tell me when" with its three matters, and "What was
//! answered" when something was. The rules of "Can answer" are in `answering`; this file shows
//! them and carries out what they say.

use deck_host::asks::handle::AskHandle;
use deck_host::asks::opencode_switch::OpenCodeSwitch;
use deck_host::connections::CHATS;
use deck_host::connections::handle::{ChatProgram, Handle, Listed};
use eframe::egui::{self, Align, Align2, Id, Layout, Rect, Sense, Ui, UiBuilder, pos2, vec2};

use super::answer;
use super::answering::{self, Program};
use super::column;
use super::rows;
use super::words;
use super::{ConnectionsView, Go};
use crate::look::colors::{self, SOFT, TEXT};
use crate::look::key::{self, Button, Width};
use crate::look::{fonts, switch};

/// One table line: its height, and the two switch columns at its right, 84 px each.
/// A device line is at least 52 px high; a name of two lines makes it taller.
const LINE_HEIGHT: f32 = 52.0;
const CELL: f32 = 84.0;

/// Everything the open part reads: the handles and the connection's state.
pub struct Side<'a> {
    pub ctx: &'a egui::Context,
    pub handle: &'a Handle,
    pub asks: Option<&'a AskHandle>,
    pub opencode: Option<&'a OpenCodeSwitch>,
    pub chats: &'a Listed,
    pub program: &'a ChatProgram,
}

/// The open part of an AI program. Returns where the window goes next, if anywhere.
#[allow(clippy::too_many_arguments)]
pub fn show(
    ui: &mut Ui,
    ctx: &egui::Context,
    handle: &Handle,
    asks: Option<&AskHandle>,
    opencode: Option<&OpenCodeSwitch>,
    chats: &Listed,
    program: &ChatProgram,
    view: &mut ConnectionsView,
) -> Option<Go> {
    let side = Side {
        ctx,
        handle,
        asks,
        opencode,
        chats,
        program,
    };
    let mut to_devices = None;
    if answer_card(ui, &side, view) {
        turn_on_answer_switch(&side, view);
    }
    if rows::two_columns(ui.available_width()) {
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.x = column::COLUMN_GAP;
            ui.columns(2, |cols| {
                // Left-aligned, not justified, as in the split of the open part.
                cols[0].with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                    to_devices = devices_table(ui, &side, view);
                    answered_part(ui, asks);
                });
                cols[1].with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                    tell_when(ui, &side, view);
                });
            });
        });
    } else {
        to_devices = devices_table(ui, &side, view);
        ui.add_space(14.0);
        tell_when(ui, &side, view);
        ui.add_space(14.0);
        answered_part(ui, asks);
    }
    to_devices
}

/// Whether a device has the right to answer, as the asks list it now.
fn any_right(asks: Option<&AskHandle>) -> bool {
    asks.is_some_and(|asks| asks.devices().iter().any(|device| device.answers))
}

/// The card at the top of an AI program: "Your devices can't answer X yet." with "Turn on" at
/// its right (under the words in a narrow part), and the reason of a failed try in red under
/// the words. Returns true when "Turn on" is pressed.
fn answer_card(ui: &mut Ui, side: &Side, view: &ConnectionsView) -> bool {
    let cannot = cannot_answer(side, view);
    let reason = reason_of(side, view);
    if !cannot && reason.is_none() {
        return false;
    }
    let words = |ui: &mut Ui| {
        if cannot {
            column::line(
                ui,
                &format!("Your devices can't answer {} yet.", side.program.name),
                15.0,
            );
        }
        match &reason {
            Some(Reason::Problem(line)) => column::problem(ui, line),
            Some(Reason::Note(line)) => column::line(ui, line, 13.0),
            None => {}
        }
    };
    if !cannot {
        words(ui);
        return false;
    }
    let id = Id::NULL.with(("connections-answer-turn-on", side.program.name));
    if !rows::two_columns(ui.available_width()) {
        words(ui);
        ui.add_space(6.0);
        let button = Button {
            lit: true,
            tint: colors::BLUE,
            width: Width::Exact(ui.available_width(), 44.0),
            ..Button::new(id, "Turn on")
        };
        let pressed = key::button(ui, &button).acted;
        ui.add_space(10.0);
        return pressed;
    }
    let mut pressed = false;
    ui.horizontal(|ui| {
        let width = turn_on_width(ui);
        ui.allocate_ui_with_layout(
            vec2((ui.available_width() - width - 16.0).max(0.0), 0.0),
            Layout::top_down(Align::Min),
            words,
        );
        let button = Button {
            lit: true,
            tint: colors::BLUE,
            width: Width::Exact(width, 44.0),
            ..Button::new(id, "Turn on")
        };
        pressed = key::button(ui, &button).acted;
    });
    ui.add_space(10.0);
    pressed
}

/// The width of "Turn on": as wide as its words need, and at least 120 px.
fn turn_on_width(ui: &Ui) -> f32 {
    let words = ui.ctx().fonts_mut(|fonts| {
        fonts
            .layout_no_wrap("Turn on".to_string(), fonts::medium(16.0), TEXT)
            .size()
            .x
    });
    (words + 48.0).max(120.0)
}

/// Whether the devices cannot answer this program yet: it is on, a device has the right, and its
/// answering switch is known to be off. A write under way says nothing.
fn cannot_answer(side: &Side, view: &ConnectionsView) -> bool {
    let codex = side.handle.codex();
    let Some(state) = answer::program_state(
        side.program.name,
        side.asks,
        side.opencode,
        codex.as_deref(),
        view,
    ) else {
        return false;
    };
    let fake = StateOnly(state);
    let program = Program {
        on: side.program.on,
        switch: Some(&fake),
    };
    answering::cannot_answer_yet(any_right(side.asks), &program)
}

/// The reason of a failed try: the answering switch's own words, or OpenCode's note of a write
/// that could not be saved.
enum Reason {
    Problem(String),
    Note(String),
}

fn reason_of(side: &Side, view: &ConnectionsView) -> Option<Reason> {
    match side.program.name {
        "Claude Code" => match side.asks?.state() {
            deck_host::asks::handle::SwitchState::Refused(line) => Some(Reason::Problem(line)),
            deck_host::asks::handle::SwitchState::On { note: Some(note) }
            | deck_host::asks::handle::SwitchState::Off { note: Some(note) } => {
                Some(Reason::Note(note.to_string()))
            }
            _ => None,
        },
        "OpenCode" => view.opencode.note.clone().map(Reason::Problem),
        _ => None,
    }
}

/// A switch's state as the window read it, for the rules.
struct StateOnly(Option<bool>);

impl answering::AnswerSwitch for StateOnly {
    fn state(&self) -> Option<bool> {
        self.0
    }
}

/// "Turn on" of the card: the program's answering switch goes on.
fn turn_on_answer_switch(side: &Side, view: &mut ConnectionsView) {
    match side.program.name {
        "Claude Code" => {
            if let Some(asks) = side.asks {
                asks.set_on(true);
            }
        }
        "OpenCode" => {
            if let Some(switch) = side.opencode {
                answer::start_write(side.ctx, switch, view, true);
            }
        }
        "Codex" => {
            let _ = side.handle.set_codex_answers(true);
        }
        _ => {}
    }
}

/// "On your devices": a heading, the table of the devices, and the line under it. With no
/// device, "Connect a phone or tablet first" and **Devices**.
fn devices_table(ui: &mut Ui, side: &Side, view: &mut ConnectionsView) -> Option<Go> {
    column::heading(ui, "On your devices");
    let devices = side.chats.devices.clone();
    if devices.is_empty() {
        column::line(ui, words::NO_DEVICE_LINE, 15.0);
        ui.add_space(8.0);
        let button = Button {
            width: Width::Exact(ui.available_width(), 44.0),
            ..Button::new(Id::NULL.with("connections-chats-devices"), "Devices")
        };
        return key::button(ui, &button).acted.then_some(Go::Devices);
    }
    let asks_devices = side.asks.map(|asks| asks.devices()).unwrap_or_default();
    let rights: Vec<(&str, bool)> = devices
        .iter()
        .map(|device| {
            let answers = asks_devices
                .iter()
                .find(|asks_device| asks_device.id == device.id)
                .is_some_and(|asks_device| asks_device.answers);
            (device.id.as_str(), answers)
        })
        .collect();
    let framed = view
        .framed
        .as_ref()
        .and_then(|framed| answering::frame_target(framed.device.as_deref(), &rights));
    let names: Vec<&str> = devices.iter().map(|device| device.name.as_str()).collect();
    let labels = words::shown_device_names(&names);
    let answers_column = side.program.name != "Antigravity";
    table_head(ui, answers_column);
    for (index, device) in devices.iter().enumerate() {
        let answers_now = asks_devices
            .iter()
            .find(|asks_device| asks_device.id == device.id)
            .is_some_and(|asks_device| asks_device.answers);
        let (sees, answers) = table_line(
            ui,
            &device.id,
            &labels[index],
            column::picture_of_device(&device.name),
            index == 0,
            device.shown,
            answers_now,
            answers_column,
            framed.as_deref() == Some(device.id.as_str()),
        );
        if sees != device.shown {
            view.tell(side.handle.set_device(CHATS, &device.id, sees));
            if !sees && answers_now {
                let kept = answering::answers_after_sees(sees, answers_now);
                if let Some(asks) = side.asks
                    && let Err(error) = asks.set_device(&device.id, kept)
                {
                    view.note = Some(error);
                }
                answer::follow_all(side.ctx, side.handle, side.asks, side.opencode, view);
            }
        }
        if answers != answers_now {
            view.framed = None;
            if answers && answering::asks_first(any_right(side.asks)) {
                view.right_for = Some(device.id.clone());
                view.asking = Some(answer::Asking::Right);
            } else {
                answer::set_right(
                    side.ctx,
                    side.handle,
                    side.asks,
                    side.opencode,
                    view,
                    &device.id,
                    device.shown,
                    answers,
                );
            }
        }
    }
    if let Some(note) = view.note.clone() {
        column::problem(ui, &note);
    }
    column::line(ui, words::SHARED_RIGHT_LINE, 13.0);
    None
}

/// The table's head: "Sees the chats" and "Can answer" over their columns.
fn table_head(ui: &mut Ui, answers_column: bool) {
    let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::hover());
    let (sees, answers) = cells(area);
    let words = [(sees, "Sees the\nchats"), (answers, "Can answer")];
    for (cell, word) in words.into_iter().take(if answers_column { 2 } else { 1 }) {
        ui.painter().text(
            pos2(cell.center().x, area.bottom() - 4.0),
            Align2::CENTER_BOTTOM,
            word,
            fonts::text(column::HELP_SIZE),
            SOFT,
        );
    }
}

/// The two switch columns of a line: "Sees the chats", then "Can answer", at its right.
fn cells(line: Rect) -> (Rect, Rect) {
    let answers = Rect::from_min_max(pos2(line.right() - CELL, line.top()), line.right_bottom());
    let sees = Rect::from_min_max(
        pos2(answers.left() - CELL, line.top()),
        pos2(answers.left(), line.bottom()),
    );
    (sees, answers)
}

/// One device's line: its picture and name, and its two switches. Returns the two values now.
#[allow(clippy::too_many_arguments)]
fn table_line(
    ui: &mut Ui,
    id: &str,
    label: &str,
    picture: &str,
    first: bool,
    sees: bool,
    answers: bool,
    answers_column: bool,
    framed: bool,
) -> (bool, bool) {
    // The name takes up to two lines, cut with "…" after the second; the line grows with it.
    let name_width = (ui.available_width() - CELL * 2.0 - 40.0).max(0.0);
    let mut job =
        egui::text::LayoutJob::simple(label.to_owned(), fonts::text(15.0), TEXT, name_width);
    job.wrap.max_rows = 2;
    job.wrap.overflow_character = Some('…');
    let name = ui.painter().layout_job(job);
    let height = (name.size().y + 16.0).max(LINE_HEIGHT);
    let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    if !first {
        ui.painter().line_segment(
            [area.left_top(), area.right_top()],
            egui::Stroke::new(1.0, colors::LINE),
        );
    }
    key::picture(
        ui.painter(),
        pos2(area.left() + 10.0, area.center().y),
        picture,
        20.0,
        SOFT,
    );
    let (sees_cell, answers_cell) = cells(area);
    ui.painter().galley(
        pos2(area.left() + 36.0, area.center().y - name.size().y / 2.0),
        name,
        TEXT,
    );
    let mut sees_now = sees;
    let mut answers_now = answers;
    // The switches say the whole name for a screen reader.
    let sees_label = format!("{label}, sees the chats");
    let answers_label = format!("{label}, can answer");
    let mut sees_child = ui.new_child(UiBuilder::new().max_rect(switch_spot(sees_cell)));
    let sees_id = Id::NULL.with(("connections-chats-sees", id));
    switch::switch_on(
        &mut sees_child,
        sees_id,
        &sees_label,
        &mut sees_now,
        true,
        switch::Ground::Part,
    );
    if answers_column {
        let mut answers_child = ui.new_child(UiBuilder::new().max_rect(switch_spot(answers_cell)));
        let answers_id = Id::NULL.with(("connections-chats-answers", id));
        switch::switch_on(
            &mut answers_child,
            answers_id,
            &answers_label,
            &mut answers_now,
            true,
            switch::Ground::Part,
        );
        if framed {
            key::outline(ui.painter(), answers_cell, 14.0);
        }
    }
    (sees_now, answers_now)
}

/// The place of a switch in a cell: centred in it.
fn switch_spot(cell: Rect) -> Rect {
    Rect::from_center_size(cell.center(), switch::TRACK + vec2(12.0, 12.0))
}

/// The three matters of "Tell me when", on the right.
fn tell_when(ui: &mut Ui, side: &Side, view: &mut ConnectionsView) {
    column::heading(ui, "Tell me when");
    for matter in ["waits", "done", "failed"] {
        let name = deck_host::connections::chat_choice(side.program.name, matter);
        let mut on = side
            .chats
            .choices
            .iter()
            .find(|(choice, _)| *choice == name)
            .is_some_and(|(_, on)| *on);
        let id = Id::NULL.with(("connections-choice", name.as_str()));
        if column::switch_row(ui, id, None, words::chat_matter_words(matter), &mut on) {
            view.tell(side.handle.set_choice(CHATS, &name, on));
        }
    }
}

/// "What was answered": only when something was, with the last ones kept in memory.
fn answered_part(ui: &mut Ui, asks: Option<&AskHandle>) {
    if let Some(asks) = asks.filter(|asks| !asks.recent().is_empty()) {
        answer::answers_list(ui, asks);
    }
}
