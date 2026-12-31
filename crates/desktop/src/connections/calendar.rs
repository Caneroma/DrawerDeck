//! The column of Google Calendar: without an address, three steps, the field for the secret
//! address (hidden, with Show), and Connect. With one: the next two meetings, "Tell me before
//! a meeting" (5, 10 or 30 minutes), "Hide what it is about", Disconnect and "Show on". The
//! address is only typed here: it goes to the handle and the field is emptied at once.

use deck_host::connections::CALENDAR;
use deck_host::connections::calendar::service::NextMeeting;
use deck_host::connections::handle::{Handle, Listed};
use eframe::egui::{self, Align2, CornerRadius, Id, Sense, Ui, pos2, vec2};

use super::column;
use super::words;
use super::{ConnectionsView, Go};
use crate::look::colors::{self, SOFT, TEXT, TRAY};
use crate::look::fonts;
use crate::look::key::{self, Button, Width};
use crate::look::seg::{self, Seg};
use crate::look::{field, switch};

pub fn show(
    ui: &mut Ui,
    handle: &Handle,
    listed: &Listed,
    view: &mut ConnectionsView,
) -> Option<Go> {
    let has_address = handle.calendar_has_address();
    let next = handle.calendar_next();
    let (_, go) = column::split(
        ui,
        view,
        |ui, view| {
            if has_address {
                meetings(ui, &next);
                disconnect(ui, handle, view);
            } else {
                connect_form(ui, handle, view);
            }
        },
        |ui, view| {
            if has_address {
                tell_before(ui, handle, listed, view);
            }
            if let Some(note) = view.note.clone() {
                ui.add_space(6.0);
                column::problem(ui, &note);
            }
            column::show_on_column(ui, handle, view, CALENDAR, "Show on", None, &listed.devices)
        },
    );
    go
}

/// Without an address: the three steps, then the field for the address and Connect.
fn connect_form(ui: &mut Ui, handle: &Handle, view: &mut ConnectionsView) {
    step(ui, "1", "gear-six", "Open Google Calendar's settings");
    step(ui, "2", "calendar-blank", "Choose your calendar");
    step(ui, "3", "link", "Copy the \"Secret address\"");
    column::heading(ui, "Paste the address here");
    let hidden = !view.calendar_shown;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        field::secret_field_on_part(
            ui,
            Id::NULL.with("connections-calendar-address"),
            &mut view.calendar_address,
            "https://",
            "Paste the address here",
            ui.available_width() - 100.0,
            hidden,
        );
        let show = Button {
            width: Width::Exact(92.0, 48.0),
            ..Button::new(
                Id::NULL.with("connections-calendar-show"),
                if hidden { "Show" } else { "Hide" },
            )
        };
        if key::button(ui, &show).acted {
            view.calendar_shown = !view.calendar_shown;
        }
    });
    ui.add_space(8.0);
    let connect = Button {
        lit: true,
        tint: colors::BLUE,
        width: Width::Exact(ui.available_width(), 44.0),
        ..Button::new(Id::NULL.with("connections-calendar-connect"), "Connect")
    };
    if key::button(ui, &connect).acted {
        // The address leaves the window's memory whatever the answer is.
        let typed = std::mem::take(&mut view.calendar_address);
        view.note = said(handle.calendar_connect(typed.trim()));
        view.calendar_shown = false;
    }
    column::line(
        ui,
        "This address is like a password. It stays on this PC.",
        13.0,
    );
}

/// With an address: the next meetings, then Disconnect (on the left of the sunk part).
fn meetings(ui: &mut Ui, next: &[NextMeeting]) {
    if !next.is_empty() {
        column::heading(ui, "Next meetings");
        for meeting in next {
            meeting_row(ui, meeting);
            ui.add_space(6.0);
        }
    }
}

