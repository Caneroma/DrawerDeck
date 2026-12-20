//! Pairing column: the pairing request card (when one is waiting) and the
//! Pair a phone card with the QR code. Narrow mode draws the same two cards in
//! the same order inside its single column.

use deck_protocol::Scope;
use eframe::egui::{
    self, Align, Color32, CornerRadius, Layout, Margin, Rect, RichText, Sense, Stroke, pos2, vec2,
};

use crate::helpers::{
    QrLayout, QrMatrix, access_labels, approval_wording, plan_qr_layout, plan_qr_within,
};
use crate::host::HostInfo;
use crate::layout::{qr_beside_steps, qr_side_for};
use crate::theme::{
    self, amber_edge, amber_wash, body, danger, display, muted, sans_medium, warning, well,
};
use crate::widgets::{
    Tone, card, detail_row, loopback_banner, micro_label, muted_wrapped, pill_button,
    remaining_column, section_title, status_dot, step_row, well_text, well_text_selectable,
};

/// Pairing card height that is not the QR: card padding, heading and the
/// banner or note line.
const PAIRING_CHROME_HEIGHT: f32 = 100.0;
/// Room for the three steps, the link well, Copy link and the note when they
/// sit under the QR.
const STEPS_AREA_HEIGHT: f32 = 330.0;
/// The QR never shrinks below this side in the wide window; the column scrolls instead.
const MIN_WIDE_QR_SIDE: f32 = 240.0;
/// Share of the card width given to the QR when the steps sit beside it.
const SIDE_BY_SIDE_QR_SHARE: f32 = 0.55;
const SIDE_BY_SIDE_GAP: f32 = 20.0;

/// Where the pairing card is drawn. `Wide` carries the visible height of the
/// right column so the QR can be sized to it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PairingLayout {
    Stacked,
    Wide { viewport_height: f32 },
}

/// Copy of the request shown on the pairing request card.
pub struct ApprovalDisplay {
    pub device_name: String,
    pub address: String,
    pub scopes: Vec<Scope>,
    /// True when a browser asks, not a phone app.
    pub browser: bool,
}

/// What the pairing card shows. `code` is `None` until the first pairing code exists.
pub struct PairingView<'a> {
    pub info: &'a HostInfo,
    pub code: Option<(&'a str, &'a Result<QrMatrix, String>)>,
    /// The browser link for the current code, when one exists.
    pub browser_url: Option<&'a str>,
    pub copied: bool,
}

/// Which link a Copy button asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkCopy {
    Phone,
    Browser,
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

/// Draws the Pair a phone card. Returns the link whose Copy button was clicked.
pub fn pairing_card(
    ui: &mut egui::Ui,
    view: PairingView<'_>,
    layout: PairingLayout,
) -> Option<LinkCopy> {
    let Some((uri, matrix)) = view.code else {
        card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            section_title(ui, "Pair a phone");
            muted_wrapped(ui, "Generating a fresh pairing code…");
        });
        return None;
    };
    let info = view.info;
    let copied = view.copied;
    let browser_url = view.browser_url;
    let mut copy_clicked = None;

    card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            section_title(ui, "Pair a phone");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    RichText::new(format!("Code refreshes every {}s", info.refresh_secs))
                        .size(12.0)
                        .color(muted()),
                );
            });
        });

        if info.bind_is_loopback {
            loopback_banner(ui);
        } else if !info.dev {
            muted_wrapped(
                ui,
                &format!(
                    "Use the same Wi-Fi/LAN as your phone. Allow TCP {} on private networks if your firewall asks.",
                    info.port
                ),
            );
        }

        ui.add_space(6.0);
        match (layout, matrix) {
            (PairingLayout::Wide { viewport_height }, Ok(matrix))
                if qr_beside_steps(ui.available_width()) =>
            {
                copy_clicked = qr_beside_steps_row(
                    ui,
                    matrix,
                    (uri, browser_url),
                    info,
                    copied,
                    viewport_height,
                );
            }
            _ => {
                match matrix {
                    Ok(matrix) => qr_stacked(ui, matrix, layout),
                    Err(error) => {
                        well_text(
                            ui,
                            &format!("Couldn't render the pairing QR code: {error}"),
                            danger(),
                        );
                    }
                }
                ui.add_space(10.0);
                copy_clicked = steps_and_link(ui, (uri, browser_url), info, copied);
            }
        }
    });

    copy_clicked
}

/// The QR on the left and the steps, link well and Copy link on the right.
fn qr_beside_steps_row(
    ui: &mut egui::Ui,
    matrix: &QrMatrix,
    links: (&str, Option<&str>),
    info: &HostInfo,
    copied: bool,
    viewport_height: f32,
) -> Option<LinkCopy> {
    let qr_width = (ui.available_width() * SIDE_BY_SIDE_QR_SHARE).floor();
    let budget = (viewport_height - PAIRING_CHROME_HEIGHT).max(MIN_WIDE_QR_SIDE);
    let side = qr_side_for(qr_width, budget, matrix.size());
    let layout = plan_qr_within(matrix.size(), side);
    let mut copy_clicked = None;
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = SIDE_BY_SIDE_GAP;
        draw_qr(ui, matrix, &layout, qr_width);
        remaining_column(ui, |ui| {
            copy_clicked = steps_and_link(ui, links, info, copied);
        });
    });
    copy_clicked
}

