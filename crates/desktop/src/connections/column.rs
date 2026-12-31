//! The parts every open part of the Connections list shares: a heading, a row with a switch,
//! a line under the words, "Show on" with a switch for each device, and the split of an open
//! part into two columns.

use deck_host::connections::handle::{Handle, Shown};
use eframe::egui::{
    self, Align, Align2, Id, Layout, Rect, RichText, Sense, Ui, UiBuilder, pos2, vec2,
};

use super::rows;
use super::words;
use super::{ConnectionsView, Go};
use crate::look::colors::{SOFT, TEXT};
use crate::look::key::{self, Button, Width};
use crate::look::{fonts, switch};

/// One switch row: 46 px from one switch to the next, as the drawing has them.
const ROW_HEIGHT: f32 = 46.0;
const SWITCH_SPOT: f32 = 70.0;

/// A small heading over a group of rows: 14px, medium, soft.
pub fn heading(ui: &mut Ui, text: &str) {
    ui.add_space(6.0);
    let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::hover());
    ui.painter().text(
        pos2(area.left(), area.center().y),
        Align2::LEFT_CENTER,
        text,
        fonts::medium(16.0),
        TEXT,
    );
}

/// Help text of the section is never smaller.
pub const HELP_SIZE: f32 = 15.0;

/// A sentence under the head, or a note under a control: soft, `HELP_SIZE` or larger.
pub fn line(ui: &mut Ui, text: &str, size: f32) {
    let font = fonts::text(size.max(HELP_SIZE));
    ui.add(egui::Label::new(RichText::new(text).font(font).color(SOFT)).wrap());
}

/// A line the window says when something failed: red.
pub fn problem(ui: &mut Ui, text: &str) {
    ui.add(
        egui::Label::new(
            RichText::new(text)
                .font(fonts::text(HELP_SIZE))
                .color(crate::theme::danger()),
        )
        .wrap(),
    );
}

/// A row with its picture (if any) and words at the left and a switch at its right.
/// Returns true when the switch was used; `on` holds the value then.
pub fn switch_row(ui: &mut Ui, id: Id, picture: Option<&str>, label: &str, on: &mut bool) -> bool {
    switch_row_on(ui, id, picture, label, on, true)
}

/// `switch_row`, with the switch dimmed and out of reach when `enabled` is false.
pub fn switch_row_on(
    ui: &mut Ui,
    id: Id,
    picture: Option<&str>,
    label: &str,
    on: &mut bool,
    enabled: bool,
) -> bool {
    // The words take up to two lines, cut with "…" after the second, before the switch; the row grows.
    let indent = if picture.is_some() { 28.0 } else { 0.0 };
    let width = (ui.available_width() - indent - SWITCH_SPOT - 8.0).max(0.0);
    let mut job = egui::text::LayoutJob::simple(label.to_owned(), fonts::text(15.0), TEXT, width);
    job.wrap.max_rows = 2;
    job.wrap.overflow_character = Some('…');
    let words = ui.painter().layout_job(job);
    let height = (words.size().y + 16.0).max(ROW_HEIGHT);
    let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let mut x = area.left();
    if let Some(picture) = picture {
        let centre = pos2(x + 9.0, area.center().y);
        key::picture(ui.painter(), centre, picture, 20.0, SOFT);
        x += 28.0;
    }
    ui.painter()
        .galley(pos2(x, area.center().y - words.size().y / 2.0), words, TEXT);
    let mut at = ui.new_child(UiBuilder::new().max_rect(switch_spot(area)));
    switch::switch_on(&mut at, id, label, on, enabled, switch::Ground::Part)
}

/// The picture of a device in "Show on": the one Devices shows for its name.
pub fn picture_of_device(name: &str) -> &'static str {
    crate::device_model::picture_for(name)
}

/// The place of a row's switch: at the right of the row, its middle on the row's middle. The
/// switch draws from the top of its place, so the place is as high as the switch with its
/// touch margin; a taller place would move the switch below the words.
pub fn switch_spot(row: Rect) -> Rect {
    let size = switch::TRACK + vec2(12.0, 12.0);
    Rect::from_center_size(
        pos2(row.right() - SWITCH_SPOT / 2.0, row.center().y),
        vec2(SWITCH_SPOT, size.y),
    )
}

/// "Show on": a switch for each known device. Returns the device whose switch was used,
/// with its new value, and whether "Devices" was pressed when no device is paired.
#[derive(Default)]
pub struct ShowOn {
    pub changed: Option<(String, bool)>,
    pub to_devices: bool,
}

