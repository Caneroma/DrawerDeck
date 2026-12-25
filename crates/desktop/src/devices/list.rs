//! One row of "Your devices": a picture in a tray, the name, "Connected now" with
//! its dot or "Last here ...", and Remove. Remove turns the row into "Remove iPad?
//! It has to be connected again." with Remove (coral) and Keep. A long name is cut
//! with "…" and never touches the buttons.

use eframe::egui::{
    self, CornerRadius, Id, Layout, Painter, Rect, RichText, Sense, UiBuilder, Vec2, pos2, vec2,
};

use super::{DeviceAction, removal_prompt};
use crate::device_model::{self, DeviceRow, SeenStatus};
use crate::helpers::PairedDevice;
use crate::look::colors::{CONNECTED, CORAL, PANEL, SOFT, TEXT, TRAY};
use crate::look::fonts;
use crate::look::key::{self, Button, Width};
use crate::look::lines::{Line, Lines};

const ROW_CORNER: u8 = 14;
const ROW_PADDING_X: f32 = 14.0;
const ROW_PADDING_Y: i8 = 12;
/// The boxes of the name and of the line under it.
const NAME_LINE: f32 = 21.6;
const SEEN_LINE: f32 = 18.9;
/// The dot in front of "Connected now".
const DOT_RADIUS: f32 = 3.0;
const DOT_GAP: f32 = 6.0;
const TRAY_SIDE: f32 = 44.0;
const TRAY_CORNER: u8 = 12;
const PICTURE_SIZE: f32 = 22.0;
const TEXT_GAP: f32 = 12.0;
/// Remove and Keep: the same size, so a row's buttons line up.
const BUTTON: Vec2 = vec2(90.0, 44.0);
/// A button with its side.
const BUTTON_ROW: f32 = 48.0;

/// Draws one device's row and returns what the user asked for on it.
pub fn device_row(
    ui: &mut egui::Ui,
    device: &PairedDevice,
    now_ms: u64,
    confirming: bool,
) -> DeviceAction {
    let row = device_model::device_row(device, now_ms);
    let mut action = DeviceAction::None;
    // The width of the column, taken outside the frame, so that every row is as wide as the others.
    let outer = ui.available_width();
    let inner = outer - 2.0 * ROW_PADDING_X;
    egui::Frame::NONE
        .fill(PANEL)
        .corner_radius(CornerRadius::same(ROW_CORNER))
        .inner_margin(egui::Margin::symmetric(ROW_PADDING_X as i8, ROW_PADDING_Y))
        .show(ui, |ui| {
            ui.set_width(inner);
            let text_left = TRAY_SIDE + TEXT_GAP;
            if confirming {
                ui.horizontal_top(|ui| {
                    // The gaps are the explicit ones; the default spacing would make the row wider than its column.
                    ui.spacing_mut().item_spacing.x = 0.0;
                    let (spot, _) =
                        ui.allocate_exact_size(vec2(TRAY_SIDE, TRAY_SIDE), Sense::hover());
                    tray(ui.painter(), spot, row.picture);
                    ui.add_space(TEXT_GAP);
                    ui.allocate_ui_with_layout(
                        vec2(inner - text_left, 0.0),
                        Layout::top_down(egui::Align::LEFT),
                        |ui| {
                            ui.set_min_width(inner - text_left);
                            question(ui, &removal_prompt(&device.shown), &mut action, device);
                        },
                    );
                });
                return;
            }
            if remove_row(ui, inner, &row, device) {
                action = DeviceAction::Ask(device.id.clone());
            }
        });
    action
}