/// The QR above the steps. In the wide window its side is the smaller of the
/// column width and the height left after the steps area.
fn qr_stacked(ui: &mut egui::Ui, matrix: &QrMatrix, layout: PairingLayout) {
    let width = ui.available_width();
    match layout {
        PairingLayout::Stacked => {
            let qr = plan_qr_layout(matrix.size(), width);
            draw_qr(ui, matrix, &qr, width);
        }
        PairingLayout::Wide { viewport_height } => {
            let budget =
                (viewport_height - PAIRING_CHROME_HEIGHT - STEPS_AREA_HEIGHT).max(MIN_WIDE_QR_SIDE);
            let side = qr_side_for(width, budget, matrix.size());
            let qr = plan_qr_within(matrix.size(), side);
            draw_qr(ui, matrix, &qr, width);
        }
    }
}

/// Three numbered steps, the pairing link well, the Copy buttons and the refresh
/// note. Returns the link whose Copy button was clicked.
fn steps_and_link(
    ui: &mut egui::Ui,
    links: (&str, Option<&str>),
    info: &HostInfo,
    copied: bool,
) -> Option<LinkCopy> {
    let (uri, browser_url) = links;
    let mut copy_clicked = None;
    step_row(ui, 1, "Open Deck on your phone and tap Scan QR on PC.");
    step_row(
        ui,
        2,
        "Scan this code, or copy and paste the pairing link below.",
    );
    step_row(
        ui,
        3,
        "Approve the pairing request that appears in this window.",
    );

    ui.add_space(10.0);
    well_text_selectable(ui, uri, body());
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        let label = if copied { "Copied" } else { "Copy link" };
        if pill_button(ui, label, Tone::Primary, vec2(136.0, 40.0)).clicked() {
            copy_clicked = Some(LinkCopy::Phone);
        }
        if browser_url.is_some()
            && pill_button(ui, "Copy browser link", Tone::Quiet, vec2(180.0, 40.0)).clicked()
        {
            copy_clicked = Some(LinkCopy::Browser);
        }
        if copied {
            ui.label(
                RichText::new("Pairing link copied to clipboard")
                    .size(12.5)
                    .color(muted()),
            );
        }
    });
    ui.add_space(4.0);
    muted_wrapped(
        ui,
        &format!(
            "A fresh code appears automatically every {} seconds (each code is valid for {} seconds). Each code is single-use.",
            info.refresh_secs, info.ttl_secs
        ),
    );
    copy_clicked
}

/// Allocates `width` by the QR height and paints the code centred in it.
fn draw_qr(ui: &mut egui::Ui, matrix: &QrMatrix, layout: &QrLayout, width: f32) {
    let side = layout.outer_px as f32;
    let (row_rect, _) = ui.allocate_exact_size(vec2(width, side), Sense::hover());
    let qr_rect = Rect::from_center_size(row_rect.center(), vec2(side, side));
    paint_qr(ui.painter(), qr_rect, matrix, layout);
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
        .corner_radius(CornerRadius::same(18))
        .inner_margin(Margin::same(20))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                status_dot(ui, warning(), 4.0);
                micro_label(ui, "PAIRING REQUEST", warning());
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new("Waiting for your decision")
                            .size(12.5)
                            .color(warning()),
                    );
                });
            });
            ui.add_space(4.0);
            let (title, caution) = approval_wording(approval.browser);
            ui.add(
                egui::Label::new(
                    RichText::new(title)
                        .font(display(22.0))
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

fn paint_qr(painter: &egui::Painter, rect: Rect, matrix: &QrMatrix, layout: &QrLayout) {
    // Snap the white tile and every module run to whole logical pixels so
    // modules stay crisp; the quiet zone is at least QR_QUIET_ZONE modules.
    let origin = pos2(rect.min.x.round(), rect.min.y.round());
    let outer = layout.outer_px as f32;
    painter.rect_filled(
        Rect::from_min_size(origin, vec2(outer, outer)),
        CornerRadius::same(12),
        Color32::WHITE,
    );
    let cell = layout.cell_px as f32;
    let inset = (layout.pad_px + layout.quiet_px) as f32;
    let module_origin = origin + vec2(inset, inset);
    for run in matrix.row_runs() {
        let min = module_origin + vec2(run.col as f32 * cell, run.row as f32 * cell);
        let rect = Rect::from_min_size(min, vec2(run.len as f32 * cell, cell));
        painter.rect_filled(rect, CornerRadius::ZERO, Color32::BLACK);
    }
}