pub fn show_on(
    ui: &mut Ui,
    id_salt: &str,
    title: &str,
    note: Option<&str>,
    devices: &[Shown],
) -> ShowOn {
    let mut out = ShowOn::default();
    heading(ui, title);
    if let Some(note) = note {
        line(ui, note, 13.0);
    }
    if devices.is_empty() {
        line(ui, crate::connections::words::NO_DEVICE_LINE, 15.0);
        ui.add_space(8.0);
        let button = Button {
            width: Width::Exact(ui.available_width(), 44.0),
            ..Button::new(Id::NULL.with((id_salt, "devices")), "Devices")
        };
        out.to_devices = key::button(ui, &button).acted;
        return out;
    }
    let names: Vec<&str> = devices.iter().map(|device| device.name.as_str()).collect();
    let shown = words::shown_device_names(&names);
    for (index, device) in devices.iter().enumerate() {
        let mut on = device.shown;
        let id = Id::NULL.with((id_salt, device.id.as_str()));
        let picture = picture_of_device(&device.name);
        if switch_row(ui, id, Some(picture), &shown[index], &mut on) {
            out.changed = Some((device.id.clone(), on));
        }
    }
    out
}

/// Two parts side by side when the sunk part is 640 wide or more, else one below the other.
/// The view goes into each part, so that both can change it.
/// The space between the two columns of an open part.
pub const COLUMN_GAP: f32 = 24.0;

pub fn split<V, A, B>(
    ui: &mut Ui,
    view: &mut V,
    left: impl FnOnce(&mut Ui, &mut V) -> A,
    right: impl FnOnce(&mut Ui, &mut V) -> B,
) -> (A, B) {
    if rows::two_columns(ui.available_width()) {
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.x = COLUMN_GAP;
            ui.columns(2, |cols| {
                // ui.columns justifies its text; the open part is left-aligned, so each column says so.
                let a = cols[0]
                    .with_layout(Layout::top_down(Align::Min), |ui| left(ui, view))
                    .inner;
                let b = cols[1]
                    .with_layout(Layout::top_down(Align::Min), |ui| right(ui, view))
                    .inner;
                (a, b)
            })
        })
        .inner
    } else {
        let a = left(ui, view);
        ui.add_space(14.0);
        let b = right(ui, view);
        (a, b)
    }
}

/// A picture alone, soft, without a face: a cross to take something away. 40 by 40 with
/// its own touch area. Returns true when it is pressed.
pub fn icon_button(ui: &mut Ui, id: Id, picture: &str, label: &str) -> bool {
    let (area, response) = ui.allocate_exact_size(vec2(40.0, 40.0), Sense::click());
    let response = response.on_hover_text(label);
    let (acted, _) = key::press(ui, id, true, &response);
    if response.has_focus() && key::keyboard_in_use(ui) {
        key::outline(ui.painter(), area, 12.0);
    }
    let colour = if response.hovered() { TEXT } else { SOFT };
    key::picture(ui.painter(), area.center(), picture, 18.0, colour);
    acted
}

/// "Show on" of a connection: a switch's change is written to the handle, and "Devices"
/// asks the window to open Devices. `title` is its heading, `note` a soft line under it.
pub fn show_on_column(
    ui: &mut Ui,
    handle: &Handle,
    view: &mut ConnectionsView,
    connection: &'static str,
    title: &str,
    note: Option<&str>,
    devices: &[Shown],
) -> Option<Go> {
    let out = show_on(ui, connection, title, note, devices);
    if let Some((device, on)) = out.changed {
        view.tell(handle.set_device(connection, &device, on));
    }
    out.to_devices.then_some(Go::Devices)
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Rect, pos2, vec2};

    #[test]
    fn a_switch_stands_on_the_middle_line_of_its_words() {
        let row = Rect::from_min_size(pos2(0.0, 100.0), vec2(324.0, ROW_HEIGHT));
        let spot = switch_spot(row);
        assert_eq!(spot.center().y, row.center().y);
        assert_eq!(spot.right(), row.right());
        assert_eq!(spot.height(), switch::TRACK.y + 12.0);
    }

    #[test]
    fn a_device_shows_the_picture_its_name_says_so_an_ipad_is_a_tablet() {
        assert_eq!(picture_of_device("Office iPad"), "device-tablet");
        assert_eq!(picture_of_device("Tablet"), "device-tablet");
        assert_eq!(picture_of_device("River's phone"), "device-mobile");
    }
}
