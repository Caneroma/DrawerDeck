//! The Add a device card (420px): the pairing code on white, its three steps and
//! Copy link, which reads "Copied" for 1.5 s. Until the first code exists the
//! white square shows a running bar instead.

use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, CornerRadius, Id, Margin, Pos2, Rect, Sense, vec2};

use crate::helpers::QrMatrix;
use crate::look::colors::{PANEL, RUNNING, SOFT, TEXT, TRAY};
use crate::look::fonts;
use crate::look::key::{self, Button, Width};
use crate::qr_plan::plan_qr;
use crate::theme;

/// The white square that holds the code, in logical pixels.
pub const CODE_SIDE: f32 = 232.0;
const CODE_CORNER: u8 = 16;
/// Said under the small code, which opens large when pressed.
pub const LARGER_HINT: &str = "Click the code to make it larger.";
/// What a screen reader says for the code.
const CODE_NAME: &str = "Pairing code. Press to show it larger.";
/// How long "Copied" stays on Copy link.
pub const COPIED_DURATION: Duration = Duration::from_millis(1500);
const CARD_WIDTH: f32 = 420.0;
const CARD_PADDING: f32 = 20.0;
const CARD_CORNER: u8 = 16;
const COPY_HEIGHT: f32 = 44.0;
/// The steps are indented, their numbers take 20px and the words start 34px in.
const STEP_INDENT: f32 = 14.0;
const STEP_NUMBER_WIDTH: f32 = 20.0;
/// The height of one line of a step.
const STEP_LINE: f32 = 21.0;

/// The pairing code and its link, as the card shows them.
pub struct PairingView<'a> {
    /// The code on screen and its link. `None` until the first code exists.
    pub code: Option<(&'a str, &'a Result<QrMatrix, String>)>,
    /// The `https://` pairing link to copy. `None` when browsers are off.
    pub pairing_link: Option<&'a str>,
    /// The Copy button pressed, while its "Copied" note is due.
    pub copied: Option<LinkCopy>,
}

/// Which link a Copy button asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkCopy {
    /// The `https://` pairing link the QR encodes.
    Pairing,
}

/// What the user asked for on the card.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PairingAction {
    Copy(LinkCopy),
    /// Show the code large.
    Enlarge,
}

/// Whether a "Copied" note set at `copied_at` is still due at `now`.
pub fn copied_note_active(copied_at: Option<Instant>, now: Instant) -> bool {
    copied_at.is_some_and(|at| now.duration_since(at) < COPIED_DURATION)
}

/// The label of the Copy link button: "Copied" while its note is due.
pub fn copy_label(copied: bool) -> &'static str {
    if copied { "Copied" } else { "Copy link" }
}

/// The three steps, in order.
pub fn pairing_steps() -> [&'static str; 3] {
    [
        "Point your phone's camera at the code.",
        "Open the link. Your browser warns you once, because the connection goes straight to this PC.",
        "Press Allow here on the PC.",
    ]
}

/// Draws the card. Returns the Copy link press or the press on the code, if any.
pub fn add_card(ui: &mut egui::Ui, view: &PairingView<'_>) -> Option<PairingAction> {
    let mut action = None;
    egui::Frame::NONE
        .fill(PANEL)
        .corner_radius(CornerRadius::same(CARD_CORNER))
        .inner_margin(Margin::same(CARD_PADDING as i8))
        .show(ui, |ui| {
            ui.set_width(CARD_WIDTH - 2.0 * CARD_PADDING);
            ui.label(
                egui::RichText::new("Add a device")
                    .font(fonts::medium(19.0))
                    .color(TEXT),
            );
            ui.add_space(7.0);
            ui.vertical_centered(|ui| {
                if code_square(ui, view) {
                    action = Some(PairingAction::Enlarge);
                }
                if matches!(view.code, Some((_, Ok(_)))) {
                    ui.label(
                        egui::RichText::new(LARGER_HINT)
                            .font(fonts::text(14.0))
                            .color(SOFT),
                    );
                }
            });
            ui.add_space(7.0);
            for (index, text) in pairing_steps().into_iter().enumerate() {
                step(ui, index + 1, text);
            }
            ui.add_space(5.0);
            if view.pairing_link.is_some() {
                let copied = view.copied == Some(LinkCopy::Pairing);
                let label = copy_label(copied);
                let button = Button {
                    words: Some(label),
                    width: Width::Exact(ui.available_width(), COPY_HEIGHT),
                    ..Button::new(Id::NULL.with("devices-copy-link"), label)
                };
                if key::button(ui, &button).acted {
                    action = Some(PairingAction::Copy(LinkCopy::Pairing));
                }
            }
        });
    action
}

