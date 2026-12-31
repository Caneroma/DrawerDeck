//! The waiting connection request, shown on top of "Your devices" with an amber
//! border. It opens with a spring (damping 1, response 0.34 s). Allow is off for the first second and never acts by itself;
//! Refuse acts at once. The card goes when its request ends or its device leaves.

use std::f32::consts::TAU;

use eframe::egui::{
    self, Align, CornerRadius, Layout, Margin, Rect, Sense, Stroke, UiBuilder, pos2, vec2,
};

use crate::helpers::approval_wording;
use crate::look::colors::{AMBER, GREEN, PANEL, RUNNING, SOFT, TEXT};
use crate::look::fonts;
use crate::look::key::{self, Button, Width};
use crate::look::lines::{Line, Lines};
use crate::look::motion;
use crate::look::notice::{Action, Notice};

/// How long the opening spring takes to settle, in seconds.
pub const OPEN_RESPONSE: f32 = 0.34;
/// How far the card comes down into its place while it opens.
const OPEN_SLIDE: f32 = 10.0;
const CORNER: u8 = 14;
/// The amber border, and the room inside it.
const BORDER: f32 = 2.0;
const PADDING_X: i8 = 12;
const PADDING_Y: i8 = 10;
/// The boxes of the title and of the soft lines.
const TITLE_LINE: f32 = 21.6;
const SOFT_LINE: f32 = 18.9;
const BUTTON_GAP: f32 = 10.0;
const BUTTON_HEIGHT: f32 = 44.0;
/// A button with its side.
const BUTTON_ROW: f32 = 48.0;
const ALLOW_WIDTH: f32 = 71.0;
const REFUSE_WIDTH: f32 = 82.0;

/// The request as the card shows it.
pub struct RequestView {
    /// The name the window shows for the device.
    pub device_name: String,
    /// True when a browser asks, not another kind of client.
    pub browser: bool,
    /// "This replaces the earlier ..." when the request replaces a phone.
    pub replaces: Option<String>,
}

/// How far a critically damped spring has opened after `elapsed` seconds: 0 at
/// the start, 1 once settled. It never overshoots.
pub fn open_progress(elapsed: f32) -> f32 {
    if elapsed <= 0.0 {
        return 0.0;
    }
    let x = TAU / OPEN_RESPONSE * elapsed;
    (1.0 - (1.0 + x) * (-x).exp()).clamp(0.0, 1.0)
}

/// The notice on top of another section while a request waits for Devices. Its
/// one button, Look, opens Devices; nothing is answered from here.
pub fn notice(device_name: &str) -> Notice {
    Notice {
        logo: None,
        picture: "device-mobile",
        colour: AMBER.bright,
        title: format!("{device_name} wants to connect"),
        line: "Only allow it if this is you.".to_string(),
        command: None,
        meter: None,
        copied: false,
        buttons: vec![Action {
            words: "Look",
            tint: AMBER,
            lit: true,
        }],
    }
}

