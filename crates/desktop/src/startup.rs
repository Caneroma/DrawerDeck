//! The page while the host starts and when it could not. For half a second nothing shows, so that a quick start is not a flicker.
//! Then "Starting DrawerDeck" with a running bar. When the host could not start: a
//! warning, the reason in plain words and what to do, with Quit and Try again. Any
//! other reason than a taken place on the network adds the system's own words, small,
//! below the plain line.

use std::time::{Duration, Instant};

use eframe::egui::{self, Align, Layout, Rect, RichText, Sense, pos2, vec2};

use crate::look::colors::{BLUE, RUNNING, SLATE, SOFT, TEXT, TRAY, Tint};
use crate::look::fonts;
use crate::look::key::{self, Button, Width, picture};

/// The starting words wait this long before they show.
pub const START_DELAY: Duration = Duration::from_millis(500);

const TITLE: &str = "DrawerDeck could not start";
const TAKEN_LINE: &str = "Another program uses its place on the network. Often it is DrawerDeck itself, still open in another window.";
const OTHER_LINE: &str =
    "Something stopped DrawerDeck from starting. Try again, or restart this PC.";
/// The plate behind the warning picture.
const PLATE: egui::Color32 = egui::Color32::from_rgb(0xF6, 0xF8, 0xFC);
const PLATE_SIZE: f32 = 72.0;
const PLATE_RADIUS: u8 = 20;
const WARNING_SIZE: f32 = 36.0;
const BUTTON_HEIGHT: f32 = 44.0;
const BUTTON_GAP: f32 = 10.0;
/// The running bar: 220px long, 10px high, a 34% segment that runs to and fro.
const BAR_WIDTH: f32 = 220.0;
const BAR_HEIGHT: f32 = 10.0;
const SEGMENT: f32 = 0.34;
const SWEEP: f64 = 1.1;

/// Whether the starting words are due: `since` is when the host was asked to start.
pub fn starting_due(since: Instant, now: Instant) -> bool {
    now.duration_since(since) >= START_DELAY
}

/// Why the host could not start.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    /// Another program has the place on the network that DrawerDeck needs.
    Taken,
    Other,
}

/// The reason in the host's start-up message. The place is taken when the listener
/// could not bind because the port is in use; Windows words that error too.
pub fn reason(message: &str) -> Reason {
    let in_use = message.contains("Address already in use")
        || message.contains("os error 10048")
        || message.contains("Only one usage of each socket address");
    if message.starts_with("Couldn't listen on") && in_use {
        Reason::Taken
    } else {
        Reason::Other
    }
}

/// The plain words under the title for a reason.
pub fn plain_line(reason: Reason) -> &'static str {
    match reason {
        Reason::Taken => TAKEN_LINE,
        Reason::Other => OTHER_LINE,
    }
}

/// The title of the not-running page.
pub fn title() -> &'static str {
    TITLE
}

/// What the not-running page's buttons ask for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartAction {
    Quit,
    TryAgain,
}

/// The starting page: its words and the running bar.
pub fn starting(ui: &mut egui::Ui) {
    centred(ui, 96.0, |ui| {
        ui.label(
            RichText::new("Starting DrawerDeck")
                .font(fonts::medium(22.0))
                .color(TEXT),
        );
        ui.add_space(12.0);
        running_bar(ui);
    });
}

/// The not-running page for `message`, the host's start-up error. Returns the button pressed.
pub fn not_running(ui: &mut egui::Ui, message: &str) -> Option<StartAction> {
    let why = reason(message);
    let mut pressed = None;
    centred(ui, 300.0, |ui| {
        let (plate, _) = ui.allocate_exact_size(vec2(PLATE_SIZE, PLATE_SIZE), Sense::hover());
        ui.painter()
            .rect_filled(plate, egui::CornerRadius::same(PLATE_RADIUS), PLATE);
        picture(
            ui.painter(),
            plate.center(),
            "warning",
            WARNING_SIZE,
            FAILED_INK,
        );
        ui.add_space(16.0);
        ui.label(RichText::new(title()).font(fonts::medium(22.0)).color(TEXT));
        ui.add_space(6.0);
        ui.allocate_ui_with_layout(vec2(340.0, 0.0), Layout::top_down(Align::Center), |ui| {
            ui.add(
                egui::Label::new(
                    RichText::new(plain_line(why))
                        .font(fonts::text(16.0))
                        .color(SOFT),
                )
                .wrap(),
            );
        });
        if why == Reason::Other {
            ui.add_space(6.0);
            ui.add(
                egui::Label::new(RichText::new(message).font(fonts::text(13.0)).color(SOFT)).wrap(),
            );
        }
        ui.add_space(16.0);
        // Quit and Try again side by side, centred under the words.
        let quit = button_width(ui, "Quit");
        let again = button_width(ui, "Try again");
        let (row, _) = ui.allocate_exact_size(
            vec2(quit + BUTTON_GAP + again, BUTTON_HEIGHT),
            Sense::hover(),
        );
        let quit_spot = Rect::from_min_size(row.left_top(), vec2(quit, BUTTON_HEIGHT));
        let again_spot = Rect::from_min_size(
            pos2(row.left() + quit + BUTTON_GAP, row.top()),
            vec2(again, BUTTON_HEIGHT),
        );
        if button(ui, quit_spot, "Quit", SLATE, false) {
            pressed = Some(StartAction::Quit);
        }
        if button(ui, again_spot, "Try again", BLUE, true) {
            pressed = Some(StartAction::TryAgain);
        }
    });
    pressed
}