/// The white square: the code when there is one, a running bar while there is not.
/// The code is pressed like a button (a click, Enter or Space); returns whether it was.
fn code_square(ui: &mut egui::Ui, view: &PairingView<'_>) -> bool {
    let (rect, _) = ui.allocate_exact_size(vec2(CODE_SIDE, CODE_SIDE), Sense::hover());
    ui.painter()
        .rect_filled(rect, CornerRadius::same(CODE_CORNER), Color32::WHITE);
    let Some((_, Ok(matrix))) = view.code else {
        no_code(ui, rect, view.code);
        return false;
    };
    let layout = plan_qr(matrix.size(), CODE_SIDE);
    let origin = rect.min + vec2(layout.offset_px as f32, layout.offset_px as f32);
    paint_modules(ui.painter(), origin, layout.cell_px as f32, matrix);

    let id = Id::NULL.with("devices-code");
    let response = ui
        .interact(rect, id, Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let (acted, _) = key::press(ui, id, true, &response);
    if response.has_focus() && key::keyboard_in_use(ui) {
        key::outline(ui.painter(), rect, f32::from(CODE_CORNER));
    }
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, CODE_NAME));
    acted
}

/// The dark modules of `matrix`, each `cell` points wide, from `origin`.
pub(super) fn paint_modules(painter: &egui::Painter, origin: Pos2, cell: f32, matrix: &QrMatrix) {
    for run in matrix.row_runs() {
        let min = origin + vec2(run.col as f32 * cell, run.row as f32 * cell);
        let module = Rect::from_min_size(min, vec2(run.len as f32 * cell, cell));
        painter.rect_filled(module, CornerRadius::ZERO, Color32::BLACK);
    }
}

/// What stands in the white square without a code: the running bar while one is
/// made, or why it could not be drawn.
pub(super) fn no_code(
    ui: &mut egui::Ui,
    rect: Rect,
    code: Option<(&str, &Result<QrMatrix, String>)>,
) {
    match code {
        None => running_bar(ui, rect),
        Some((_, Err(error))) => {
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                format!("Couldn't draw the code: {error}"),
                fonts::text(13.0),
                theme::danger(),
            );
        }
        Some((_, Ok(_))) => {}
    }
}

/// The running bar: a dark slot with an amber bar going to and fro, while a code is made.
fn running_bar(ui: &mut egui::Ui, square: Rect) {
    const SLOT_WIDTH: f32 = 120.0;
    const BAR_WIDTH: f32 = 34.0;
    let slot = Rect::from_center_size(square.center(), vec2(SLOT_WIDTH, 8.0));
    ui.painter().rect_filled(slot, CornerRadius::same(4), TRAY);
    let travel = SLOT_WIDTH - BAR_WIDTH;
    let offset = key::running_bar_offset(ui.input(|input| input.time) as f32) / 16.0 * travel;
    let bar = Rect::from_min_size(slot.min + vec2(offset, 0.0), vec2(BAR_WIDTH, 8.0));
    ui.painter()
        .rect_filled(bar, CornerRadius::same(4), RUNNING);
    ui.ctx().request_repaint();
}

/// One numbered step: the number, then the words, both in the same colour.
fn step(ui: &mut egui::Ui, number: usize, text: &str) {
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.add_space(STEP_INDENT);
        let (number_box, _) =
            ui.allocate_exact_size(vec2(STEP_NUMBER_WIDTH, STEP_LINE), Sense::hover());
        ui.painter().text(
            number_box.left_center(),
            egui::Align2::LEFT_CENTER,
            format!("{number}."),
            fonts::text(15.0),
            TEXT,
        );
        ui.add(
            egui::Label::new(
                egui::RichText::new(text)
                    .font(fonts::text(15.0))
                    .color(TEXT)
                    .line_height(Some(STEP_LINE)),
            )
            .wrap(),
        );
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copy_link_reads_copied_only_while_its_note_is_due() {
        assert_eq!(copy_label(false), "Copy link");
        assert_eq!(copy_label(true), "Copied");
        let start = Instant::now();
        assert!(copied_note_active(
            Some(start),
            start + Duration::from_millis(1499)
        ));
        assert!(!copied_note_active(
            Some(start),
            start + Duration::from_millis(1500)
        ));
        assert!(!copied_note_active(None, start));
        assert_eq!(COPIED_DURATION, Duration::from_millis(1500));
    }

    #[test]
    fn the_steps_say_what_to_do_on_the_phone_and_on_the_pc() {
        let steps = pairing_steps();
        assert_eq!(steps[0], "Point your phone's camera at the code.");
        assert_eq!(steps[2], "Press Allow here on the PC.");
        for step in steps {
            assert!(!step.contains('!'));
            assert!(!step.contains('\u{2014}'));
        }
    }
}
