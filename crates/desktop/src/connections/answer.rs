//! The question "Let a device answer your AI chats?", the threads that write OpenCode's switch, the
//! list "What was answered", and the rules of "Can answer" carried out on the host: `follow_all`
//! writes the answering switches that `answering` names, and `set_right` gives or takes one
//! device's right in the order the host takes them.

use std::sync::mpsc::{self, Receiver, TryRecvError};

use deck_host::asks::book::Outcome;
use deck_host::asks::handle::AskHandle;
use deck_host::asks::opencode_switch::OpenCodeSwitch;
use deck_host::asks::service::RecentAnswer;
use deck_host::codex_switch::CodexSwitch;
use deck_host::connections::CHATS;
use deck_host::connections::handle::Handle;
use eframe::egui::{self, CornerRadius, Frame, Id, Modal, RichText, Ui};

use super::ConnectionsView;
use super::answering::{self, AnswerSwitch, OpenCodeState, Program, Step};
use super::column;
use super::words;
use crate::look::colors::{SHEET, SOFT, TEXT};
use crate::look::key::{self, Button, Width};
use crate::look::{colors, fonts};

const CORNER: u8 = 26;
const DIM: egui::Color32 = egui::Color32::from_rgba_unmultiplied_const(6, 10, 19, 168);

/// The question before a device may answer: it is asked by the first "Can answer" of all.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Asking {
    Right,
}

/// The thread that writes OpenCode's switch, when one is on its way.
#[derive(Default)]
pub struct OpenCodeThreads {
    pub write: Option<Receiver<Result<(), String>>>,
}

/// Takes the answer of OpenCode's write thread when it has come in. A thread that ended without
/// one counts as a write that was not saved. A wish that waited behind the write is written now.
pub fn poll_threads(ctx: &egui::Context, switch: &OpenCodeSwitch, view: &mut ConnectionsView) {
    if let Some(write) = &view.opencode_threads.write {
        match write.try_recv() {
            Ok(result) => {
                let next = view.opencode.finish_write(result);
                view.opencode_threads.write = None;
                if let Some(on) = next {
                    start_write(ctx, switch, view, on);
                }
            }
            Err(TryRecvError::Disconnected) => {
                view.opencode.finish_write(Err(WRITE_FAILED.to_string()));
                view.opencode_threads.write = None;
            }
            Err(TryRecvError::Empty) => {}
        }
    }
}

/// Said when the setting's thread ended without its answer.
const WRITE_FAILED: &str = "The setting could not be saved.";

pub fn start_write(
    ctx: &egui::Context,
    switch: &OpenCodeSwitch,
    view: &mut ConnectionsView,
    on: bool,
) {
    if !view.opencode.start_write(on) {
        return;
    }
    let (tx, rx) = mpsc::channel();
    let switch = switch.clone();
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        let _ = tx.send(switch.set(on));
        ctx.request_repaint();
    });
    view.opencode_threads.write = Some(rx);
}

/// "What was answered": the last ones, from every program, the newest first; shown only when
/// something was answered.
pub fn answers_list(ui: &mut Ui, asks: &AskHandle) {
    column::heading(ui, "What was answered");
    let devices = asks.devices();
    let pairs: Vec<(&str, &str)> = devices
        .iter()
        .map(|device| (device.id.as_str(), device.name.as_str()))
        .collect();
    for answer in asks.recent().iter().rev() {
        let device = words::answer_device(&answer.device, &pairs);
        answered_row(ui, answer, &device);
        ui.add_space(4.0);
    }
}

/// One answer: its title and the first line of what was asked.
fn answered_row(ui: &mut Ui, answer: &RecentAnswer, device: &str) {
    let time = clock_time(answer.at_ms);
    let title = words::answered_title(answer, device, &time);
    Frame::NONE
        .fill(colors::TRAY)
        .corner_radius(CornerRadius::same(14))
        .inner_margin(egui::Margin::symmetric(12, 9))
        .show(ui, |ui| {
            ui.set_width(ui.available_width() - 24.0);
            let colour = match answer.outcome {
                Outcome::Denied => SOFT,
                _ => TEXT,
            };
            ui.add(
                egui::Label::new(RichText::new(&title).font(fonts::text(15.0)).color(colour))
                    .wrap(),
            );
            if !answer.first_line.is_empty() {
                ui.add(
                    egui::Label::new(
                        RichText::new(&answer.first_line)
                            .font(fonts::fixed(13.0))
                            .color(SOFT),
                    )
                    .truncate(),
                );
            }
        });
}

