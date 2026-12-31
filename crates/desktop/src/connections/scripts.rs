//! The column of your own scripts: the line a script runs with on this PC, Copy, Try it,
//! the last three alerts with their time, and "Show on".

use deck_host::connections::SCRIPTS;
use deck_host::connections::handle::{Handle, Listed};
use eframe::egui::{self, CornerRadius, RichText, Ui, vec2};

use super::column;
use super::words;
use super::{ConnectionsView, Go};
use crate::device_model::now_unix_ms;
use crate::look::colors::{GREEN, SECOND_LINE, SOFT, TEXT, TRAY};
use crate::look::fonts;
use crate::look::key::{self, Button, Width};

/// The command this window runs scripts with: the AppImage's own path inside an AppImage.
pub fn this_command() -> String {
    words::command_for(std::env::var("APPIMAGE").ok().as_deref())
}

/// The line a script writes, with the example words.
pub fn example_line(command: &str) -> String {
    words::script_line(command, words::EXAMPLE_WORDS)
}

/// "Sent to River's phone and Tablet", or that no device is set to show it.
pub fn sent_to(devices: &[deck_host::connections::handle::Shown]) -> String {
    let names: Vec<&str> = devices
        .iter()
        .filter(|device| device.shown)
        .map(|device| device.name.as_str())
        .collect();
    match names.as_slice() {
        [] => "No device is set to show it.".to_string(),
        names => format!("Sent to {}", names.join(" and ")),
    }
}

pub fn show(
    ui: &mut Ui,
    ctx: &egui::Context,
    handle: &Handle,
    listed: &Listed,
    view: &mut ConnectionsView,
) -> Option<Go> {
    let (_, go) = column::split(
        ui,
        view,
        |ui, view| {
            column::line(ui, "A script can send you an alert with one line.", 15.0);
            ui.add_space(8.0);
            let command = this_command();
            let line = example_line(&command);
            egui::Frame::NONE
                .fill(TRAY)
                .corner_radius(CornerRadius::same(14))
                .inner_margin(egui::Margin::symmetric(12, 11))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width() - 24.0);
                    ui.add(
                        egui::Label::new(
                            RichText::new(&line)
                                .font(fonts::fixed(13.0))
                                .color(SECOND_LINE),
                        )
                        .wrap(),
                    );
                });
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                // Both buttons take half of the row, measured before the first one is drawn.
                let half = (ui.available_width() - 8.0) / 2.0;
                let copy = Button {
                    picture: Some("copy"),
                    width: Width::Exact(half, 44.0),
                    ..Button::new(egui::Id::NULL.with("connections-copy"), "Copy")
                };
                if key::button(ui, &copy).acted {
                    ctx.copy_text(line.clone());
                    view.copied = Some(ui.input(|i| i.time));
                }
                let try_it = Button {
                    picture: Some("play"),
                    lit: true,
                    tint: GREEN,
                    enabled: listed.on,
                    width: Width::Exact(half, 44.0),
                    ..Button::new(egui::Id::NULL.with("connections-try"), "Try it")
                };
                if key::button(ui, &try_it).acted {
                    match handle.try_it() {
                        Ok(()) => view.note = None,
                        Err(line) => view.note = Some(line.to_string()),
                    }
                }
            });
            let copied = view
                .copied
                .is_some_and(|at| ui.input(|i| i.time) - at < 1.5);
            if copied {
                column::line(ui, "Copied", 13.0);
            } else if let Some(note) = view.note.clone() {
                column::problem(ui, &note);
            } else if !listed.on {
                column::line(ui, words::SWITCH_FIRST_LINE, 13.0);
            } else {
                column::line(ui, &sent_to(&listed.devices), 13.0);
            }
        },
        |ui, view| {
            column::heading(ui, "Last alerts from scripts");
            let now = now_unix_ms();
            let recent = handle.recent();
            if recent.is_empty() {
                column::line(ui, "None yet.", 13.0);
            }
            for (at, text) in recent.iter().rev() {
                recent_row(ui, text, &words::ago(now, *at));
                ui.add_space(4.0);
            }
            column::show_on_column(ui, handle, view, SCRIPTS, "Show on", None, &listed.devices)
        },
    );
    go
}

/// One of the last alerts: its words, and how long ago it was.
fn recent_row(ui: &mut Ui, text: &str, when: &str) {
    egui::Frame::NONE
        .fill(TRAY)
        .corner_radius(CornerRadius::same(14))
        .inner_margin(egui::Margin::symmetric(12, 7))
        .show(ui, |ui| {
            ui.set_width(ui.available_width() - 24.0);
            // A row of one line: its words and its age, a line high.
            ui.allocate_ui_with_layout(
                vec2(ui.available_width() - 24.0, 22.0),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.add(
                        egui::Label::new(RichText::new(text).font(fonts::text(14.0)).color(TEXT))
                            .truncate(),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new(when)
                                .font(fonts::text(column::HELP_SIZE))
                                .color(SOFT),
                        );
                    });
                },
            );
        });
}
