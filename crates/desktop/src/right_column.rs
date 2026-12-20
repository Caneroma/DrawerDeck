//! Pairing column: the pairing request card (when one is waiting) and the
//! Pair a phone card. The QR code takes the card width; the numbered steps and
//! the Copy buttons sit below it. Narrow and wide windows use the same card.

use std::time::Instant;

use deck_protocol::Scope;
use eframe::egui::{
    self, Align, Color32, CornerRadius, Margin, Rect, RichText, Sense, Stroke, pos2, vec2,
};

use crate::helpers::{QrMatrix, access_labels, approval_wording};
use crate::host::HostInfo;
use crate::qr_plan::{plan_qr, qr_side};
use crate::theme::{self, amber_edge, amber_wash, body, danger, muted, sans_medium, warning, well};
use crate::widgets::{
    Tone, card, detail_row, muted_wrapped, pill_button, remaining_column, section_title,
    status_dot, step_row, well_text,
};

/// Height of the Pair a phone card above the QR: padding, title and the Wi-Fi line.
const PAIRING_CHROME_HEIGHT: f32 = 80.0;
/// Room under the QR for the Copy buttons and the browser toggle, so both stay
/// on screen in a short window. The steps and the note may scroll.
const BUTTONS_AREA_HEIGHT: f32 = 120.0;
/// How long the inline "Copied" stays on a Copy button.
pub const COPIED_DURATION: std::time::Duration = std::time::Duration::from_secs(2);

/// Where the pairing card is drawn. Both carry the visible height of the
/// scroll area so the QR shrinks in short windows (never below `QR_MIN_SIDE`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PairingLayout {
    Stacked { viewport_height: f32 },
    Wide { viewport_height: f32 },
}

impl PairingLayout {
    fn viewport_height(self) -> f32 {
        match self {
            PairingLayout::Stacked { viewport_height }
            | PairingLayout::Wide { viewport_height } => viewport_height,
        }
    }
}

/// Which pairing code the QR shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QrMode {
    /// The pairing link for the Open Deck app.
    Phone,
    /// The browser link, for a phone camera to open the web version.
    Browser,
}

/// Copy of the request shown on the pairing request card.
pub struct ApprovalDisplay {
    pub device_name: String,
    pub address: String,
    pub scopes: Vec<Scope>,
    /// True when a browser asks, not a phone app.
    pub browser: bool,
    /// "This replaces the earlier ..." when the request replaces a phone.
    pub replaces: Option<String>,
}

/// What the pairing card shows.
pub struct PairingView<'a> {
    pub info: &'a HostInfo,
    /// The code on screen and its link. `None` until the first code exists.
    pub code: Option<(&'a str, &'a Result<QrMatrix, String>)>,
    pub mode: QrMode,
    /// Browsers are allowed and a browser link exists: show both Copy buttons and the toggle.
    pub browser_ready: bool,
    /// The Copy button pressed, while its "Copied" note is due.
    pub copied: Option<LinkCopy>,
}

/// Which link a Copy button asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkCopy {
    Phone,
    Browser,
}

/// What the user asked for on the pairing card.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PairingAction {
    Copy(LinkCopy),
    ToggleMode,
}

/// Whether a "Copied" note set at `copied_at` is still due at `now`.
pub fn copied_note_active(copied_at: Option<Instant>, now: Instant) -> bool {
    copied_at.is_some_and(|at| now.duration_since(at) < COPIED_DURATION)
}

/// Draws the pairing request card. Returns `Some(true)` for Approve and
/// `Some(false)` for Deny; never decides on its own.
pub fn approval(
    ui: &mut egui::Ui,
    approval: &ApprovalDisplay,
    more_waiting: usize,
    scroll_to_approval: &mut bool,
) -> Option<bool> {
    let (decision, card_rect) = approval_card(ui, approval, more_waiting);
    if *scroll_to_approval {
        ui.scroll_to_rect(card_rect, Some(Align::TOP));
        *scroll_to_approval = false;
    }
    decision
}