/// With an address: "Tell me before a meeting" with its three lengths, and "Hide what it is about".
fn tell_before(ui: &mut Ui, handle: &Handle, listed: &Listed, view: &mut ConnectionsView) {
    column::heading(ui, "Tell me before a meeting");
    let chosen = words::lead_index(listed.lead);
    let picked = seg::seg_small(
        ui,
        &Seg {
            id: Id::NULL.with("connections-calendar-lead"),
            items: &["5 min", "10 min", "30 min"],
            chosen,
            enabled: true,
            width: ui.available_width(),
            beside: 12.0,
        },
    );
    if let Some(index) = picked {
        view.note = said(handle.calendar_lead(words::LEAD_MINUTES[index]));
    }
    let titles = listed
        .choices
        .iter()
        .find(|(name, _)| name == "titles")
        .is_none_or(|(_, on)| *on);
    let mut hidden = words::titles_hidden(titles);
    let minutes = words::LEAD_MINUTES[chosen];
    let id = Id::NULL.with("connections-calendar-hide");
    if switch_block(
        ui,
        id,
        "Hide what it is about",
        &words::hidden_line(minutes),
        &mut hidden,
    ) {
        view.note = said(
            handle
                .set_choice(CALENDAR, "titles", !hidden)
                .map_err(|_| "The setting could not be saved."),
        );
    }
}

/// With an address: Disconnect, in the colour of a coral button.
fn disconnect(ui: &mut Ui, handle: &Handle, view: &mut ConnectionsView) {
    ui.add_space(8.0);
    let disconnect = Button {
        tint: colors::CORAL,
        width: Width::Exact(ui.available_width(), 44.0),
        ..Button::new(
            Id::NULL.with("connections-calendar-disconnect"),
            "Disconnect",
        )
    };
    if key::button(ui, &disconnect).acted {
        view.calendar_address.clear();
        view.note = said(
            handle
                .calendar_disconnect()
                .map_err(|_| "The setting could not be saved."),
        );
    }
}

/// One meeting: its time, then its title on one line.
fn meeting_row(ui: &mut Ui, meeting: &NextMeeting) {
    egui::Frame::NONE
        .fill(TRAY)
        .corner_radius(CornerRadius::same(14))
        .inner_margin(egui::Margin::symmetric(12, 0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width() - 24.0);
            ui.set_min_height(40.0);
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                ui.add_sized(
                    [48.0, 22.0],
                    egui::Label::new(
                        egui::RichText::new(meeting_time(meeting.start_ms))
                            .font(fonts::text(15.0))
                            .color(TEXT),
                    ),
                );
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(&meeting.title)
                            .font(fonts::text(15.0))
                            .color(TEXT),
                    )
                    .truncate(),
                );
            });
        });
}

/// A meeting's start on the PC's clock: 14:30.
fn meeting_time(start_ms: u64) -> String {
    crate::local_clock::local_time(start_ms).map_or_else(
        || "--:--".to_string(),
        |time| words::clock_text(time.hour, time.minute),
    )
}

/// One of the three steps: its number, its picture and its words, 40px high.
fn step(ui: &mut Ui, number: &str, picture: &str, text: &str) {
    let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::hover());
    let painter = ui.painter();
    painter.text(
        pos2(area.left() + 6.0, area.center().y),
        Align2::LEFT_CENTER,
        number,
        fonts::medium(14.0),
        SOFT,
    );
    key::picture(
        painter,
        pos2(area.left() + 34.0, area.center().y),
        picture,
        18.0,
        SOFT,
    );
    painter.text(
        pos2(area.left() + 56.0, area.center().y),
        Align2::LEFT_CENTER,
        text,
        fonts::text(14.0),
        TEXT,
    );
}

/// A row with its words on two lines and its switch on their middle: the words stand above
/// and below the middle, the switch stands on it. Returns true when the switch was used.
fn switch_block(ui: &mut Ui, id: Id, label: &str, note: &str, on: &mut bool) -> bool {
    let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), 52.0), Sense::hover());
    let painter = ui.painter();
    painter.text(
        pos2(area.left(), area.center().y - 9.0),
        Align2::LEFT_CENTER,
        label,
        fonts::text(15.0),
        TEXT,
    );
    painter.text(
        pos2(area.left(), area.center().y + 11.0),
        Align2::LEFT_CENTER,
        note,
        fonts::text(column::HELP_SIZE),
        SOFT,
    );
    let mut at = ui.new_child(egui::UiBuilder::new().max_rect(column::switch_spot(area)));
    switch::switch_on(&mut at, id, label, on, true, switch::Ground::Part)
}

/// What a result says under the column: nothing when it worked, else its line.
fn said(result: Result<(), impl AsRef<str>>) -> Option<String> {
    result.err().map(|line| line.as_ref().to_string())
}