/// Draws the card for the front request. Returns `Some(true)` for Allow and
/// `Some(false)` for Refuse; never decides on its own. `opened_for` is the
/// time since the card was first drawn; `approve_ready` is false until the
/// first second is over.
pub fn approval(
    ui: &mut egui::Ui,
    request: &RequestView,
    more_waiting: usize,
    approve_ready: bool,
    opened_for: f32,
    scroll_to_approval: &mut bool,
) -> Option<bool> {
    let progress = if motion::reduced() {
        1.0
    } else {
        open_progress(opened_for)
    };
    // The card's own height, measured on the last frame, is kept in its place
    // from the start, so nothing below moves while it opens. It is drawn whole
    // and fades and slides in, so Refuse is there to press from the first frame.
    let height_id = ui.scope_id().with("request-height");
    let natural: Option<f32> = ui.data(|data| data.get_temp(height_id));
    let width = ui.available_width();
    let (slot, _) = ui.allocate_exact_size(vec2(width, natural.unwrap_or(0.0)), Sense::hover());
    let lift = (1.0 - progress) * OPEN_SLIDE;
    let mut child = ui.new_child(
        UiBuilder::new()
            .max_rect(Rect::from_min_size(
                slot.min - vec2(0.0, lift),
                vec2(width, ui.ctx().content_rect().height()),
            ))
            .layout(Layout::top_down(Align::LEFT)),
    );
    // It starts at a tenth so that it is painted, and pressable, from the first frame.
    child.multiply_opacity(0.1 + 0.9 * progress);
    let mut decision = None;
    let card = egui::Frame::NONE
        .fill(PANEL)
        .stroke(Stroke::new(BORDER, RUNNING))
        .corner_radius(CornerRadius::same(CORNER))
        .inner_margin(Margin::symmetric(PADDING_X, PADDING_Y))
        .show(&mut child, |ui| {
            let inner = width - 2.0 * (BORDER + f32::from(PADDING_X));
            ui.set_width(inner);
            // One row: the words on the left, Allow and Refuse on the right. It
            // is as high as the taller of the two, and both stand in its middle.
            let buttons_width = ALLOW_WIDTH + BUTTON_GAP + REFUSE_WIDTH;
            let (title, caution) = approval_wording(&request.device_name, request.browser);
            let mut lines = vec![
                Line::new(&title, fonts::medium(16.0), TEXT, TITLE_LINE),
                Line::new(caution, fonts::text(14.0), SOFT, SOFT_LINE),
            ];
            if let Some(replaces) = &request.replaces {
                lines.push(Line::new(replaces, fonts::text(14.0), SOFT, SOFT_LINE));
            }
            let words = Lines::lay(ui, inner - buttons_width - BUTTON_GAP, &lines);
            let height = words.height.max(BUTTON_ROW);
            let (row, _) = ui.allocate_exact_size(vec2(inner, height), Sense::hover());
            words.paint(
                ui.painter(),
                pos2(row.left(), row.center().y - words.height / 2.0),
            );
            let spot = Rect::from_min_size(
                pos2(
                    row.right() - buttons_width,
                    row.center().y - BUTTON_ROW / 2.0,
                ),
                vec2(buttons_width, BUTTON_ROW),
            );
            let mut buttons = ui.new_child(
                UiBuilder::new()
                    .max_rect(spot)
                    .layout(Layout::left_to_right(Align::Min)),
            );
            buttons.spacing_mut().item_spacing.x = BUTTON_GAP;
            let allow = Button {
                words: Some("Allow"),
                tint: GREEN,
                lit: true,
                enabled: approve_ready,
                width: Width::Exact(ALLOW_WIDTH, BUTTON_HEIGHT),
                ..Button::new(buttons.scope_id().with("allow"), "Allow")
            };
            if key::button(&mut buttons, &allow).acted && approve_ready {
                decision = Some(true);
            }
            let refuse = Button {
                words: Some("Refuse"),
                width: Width::Exact(REFUSE_WIDTH, BUTTON_HEIGHT),
                ..Button::new(buttons.scope_id().with("refuse"), "Refuse")
            };
            if key::button(&mut buttons, &refuse).acted {
                decision = Some(false);
            }
            if more_waiting > 0 {
                let label = if more_waiting == 1 {
                    "1 more request is waiting.".to_string()
                } else {
                    format!("{more_waiting} more requests are waiting.")
                };
                ui.add_space(6.0);
                ui.label(
                    egui::RichText::new(label)
                        .font(fonts::text(13.0))
                        .color(SOFT),
                );
            }
        });
    let natural_now = card.response.rect.height();
    ui.data_mut(|data| data.insert_temp::<f32>(height_id, natural_now));
    if progress < 1.0 || natural.is_none() {
        ui.ctx().request_repaint();
    }
    // The card is brought into view once its height is known, with the slide above it in view too.
    if let (true, Some(height)) = (*scroll_to_approval, natural) {
        let lifted = Rect::from_min_size(
            slot.min - vec2(0.0, OPEN_SLIDE),
            vec2(width, height + OPEN_SLIDE),
        );
        ui.scroll_to_rect(lifted, None);
        *scroll_to_approval = false;
    }
    decision
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_request_opens_from_nothing_to_all_of_it_with_a_spring_that_never_overshoots() {
        assert_eq!(open_progress(0.0), 0.0);
        assert_eq!(open_progress(-1.0), 0.0);
        let mut last = 0.0;
        for step in 1..=100 {
            let at = step as f32 * 0.01;
            let now = open_progress(at);
            assert!(now >= last, "it only opens: {now} after {last} at {at}");
            assert!(now <= 1.0);
            last = now;
        }
        assert!(
            open_progress(OPEN_RESPONSE) > 0.98,
            "nearly open at the response time"
        );
        assert!(open_progress(1.0) > 0.9999, "open after a second");
    }
}
