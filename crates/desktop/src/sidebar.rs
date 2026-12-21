//! The fixed left sidebar: the mark at the top, the four sections in the
//! middle, and the status word with Quit at the bottom. It is in the same
//! place in every section and at every window width. Below 860 logical pixels
//! it shows icons only, with tooltips, and its width eases between the two.

use eframe::egui::{
    self, Align, Color32, CornerRadius, Layout, Margin, Rect, Response, Sense, Stroke, StrokeKind,
    TextureHandle, pos2, vec2,
};

use crate::nav_icons;
use crate::sections::{SECTIONS, Section};
use crate::theme::{self, accent, highest, muted, raised, sans_medium};
use crate::widgets::{brand_mark, keycap, status_dot};

/// Sidebar width with icons and labels.
pub const FULL_WIDTH: f32 = 208.0;
/// Sidebar width with icons only.
pub const ICON_WIDTH: f32 = 72.0;
/// Window width below which the sidebar shows icons only.
pub const ICON_ONLY_BELOW: f32 = 860.0;
const ITEM_HEIGHT: f32 = 44.0;
const ITEM_RADIUS: u8 = 12;
const BADGE_RADIUS: f32 = 3.5;
const FOOTER_HEIGHT: f32 = 40.0;
const WIDTH_ANIMATION_SECS: f32 = 0.18;
const WORD_STATUS_READY: &str = "Ready";
const WORD_STATUS_STARTING: &str = "Starting";
const WORD_STATUS_ATTENTION: &str = "Needs attention";

/// The word and dot colour at the bottom of the sidebar.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SidebarStatus {
    pub word: &'static str,
    pub color: Color32,
}

/// Everything the sidebar draws for one frame.
pub struct SidebarView<'a> {
    pub section: Section,
    pub brand: &'a TextureHandle,
    pub status: SidebarStatus,
    /// The window width, which picks icons only or icons and labels.
    pub window_width: f32,
    /// A newer release is known; the Updates button shows a dot.
    pub update_available: bool,
}

/// What the person asked for in the sidebar this frame.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct SidebarOutcome {
    pub picked: Option<Section>,
    pub quit: bool,
}

/// Whether the sidebar shows icons only at this window width.
pub fn icon_only(window_width: f32) -> bool {
    window_width < ICON_ONLY_BELOW
}

/// The status word. Starting wins; a running host with no problem found is
/// Ready; anything else (a problem with a check, or a host that did not start)
/// needs attention.
pub fn status_word(starting: bool, running: bool, needs_attention: bool) -> &'static str {
    if starting {
        WORD_STATUS_STARTING
    } else if running && !needs_attention {
        WORD_STATUS_READY
    } else {
        WORD_STATUS_ATTENTION
    }
}

/// Draws the sidebar as a left panel. Must be called before the central panel.
pub fn show(ui: &mut egui::Ui, view: &SidebarView<'_>) -> SidebarOutcome {
    let icon_only = icon_only(view.window_width);
    let target = if icon_only { ICON_WIDTH } else { FULL_WIDTH };
    let width = ui.ctx().animate_value_with_time(
        ui.scope_id().with("deck_sidebar_width"),
        target,
        WIDTH_ANIMATION_SECS,
    );
    let frame = egui::Frame::NONE
        .fill(theme::surface())
        .inner_margin(Margin::symmetric(12, 16));
    egui::Panel::left("deck_sidebar")
        .exact_size(width)
        .frame(frame)
        .show_separator_line(true)
        .show(ui, |ui| {
            let mut outcome = SidebarOutcome::default();
            ui.spacing_mut().item_spacing = vec2(0.0, 4.0);
            brand_row(ui, view.brand, icon_only);
            ui.add_space(24.0);
            for section in SECTIONS {
                let selected = section == view.section;
                let badge = view.update_available && section == Section::Updates;
                let response = nav_item(ui, section, selected, icon_only, badge);
                if response.clicked() {
                    outcome.picked = Some(section);
                }
            }
            let remaining = ui.available_height() - FOOTER_HEIGHT;
            ui.add_space(remaining.max(0.0));
            outcome.quit = footer(ui, view.status, icon_only);
            outcome
        })
        .inner
}

/// The mark, and the name beside it when there is room.
fn brand_row(ui: &mut egui::Ui, brand: &TextureHandle, icon_only: bool) {
    if icon_only {
        ui.vertical_centered(|ui| brand_mark(ui, brand));
        return;
    }
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        brand_mark(ui, brand);
        ui.label(
            egui::RichText::new("Open Deck")
                .font(theme::display(18.0))
                .color(theme::text()),
        );
    });
}