/// Draws the Pair a phone card. Returns the button or toggle pressed, if any.
pub fn pairing_card(
    ui: &mut egui::Ui,
    view: PairingView<'_>,
    layout: PairingLayout,
) -> Option<PairingAction> {
    let mut action = None;
    card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        section_title(ui, "Pair a phone");
        let info = view.info;
        if !info.dev && !info.bind_is_loopback {
            ui.add_space(4.0);
            muted_wrapped(ui, "Your phone needs to be on the same Wi-Fi as this PC.");
        }
        ui.add_space(12.0);
        let Some((_, matrix)) = view.code else {
            muted_wrapped(ui, "Generating a fresh pairing code…");
            return;
        };
        let width = ui.available_width();
        let budget = layout.viewport_height() - PAIRING_CHROME_HEIGHT - BUTTONS_AREA_HEIGHT;
        match matrix {
            Ok(matrix) => draw_qr(ui, matrix, qr_side(width, Some(budget)), width),
            Err(error) => {
                well_text(
                    ui,
                    &format!("Couldn't render the pairing QR code: {error}"),
                    danger(),
                );
            }
        }
        ui.add_space(12.0);
        action = steps_and_buttons(ui, &view);
    });
    action
}

/// The Copy buttons and the browser toggle sit right under the QR, so they stay
/// on screen in short windows. The three steps and the refresh note follow.
fn steps_and_buttons(ui: &mut egui::Ui, view: &PairingView<'_>) -> Option<PairingAction> {
    let mut action = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
        let phone_copied = view.copied == Some(LinkCopy::Phone);
        let label = if phone_copied {
            "Copied"
        } else {
            "Copy pairing link"
        };
        if pill_button(ui, label, Tone::Quiet, vec2(170.0, 40.0)).clicked() {
            action = Some(PairingAction::Copy(LinkCopy::Phone));
        }
        if view.browser_ready {
            let browser_copied = view.copied == Some(LinkCopy::Browser);
            let label = if browser_copied {
                "Copied"
            } else {
                "Copy browser link"
            };
            if pill_button(ui, label, Tone::Quiet, vec2(178.0, 40.0)).clicked() {
                action = Some(PairingAction::Copy(LinkCopy::Browser));
            }
        }
    });

    if view.browser_ready {
        ui.add_space(4.0);
        let label = match view.mode {
            QrMode::Phone => "Pair a browser instead",
            QrMode::Browser => "Pair the Open Deck app instead",
        };
        let toggle =
            egui::Button::new(RichText::new(label).size(13.5).color(theme::text())).frame(false);
        if ui.add(toggle).clicked() {
            action = Some(PairingAction::ToggleMode);
        }
        let showing = match view.mode {
            QrMode::Phone => "Showing the code for the Open Deck app.",
            QrMode::Browser => "Showing the code for a browser. Opens the web version.",
        };
        muted_wrapped(ui, showing);
    }

    ui.add_space(12.0);
    let (first, second, third) = match view.mode {
        QrMode::Phone => (
            "Open Deck on your phone and tap Scan QR on PC.",
            "Scan this code with the phone.",
            "Approve the pairing request that appears in this window.",
        ),
        QrMode::Browser => (
            "Point the camera on your phone at this code.",
            "Open the link it shows in the browser.",
            "Approve the browser request that appears in this window.",
        ),
    };
    step_row(ui, 1, first);
    step_row(ui, 2, second);
    step_row(ui, 3, third);

    ui.add_space(6.0);
    let ttl = view.info.ttl_secs;
    muted_wrapped(
        ui,
        &format!(
            "A new code appears on its own. Each code works once and expires after {ttl} seconds."
        ),
    );
    action
}

/// Allocates `width` by the tile height and paints the code centred in it.
fn draw_qr(ui: &mut egui::Ui, matrix: &QrMatrix, side: f32, width: f32) {
    let layout = plan_qr(matrix.size(), side);
    let tile = layout.tile_px as f32;
    let (row_rect, _) = ui.allocate_exact_size(vec2(width, tile), Sense::hover());
    let origin = pos2(
        (row_rect.center().x - tile / 2.0).round(),
        row_rect.min.y.round(),
    );
    paint_qr(ui.painter(), origin, matrix, &layout);
}