/// The warning's ink.
const FAILED_INK: egui::Color32 = egui::Color32::from_rgb(0xB3, 0x19, 0x0F);

/// Puts `add` in a column at the middle of the page, `top` pixels above its middle.
fn centred(ui: &mut egui::Ui, height: f32, add: impl FnOnce(&mut egui::Ui)) {
    let space = ((ui.available_height() - height) / 2.0).max(0.0);
    ui.vertical_centered(|ui| {
        ui.add_space(space);
        add(ui);
    });
}

/// The running bar: a track with a segment that sweeps to and fro until the start ends.
fn running_bar(ui: &mut egui::Ui) {
    let (track, _) = ui.allocate_exact_size(vec2(BAR_WIDTH, BAR_HEIGHT), Sense::hover());
    ui.painter()
        .rect_filled(track, egui::CornerRadius::same(9), TRAY);
    let time = ui.input(|input| input.time);
    let phase = (time % (2.0 * SWEEP)) / SWEEP;
    // A triangle wave from 0 to 1 and back, eased a little at the ends.
    let wave = if phase <= 1.0 { phase } else { 2.0 - phase };
    let eased = (wave * wave * (3.0 - 2.0 * wave)) as f32;
    let segment = BAR_WIDTH * SEGMENT;
    let left = track.left() + eased * (BAR_WIDTH - segment);
    let spot = Rect::from_min_size(pos2(left, track.top()), vec2(segment, BAR_HEIGHT));
    ui.painter()
        .rect_filled(spot, egui::CornerRadius::same(9), RUNNING);
    ui.ctx().request_repaint();
}

/// A button of the not-running page on `spot`: its words, its colour, and whether it was pressed.
fn button(ui: &mut egui::Ui, spot: Rect, words: &'static str, tint: Tint, lit: bool) -> bool {
    let button = Button {
        words: Some(words),
        tint,
        lit,
        width: Width::Exact(spot.width(), BUTTON_HEIGHT),
        ..Button::new(egui::Id::NULL.with(("startup-button", words)), words)
    };
    key::button(
        &mut ui.new_child(egui::UiBuilder::new().max_rect(spot)),
        &button,
    )
    .acted
}

/// A button's width: its words with 16px on each side.
fn button_width(ui: &egui::Ui, words: &str) -> f32 {
    ui.painter()
        .layout_no_wrap(words.to_owned(), fonts::medium(15.0), TEXT)
        .size()
        .x
        + 2.0 * 16.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_shows_for_half_a_second_then_the_starting_words_do() {
        let since = Instant::now();
        assert!(!starting_due(since, since));
        assert!(!starting_due(since, since + Duration::from_millis(499)));
        assert!(starting_due(since, since + Duration::from_millis(500)));
        assert_eq!(START_DELAY, Duration::from_millis(500));
    }

    #[test]
    fn a_taken_place_on_the_network_is_named_in_the_words_of_the_picture() {
        let message = "Couldn't listen on 0.0.0.0:47653: Address already in use (os error 98)";
        assert_eq!(reason(message), Reason::Taken);
        assert_eq!(
            plain_line(reason(message)),
            "Another program uses its place on the network. Often it is DrawerDeck itself, still open in another window."
        );
    }

    #[test]
    fn windows_says_the_same_in_its_own_words() {
        let message = "Couldn't listen on 0.0.0.0:47653: Only one usage of each socket address (protocol/network address/port) is normally permitted. (os error 10048)";
        assert_eq!(reason(message), Reason::Taken);
    }

    #[test]
    fn any_other_reason_gets_the_plain_line_and_the_system_words_below() {
        let denied = "Couldn't listen on 0.0.0.0:80: Permission denied (os error 13)";
        assert_eq!(reason(denied), Reason::Other);
        assert_eq!(
            plain_line(Reason::Other),
            "Something stopped DrawerDeck from starting. Try again, or restart this PC."
        );
        assert_eq!(reason("Couldn't load config.toml: bad line"), Reason::Other);
        assert_eq!(
            reason("Address already in use"),
            Reason::Other,
            "only a listener's own failure counts as the place being taken"
        );
    }

    #[test]
    fn the_title_says_drawerdeck_not_open_deck() {
        assert_eq!(title(), "DrawerDeck could not start");
    }
}