/// One section button. The selected one is a raised keycap with a lime bar on
/// its left edge; hovered ones get the raised keycap; the rest are flat. A
/// `badge` adds a small dot after the label (or on the icon when icons only).
fn nav_item(
    ui: &mut egui::Ui,
    section: Section,
    selected: bool,
    icon_only: bool,
    badge: bool,
) -> Response {
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(vec2(width, ITEM_HEIGHT), Sense::click());
    let hovered = response.hovered();
    let pressed = response.is_pointer_button_down_on();
    let drawn = Rect::from_center_size(
        rect.center(),
        rect.size() * if pressed { 0.97 } else { 1.0 },
    );
    let painter = ui.painter();
    if selected {
        keycap(painter, drawn, ITEM_RADIUS, raised(), pressed);
    } else if hovered {
        keycap(painter, drawn, ITEM_RADIUS, highest(), pressed);
    }
    if selected {
        let bar = Rect::from_min_size(
            pos2(drawn.left() - 6.0, drawn.center().y - 10.0),
            vec2(3.0, 20.0),
        );
        painter.rect_filled(bar, CornerRadius::same(2), accent());
    }
    let colour = if selected || hovered {
        theme::text()
    } else {
        muted()
    };
    let icon_left = if icon_only {
        rect.center().x - nav_icons::ICON_SIZE * 0.5
    } else {
        drawn.left() + 14.0
    };
    let icon_rect = Rect::from_min_size(
        pos2(icon_left, rect.center().y - nav_icons::ICON_SIZE * 0.5),
        vec2(nav_icons::ICON_SIZE, nav_icons::ICON_SIZE),
    );
    nav_icons::section_icon(painter, icon_rect, section, colour);
    if icon_only {
        if badge {
            painter.circle_filled(
                pos2(icon_rect.right() + 1.0, icon_rect.top() - 1.0),
                BADGE_RADIUS,
                accent(),
            );
        }
    } else {
        let label = painter.text(
            pos2(icon_rect.right() + 12.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            section.label(),
            sans_medium(15.0),
            colour,
        );
        if badge {
            painter.circle_filled(
                pos2(label.right() + 8.0, rect.center().y),
                BADGE_RADIUS,
                accent(),
            );
        }
    }
    if response.has_focus() {
        painter.rect_stroke(
            rect.expand(2.0),
            CornerRadius::same(ITEM_RADIUS + 2),
            Stroke::new(1.5, theme::text()),
            StrokeKind::Outside,
        );
    }
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    if icon_only {
        let hint = if badge {
            format!("{} (update available)", section.tooltip())
        } else {
            section.tooltip()
        };
        response.on_hover_text(hint)
    } else {
        response
    }
}

/// The status dot and word, and the Quit icon. Returns true when Quit was pressed.
fn footer(ui: &mut egui::Ui, status: SidebarStatus, icon_only: bool) -> bool {
    if icon_only {
        let mut quit = false;
        ui.vertical_centered(|ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            status_dot(ui, status.color, 4.5).on_hover_text(status.word);
            quit = quit_button(ui);
        });
        return quit;
    }
    let mut quit = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        ui.add_space(4.0);
        status_dot(ui, status.color, 4.5);
        ui.label(
            egui::RichText::new(status.word)
                .size(13.5)
                .color(theme::text()),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            quit = quit_button(ui);
        });
    });
    quit
}

/// A quiet 36 px icon button with the power symbol and a tooltip.
fn quit_button(ui: &mut egui::Ui) -> bool {
    let (rect, response) = ui.allocate_exact_size(vec2(36.0, 36.0), Sense::click());
    let hovered = response.hovered();
    let pressed = response.is_pointer_button_down_on();
    let drawn = Rect::from_center_size(
        rect.center(),
        rect.size() * if pressed { 0.97 } else { 1.0 },
    );
    if hovered {
        ui.painter()
            .rect_filled(drawn, CornerRadius::same(ITEM_RADIUS), highest());
    }
    let colour = if hovered { theme::text() } else { muted() };
    nav_icons::power(ui.painter(), drawn.shrink(8.0), colour);
    if response.has_focus() {
        ui.painter().rect_stroke(
            rect.expand(2.0),
            CornerRadius::same(ITEM_RADIUS + 2),
            Stroke::new(1.5, theme::text()),
            StrokeKind::Outside,
        );
    }
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text("Quit Open Deck")
        .clicked()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icon_only_below_860_and_full_from_860() {
        assert!(icon_only(859.0));
        assert!(!icon_only(860.0));
        assert!(!icon_only(1280.0));
    }

    #[test]
    fn status_word_is_one_of_three_plain_words() {
        assert_eq!(status_word(true, false, false), "Starting");
        assert_eq!(status_word(false, true, false), "Ready");
        assert_eq!(status_word(false, true, true), "Needs attention");
        assert_eq!(status_word(false, false, false), "Needs attention");
        assert_eq!(status_word(true, true, true), "Starting");
    }
}