/// The picture, the name over its second line, and Remove, all in the middle of
/// one row. Returns true when Remove is pressed.
fn remove_row(ui: &mut egui::Ui, inner: f32, row: &DeviceRow, device: &PairedDevice) -> bool {
    let text_left = TRAY_SIDE + TEXT_GAP;
    let text_width = inner - text_left - TEXT_GAP - BUTTON.x;
    let online = row.status == SeenStatus::Online;
    let seen = device_model::status_line(&row.status);
    let mut lines = vec![Line {
        one_row: true,
        ..Line::new(&row.name, fonts::medium(16.0), TEXT, NAME_LINE)
    }];
    if let Some(seen) = &seen {
        lines.push(Line {
            one_row: true,
            indent: if online {
                2.0 * DOT_RADIUS + DOT_GAP
            } else {
                0.0
            },
            ..Line::new(seen, fonts::text(14.0), SOFT, SEEN_LINE)
        });
    }
    let words = Lines::lay(ui, text_width, &lines);
    let height = words.height.max(BUTTON_ROW);
    let (area, _) = ui.allocate_exact_size(vec2(inner, height), Sense::hover());
    let spot = Rect::from_center_size(
        pos2(area.left() + TRAY_SIDE / 2.0, area.center().y),
        vec2(TRAY_SIDE, TRAY_SIDE),
    );
    tray(ui.painter(), spot, row.picture);
    let at = pos2(
        area.left() + text_left,
        area.center().y - words.height / 2.0,
    );
    words.paint(ui.painter(), at);
    if online && seen.is_some() {
        // Level with the second line, which stands a little above its box's middle.
        let dot = pos2(
            at.x + DOT_RADIUS,
            at.y + words.height - SEEN_LINE / 2.0 - 1.0,
        );
        ui.painter().circle_filled(dot, DOT_RADIUS, CONNECTED);
    }
    let spot = Rect::from_min_size(
        pos2(area.right() - BUTTON.x, area.center().y - BUTTON_ROW / 2.0),
        vec2(BUTTON.x, BUTTON_ROW),
    );
    let remove = Button {
        words: Some("Remove"),
        width: Width::Exact(BUTTON.x, BUTTON.y),
        ..Button::new(remove_id(device), "Remove")
    };
    key::button(&mut ui.new_child(UiBuilder::new().max_rect(spot)), &remove).acted
}

fn remove_id(device: &PairedDevice) -> Id {
    Id::NULL.with(("devices-remove", device.id.as_str()))
}

/// The picture in its tray: a phone, a tablet or a PC.
fn tray(painter: &Painter, rect: Rect, picture: &str) {
    painter.rect_filled(rect, CornerRadius::same(TRAY_CORNER), TRAY);
    key::picture(painter, rect.center(), picture, PICTURE_SIZE, TEXT);
}

/// The question in place of the name, with Remove and Keep under it.
fn question(ui: &mut egui::Ui, text: &str, action: &mut DeviceAction, device: &PairedDevice) {
    ui.add(egui::Label::new(RichText::new(text).font(fonts::text(14.0)).color(TEXT)).wrap());
    ui.add_space(8.0);
    let remove_it = Id::NULL.with(("devices-confirm", device.id.as_str()));
    let keep_it = Id::NULL.with(("devices-keep", device.id.as_str()));
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        let remove = Button {
            words: Some("Remove"),
            tint: CORAL,
            lit: true,
            width: Width::Exact(BUTTON.x, BUTTON.y),
            ..Button::new(remove_it, "Remove")
        };
        if key::button(ui, &remove).acted {
            *action = DeviceAction::Remove(device.id.clone());
        }
        let keep = Button {
            words: Some("Keep"),
            width: Width::Exact(BUTTON.x, BUTTON.y),
            ..Button::new(keep_it, "Keep")
        };
        if key::button(ui, &keep).acted {
            *action = DeviceAction::Cancel;
        }
    });
    // The keyboard starts on Keep, and Esc keeps the device too.
    let seen = Id::NULL.with(("devices-question", device.id.as_str()));
    let frame = ui.ctx().cumulative_frame_nr();
    let before = ui.ctx().data(|d| d.get_temp::<u64>(seen));
    ui.ctx().data_mut(|d| d.insert_temp(seen, frame));
    let appeared = before.is_none_or(|last| last + 1 < frame);
    key::answers(ui, &[remove_it, keep_it], appeared.then_some(1));
    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        *action = DeviceAction::Cancel;
        ui.ctx().memory_mut(|m| m.request_focus(remove_id(device)));
    }
}