/// The question "Let a device answer your AI chats?": Turn on gives the device the right and the
/// seeing with it; Not now, Cancel and Escape leave everything as it was.
pub fn question(
    ctx: &egui::Context,
    handle: &Handle,
    asks: Option<&AskHandle>,
    opencode: Option<&OpenCodeSwitch>,
    view: &mut ConnectionsView,
) {
    // The question is about one device's right; it is asked only from an open AI program.
    let Some(Asking::Right) = view.asking else {
        return;
    };
    let Some(device) = view.right_for.clone() else {
        view.asking = None;
        return;
    };
    let programs = handle.programs();
    let claude_on = answering::names_claude_settings(
        programs
            .iter()
            .any(|program| program.name == "Claude Code" && program.on),
    );
    let codex_on = programs
        .iter()
        .any(|program| program.name == "Codex" && program.on);
    let response = Modal::new(Id::NULL.with("connections-answer-question"))
        .backdrop_color(DIM)
        .frame(Frame::NONE)
        .show(ctx, |ui| {
            ui.set_width(440.0);
            Frame::NONE
                .fill(SHEET)
                .corner_radius(CornerRadius::same(CORNER))
                .inner_margin(egui::Margin::symmetric(24, 20))
                .show(ui, |ui| {
                    ui.add(
                        egui::Label::new(
                            RichText::new("Let a device answer your AI chats?")
                                .font(fonts::medium(19.0))
                                .color(TEXT),
                        )
                        .wrap(),
                    );
                    ui.add_space(8.0);
                    column::line(ui, words::ANSWER_WARNING, 15.0);
                    ui.add_space(8.0);
                    if claude_on {
                        column::line(ui, words::ANSWER_SETTINGS_LINE, 13.0);
                    }
                    if codex_on {
                        column::line(ui, words::ANSWER_CODEX_LINE, 13.0);
                    }
                    ui.add_space(18.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 12.0;
                        let not_now = Button {
                            width: Width::Exact(190.0, 56.0),
                            ..Button::new(Id::NULL.with("answer-not-now"), "Not now")
                        };
                        if key::button(ui, &not_now).acted {
                            view.asking = None;
                            view.right_for = None;
                        }
                        let turn_on = Button {
                            lit: true,
                            tint: colors::CORAL,
                            width: Width::Exact(190.0, 56.0),
                            ..Button::new(Id::NULL.with("answer-turn-on"), "Turn on")
                        };
                        if key::button(ui, &turn_on).acted {
                            view.asking = None;
                            view.right_for = None;
                            let sees = handle
                                .list()
                                .iter()
                                .find(|listed| listed.id == CHATS)
                                .and_then(|listed| listed.devices.iter().find(|d| d.id == device))
                                .is_some_and(|d| d.shown);
                            let open = opencode;
                            set_right(ctx, handle, asks, open, view, &device, sees, true);
                        }
                    });
                });
        });
    if response.should_close() {
        view.asking = None;
        view.right_for = None;
    }
}

/// The state of a program's answering switch as the rules read it: `Some(Some(on))` when it is known,
/// `Some(None)` while a write of it runs or waits, and None for a program without a switch.
pub fn program_state(
    name: &str,
    asks: Option<&AskHandle>,
    opencode: Option<&OpenCodeSwitch>,
    codex: Option<&CodexSwitch>,
    view: &ConnectionsView,
) -> Option<Option<bool>> {
    match name {
        "Claude Code" => asks.map(<AskHandle as AnswerSwitch>::state),
        "Codex" => codex.map(|switch| Some(switch.answers_on())),
        "OpenCode" => opencode.map(|switch| {
            OpenCodeState {
                switch,
                writing: view.opencode.writing.is_some() || view.opencode.wish.is_some(),
            }
            .state()
        }),
        _ => None,
    }
}

/// Gives or takes one device's right, in the order the host takes them, and then carries the rules
/// out. Giving the right takes "Sees the chats" first when the device does not see them yet.
#[allow(clippy::too_many_arguments)]
pub fn set_right(
    ctx: &egui::Context,
    handle: &Handle,
    asks: Option<&AskHandle>,
    opencode: Option<&OpenCodeSwitch>,
    view: &mut ConnectionsView,
    device: &str,
    sees: bool,
    answers: bool,
) {
    let Some(asks) = asks else {
        return;
    };
    if answers {
        for step in answering::give_right_steps(sees) {
            match step {
                Step::Sees => {
                    if let Err(error) = handle.set_device(CHATS, device, true) {
                        view.tell(Err(error));
                        return;
                    }
                }
                Step::Answers => {
                    if let Err(error) = asks.set_device(device, true) {
                        view.note = Some(error);
                        return;
                    }
                }
            }
        }
    } else if let Err(error) = asks.set_device(device, false) {
        view.note = Some(error);
        return;
    }
    follow_all(ctx, handle, Some(asks), opencode, view);
}

/// Carries the rules of "Can answer" out: the answering switches that they name are written,
/// Claude Code's through its handle and OpenCode's on a thread. Called only after a press that
/// changed a right or a program's switch, never by itself. A switch whose write runs or waits has
/// no known state, so it is given the wish: the last wish is the one written.
pub fn follow_all(
    ctx: &egui::Context,
    handle: &Handle,
    asks: Option<&AskHandle>,
    opencode: Option<&OpenCodeSwitch>,
    view: &mut ConnectionsView,
) {
    let programs = handle.programs();
    let codex = handle.codex();
    let on_of = |name: &str| programs.iter().any(|p| p.name == name && p.on);
    let any = asks.is_some_and(|asks| asks.devices().iter().any(|device| device.answers));
    let writing = view.opencode.writing.is_some() || view.opencode.wish.is_some();
    let open_state = opencode.map(|switch| OpenCodeState { switch, writing });
    let claude = asks.map(|asks| asks as &dyn AnswerSwitch);
    let open = open_state.as_ref().map(|state| state as &dyn AnswerSwitch);
    let codex_switch = codex.as_deref().map(|switch| switch as &dyn AnswerSwitch);
    let rules = [
        Program {
            on: on_of("Claude Code"),
            switch: claude,
        },
        Program {
            on: on_of("OpenCode"),
            switch: open,
        },
        Program {
            on: on_of("Codex"),
            switch: codex_switch,
        },
    ];
    for (index, on) in answering::follow(any, &rules) {
        match (index, asks, opencode) {
            (0, Some(asks), _) => asks.set_on(on),
            (1, _, Some(switch)) => start_write(ctx, switch, view, on),
            (2, _, _) => {
                let _ = handle.set_codex_answers(on);
            }
            _ => {}
        }
    }
}

/// The local clock's HH:MM of a time in milliseconds since 1970, or nothing when unknown.
fn clock_time(unix_ms: u64) -> String {
    crate::local_clock::local_time(unix_ms)
        .map(|time| format!("{:02}:{:02}", time.hour, time.minute))
        .unwrap_or_default()
}