fn approval_card(
    ui: &mut egui::Ui,
    approval: &ApprovalDisplay,
    more_waiting: usize,
) -> (Option<bool>, Rect) {
    let mut decision = None;
    let response = egui::Frame::NONE
        .fill(amber_wash())
        .stroke(Stroke::new(1.5, warning()))
        .corner_radius(CornerRadius::same(theme::CARD_RADIUS))
        .inner_margin(Margin::same(20))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let (title, caution) = approval_wording(approval.browser);
            ui.add(
                egui::Label::new(
                    RichText::new(title)
                        .font(theme::display(22.0))
                        .color(theme::text()),
                )
                .wrap(),
            );
            ui.add_space(8.0);

            detail_row(ui, "Device", |ui| {
                ui.add(
                    egui::Label::new(
                        RichText::new(&approval.device_name)
                            .font(sans_medium(14.0))
                            .color(theme::text()),
                    )
                    .wrap(),
                );
            });
            if let Some(replaces) = &approval.replaces {
                ui.add(egui::Label::new(RichText::new(replaces).size(13.5).color(body())).wrap());
            }
            detail_row(ui, "Address", |ui| {
                ui.add(
                    egui::Label::new(
                        RichText::new(&approval.address)
                            .monospace()
                            .size(12.5)
                            .color(theme::text()),
                    )
                    .wrap(),
                );
            });
            detail_row(ui, "Access", |ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                for label in access_labels(&approval.scopes) {
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        status_dot(ui, body(), 3.0);
                        ui.label(RichText::new(label).size(13.5).color(theme::text()));
                    });
                }
            });

            ui.add_space(12.0);
            egui::Frame::NONE
                .fill(well())
                .stroke(Stroke::new(1.0, amber_edge()))
                .corner_radius(CornerRadius::same(12))
                .inner_margin(Margin::same(12))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;
                        ui.vertical(|ui| {
                            ui.add_space(5.0);
                            status_dot(ui, warning(), 3.5);
                        });
                        remaining_column(ui, |ui| {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(caution).size(13.0).color(theme::text()),
                                )
                                .wrap(),
                            );
                        });
                    });
                });

            ui.add_space(12.0);
            let avail = ui.available_width();
            let gap = 10.0;
            let button_w = ((avail - gap) * 0.5).max(110.0);
            let button_size = vec2(button_w, 46.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                if pill_button(ui, "Approve", Tone::Primary, button_size).clicked() {
                    decision = Some(true);
                }
                if pill_button(ui, "Deny", Tone::QuietDanger, button_size).clicked() {
                    decision = Some(false);
                }
            });
            if more_waiting > 0 {
                let label = if more_waiting == 1 {
                    "1 more request is waiting.".to_string()
                } else {
                    format!("{more_waiting} more requests are waiting.")
                };
                ui.add_space(4.0);
                ui.label(RichText::new(label).size(12.5).color(muted()));
            }
        });
    (decision, response.response.rect)
}

fn paint_qr(
    painter: &egui::Painter,
    origin: egui::Pos2,
    matrix: &QrMatrix,
    layout: &crate::qr_plan::QrLayout,
) {
    // Snap the white tile and every module run to whole logical pixels so
    // modules stay crisp; the margin around the code is at least four modules.
    let tile = layout.tile_px as f32;
    painter.rect_filled(
        Rect::from_min_size(origin, vec2(tile, tile)),
        CornerRadius::same(12),
        Color32::WHITE,
    );
    let cell = layout.cell_px as f32;
    let module_origin = origin + vec2(layout.offset_px as f32, layout.offset_px as f32);
    for run in matrix.row_runs() {
        let min = module_origin + vec2(run.col as f32 * cell, run.row as f32 * cell);
        let rect = Rect::from_min_size(min, vec2(run.len as f32 * cell, cell));
        painter.rect_filled(rect, CornerRadius::ZERO, Color32::BLACK);
    }
}
