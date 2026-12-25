//! Quit. The entry at the bottom of the menu
//! quits at once when no device is connected. With a device connected a small panel
//! grows out of it first and asks: "Your devices disconnect until you open it again."
//! Keep it open closes the panel; Esc and a click beside the panel close it too.

use eframe::egui::{self, Area, Frame, Id, Key, Margin, Order, Rect, RichText, pos2};

use crate::look::colors::{CORAL, PANEL, SLATE, SOFT, TEXT, Tint};
use crate::look::fonts;
use crate::look::key::{self, Button, Width};
use crate::sidebar;

/// The panel is 300px wide, 16px inside, and 8px above the Quit entry.
const PANEL_WIDTH: f32 = 300.0;
const PANEL_PADDING: f32 = 16.0;
const PANEL_GAP: f32 = 8.0;
const PANEL_RADIUS: u8 = 16;
const BUTTON_HEIGHT: f32 = 44.0;
const BUTTON_GAP: f32 = 10.0;

pub const QUIT_TITLE: &str = "Quit DrawerDeck?";
pub const QUIT_LINE: &str = "Your devices disconnect until you open it again.";
pub const KEEP_OPEN: &str = "Keep it open";
pub const QUIT_WORDS: &str = "Quit";

/// What a press on the Quit entry does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// Quit at once: no device is connected.
    Now,
    /// Ask first, with the panel.
    Ask,
}

/// With `connected` devices, quitting asks first.
pub fn step(connected: usize) -> Step {
    if connected == 0 { Step::Now } else { Step::Ask }
}

/// Whether the panel that asks is on screen.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Panel {
    open: bool,
    /// It has just appeared and takes the keyboard.
    fresh: bool,
}

impl Panel {
    pub fn is_open(self) -> bool {
        self.open
    }

    pub fn ask(&mut self) {
        self.open = true;
        self.fresh = true;
    }

    pub fn close(&mut self) {
        self.open = false;
        self.fresh = false;
    }

    /// True once, in the first frame the panel is drawn.
    fn appeared(&mut self) -> bool {
        std::mem::take(&mut self.fresh)
    }
}

/// What the person chose in the panel this frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    KeepOpen,
    Quit,
}

/// Draws the panel above `anchor`, the Quit entry, while it is open. Returns the
/// choice made, if any. Esc and a click outside the panel and the entry keep it open.
pub fn show(ctx: &egui::Context, anchor: Rect, panel: &mut Panel) -> Option<Choice> {
    if !panel.is_open() {
        return None;
    }
    let mut choice = None;
    let origin = pos2(anchor.left(), anchor.top() - PANEL_GAP);
    let response = Area::new(Id::NULL.with("drawerdeck-quit-panel"))
        .order(Order::Foreground)
        .pivot(egui::Align2::LEFT_BOTTOM)
        .fixed_pos(origin)
        .show(ctx, |ui| {
            Frame::NONE
                .fill(PANEL)
                .corner_radius(egui::CornerRadius::same(PANEL_RADIUS))
                .shadow(egui::Shadow {
                    offset: [0, 16],
                    blur: 32,
                    spread: 0,
                    color: egui::Color32::from_black_alpha(115),
                })
                .inner_margin(Margin::same(PANEL_PADDING as i8))
                .show(ui, |ui| {
                    ui.set_width(PANEL_WIDTH - 2.0 * PANEL_PADDING);
                    ui.label(
                        RichText::new(QUIT_TITLE)
                            .font(fonts::medium(15.0))
                            .color(TEXT),
                    );
                    ui.add_space(6.0);
                    ui.add(
                        egui::Label::new(
                            RichText::new(QUIT_LINE).font(fonts::text(15.0)).color(SOFT),
                        )
                        .wrap(),
                    );
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = BUTTON_GAP;
                        let width = (PANEL_WIDTH - 2.0 * PANEL_PADDING - BUTTON_GAP) / 2.0;
                        if face(ui, KEEP_OPEN, SLATE, false, width) {
                            choice = Some(Choice::KeepOpen);
                        }
                        if face(ui, QUIT_WORDS, CORAL, true, width) {
                            choice = Some(Choice::Quit);
                        }
                    });
                    // The keyboard starts on the answer that changes nothing.
                    let answers = [face_id(KEEP_OPEN), face_id(QUIT_WORDS)];
                    key::answers(ui, &answers, panel.appeared().then_some(0));
                });
        })
        .response;
    let panel_rect = response.rect;
    let (escape, clicked, at) = ctx.input(|input| {
        (
            input.key_pressed(Key::Escape),
            input.pointer.primary_clicked(),
            input.pointer.interact_pos(),
        )
    });
    let beside = at.is_some_and(|at| !panel_rect.contains(at) && !anchor.contains(at));
    if choice.is_none() && (escape || (clicked && beside)) {
        choice = Some(Choice::KeepOpen);
    }
    if choice == Some(Choice::KeepOpen) {
        panel.close();
        if !clicked {
            // Answered with the keys: they go on from where the question came.
            ctx.memory_mut(|m| m.request_focus(sidebar::quit_id()));
        }
    }
    choice
}

/// One button of the panel, `width` wide.
fn face(ui: &mut egui::Ui, words: &'static str, tint: Tint, lit: bool, width: f32) -> bool {
    let button = Button {
        words: Some(words),
        tint,
        lit,
        width: Width::Exact(width, BUTTON_HEIGHT),
        ..Button::new(face_id(words), words)
    };
    key::button(ui, &button).acted
}

fn face_id(words: &str) -> Id {
    Id::NULL.with(("quit-panel", words))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quitting_is_at_once_without_a_device_and_asks_with_one_or_more() {
        assert_eq!(step(0), Step::Now);
        assert_eq!(step(1), Step::Ask);
        assert_eq!(step(4), Step::Ask);
    }

    #[test]
    fn the_panel_opens_when_asked_and_keep_it_open_closes_it() {
        let mut panel = Panel::default();
        assert!(!panel.is_open());
        panel.ask();
        assert!(panel.is_open());
        panel.close();
        assert!(!panel.is_open());
    }

    #[test]
    fn the_panel_says_what_the_mock_up_says() {
        assert_eq!(QUIT_TITLE, "Quit DrawerDeck?");
        assert_eq!(
            QUIT_LINE,
            "Your devices disconnect until you open it again."
        );
        assert_eq!(KEEP_OPEN, "Keep it open");
        assert_eq!(QUIT_WORDS, "Quit");
    }
}
