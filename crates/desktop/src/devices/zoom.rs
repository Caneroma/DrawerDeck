//! The pairing code large over the whole window, for a camera that cannot read
//! the small one. A click anywhere, Esc or Enter closes it. It closes by itself
//! when a device asks to connect, so that Allow is seen, and when another section
//! opens. It always shows the current code.

use eframe::egui::{
    self, Align2, Color32, CornerRadius, CursorIcon, Id, Key, Modal, Modifiers, Rect, Sense,
    WidgetInfo, pos2, vec2,
};

use super::connect;
use crate::helpers::QrMatrix;
use crate::look::colors::TEXT;
use crate::look::fonts;
use crate::qr_plan::QR_QUIET_ZONE;

/// The words under the large code.
pub const CLOSE_WORDS: &str = "Point your phone's camera at the code. Click to close.";
/// The white square is at most 560 wide, and leaves 150 of the window's height.
const LARGEST_SIDE: f32 = 560.0;
const HEIGHT_LEFT: f32 = 150.0;
const CORNER: u8 = 22;
/// The words stand 18px under the square.
const WORDS_GAP: f32 = 18.0;
const WORDS_SIZE: f32 = 17.0;
/// What dims the window behind the code: `rgba(4, 8, 18, 0.86)`.
const DIM: Color32 = Color32::from_rgba_unmultiplied_const(4, 8, 18, 219);

/// The side of the large code's white square in a window `window_height` high.
pub fn large_side(window_height: f32) -> f32 {
    (window_height - HEIGHT_LEFT).clamp(0.0, LARGEST_SIDE)
}

/// Whether the code is shown large, and where the keyboard goes back to after.
#[derive(Debug, Default)]
pub struct Zoom {
    open: bool,
    /// What had the keyboard when it opened: the large code takes it away.
    focus_from: Option<Id>,
    /// Set on closing by hand; given back on the next frame, with the large code gone.
    give_back: Option<Id>,
}

impl Zoom {
    pub fn open(&mut self) {
        self.open = true;
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Closes it when Devices is no longer what is shown, or a device asks to
    /// connect. The keyboard stays where it is then.
    pub fn settle(&mut self, on_devices: bool, request_waiting: bool) {
        if !on_devices || request_waiting {
            *self = Self::default();
        }
    }

    /// Closed by a click, Esc or Enter.
    fn close(&mut self) {
        self.open = false;
        self.give_back = self.focus_from.take();
    }
}

/// Closes the large code on Esc or Enter and takes the key, so that nothing under
/// it acts too; after closing, gives the keyboard back to the code. It runs before
/// the window is drawn.
pub fn take_keys(ctx: &egui::Context, zoom: &mut Zoom) {
    if !zoom.open {
        if let Some(id) = zoom.give_back.take() {
            ctx.memory_mut(|memory| memory.request_focus(id));
        }
        return;
    }
    let closes = ctx.input_mut(|input| {
        let escape = input.consume_key(Modifiers::NONE, Key::Escape);
        let enter = input.consume_key(Modifiers::NONE, Key::Enter);
        escape || enter
    });
    if closes {
        zoom.close();
    }
}

/// Draws the large code while it is open, over the dimmed window. `code` is the
/// one the card shows now; with none yet, the square waits for it.
pub fn show(ctx: &egui::Context, zoom: &mut Zoom, code: Option<(&str, &Result<QrMatrix, String>)>) {
    if !zoom.open {
        return;
    }
    let screen = ctx.content_rect();
    zoom.focus_from = zoom
        .focus_from
        .or_else(|| ctx.memory(|memory| memory.focused()));
    let modal = Modal::new(Id::NULL.with("drawerdeck-large-code"))
        .frame(egui::Frame::NONE)
        .backdrop_color(DIM)
        .show(ctx, |ui| {
            let (area, response) = ui.allocate_exact_size(screen.size(), Sense::click());
            let words =
                ui.painter()
                    .layout_no_wrap(CLOSE_WORDS.to_owned(), fonts::text(WORDS_SIZE), TEXT);
            let side = large_side(screen.height());
            let top = area.center().y - (side + WORDS_GAP + words.size().y) / 2.0;
            let square = on_pixels(
                Rect::from_min_size(pos2(area.center().x - side / 2.0, top), vec2(side, side)),
                ui.ctx().pixels_per_point(),
            );
            ui.painter()
                .rect_filled(square, CornerRadius::same(CORNER), Color32::WHITE);
            match code {
                Some((_, Ok(matrix))) => large_modules(ui, square, matrix),
                _ => connect::no_code(ui, square, code),
            }
            ui.painter().text(
                pos2(area.center().x, square.bottom() + WORDS_GAP),
                Align2::CENTER_TOP,
                CLOSE_WORDS,
                fonts::text(WORDS_SIZE),
                TEXT,
            );
            response.widget_info(|| {
                WidgetInfo::labeled(
                    egui::Role::Button,
                    true,
                    format!("Pairing code, large. {CLOSE_WORDS}"),
                )
            });
            response.on_hover_cursor(CursorIcon::PointingHand)
        });
    if modal.inner.clicked() || modal.backdrop_response.clicked() {
        zoom.close();
    }
}

/// `rect` moved and sized to whole screen pixels.
fn on_pixels(rect: Rect, pixels_per_point: f32) -> Rect {
    let snap = |points: f32| (points * pixels_per_point).round() / pixels_per_point;
    Rect::from_min_size(
        pos2(snap(rect.left()), snap(rect.top())),
        vec2(snap(rect.width()), snap(rect.height())),
    )
}

/// The code centred in `square`, every module the same whole number of screen
/// pixels, as large as leaves the quiet room round it.
fn large_modules(ui: &egui::Ui, square: Rect, matrix: &QrMatrix) {
    let pixels_per_point = ui.ctx().pixels_per_point();
    let side = (square.width() * pixels_per_point).round();
    let modules = matrix.size() as f32;
    let cell = (side / (modules + 2.0 * QR_QUIET_ZONE as f32))
        .floor()
        .max(1.0);
    let offset = ((side - modules * cell) / 2.0).floor();
    let origin = square.min + vec2(offset, offset) / pixels_per_point;
    connect::paint_modules(ui.painter(), origin, cell / pixels_per_point, matrix);
}

#[cfg(test)]
mod tests {
    use eframe::egui::{
        Color32, Event, Key, Modifiers, PointerButton, Pos2, Rect, Shape, pos2, vec2,
    };

    use super::*;
    use crate::devices::connect::{self, PairingAction, PairingView};

    #[test]
    fn the_large_square_is_560_or_the_window_height_less_150() {
        assert_eq!(large_side(760.0), 560.0);
        assert_eq!(large_side(640.0), 490.0);
        assert_eq!(large_side(1080.0), 560.0);
    }

    #[test]
    fn the_large_code_closes_when_a_device_asks_to_connect_and_stays_closed() {
        let mut zoom = Zoom::default();
        zoom.open();
        zoom.settle(true, false);
        assert!(zoom.is_open());
        zoom.settle(true, true);
        assert!(!zoom.is_open(), "Allow has to be seen");
        zoom.settle(true, false);
        assert!(!zoom.is_open(), "it does not come back by itself");
    }

    #[test]
    fn the_large_code_closes_when_another_section_opens() {
        let mut zoom = Zoom::default();
        zoom.open();
        zoom.settle(false, false);
        assert!(!zoom.is_open());
    }

    /// The Add a device card with the large code over it, as the window draws them.
    struct Window {
        ctx: egui::Context,
        time: f64,
        ppp: f32,
        size: egui::Vec2,
        zoom: Zoom,
        link: String,
        matrix: Result<QrMatrix, String>,
        words: Vec<(String, Rect)>,
        boxes: Vec<(Rect, Color32)>,
        /// The mouse shape and what a screen reader was told, of the last frame.
        cursor: egui::CursorIcon,
        told: Vec<String>,
    }

    impl Window {
        fn new() -> Self {
            Self::sized(vec2(1200.0, 760.0), 1.0)
        }

        fn sized(size: egui::Vec2, ppp: f32) -> Self {
            let ctx = egui::Context::default();
            crate::theme::install(&ctx);
            let link = "https://192.0.2.10:47653/#pair=dummy-dummy-dummy-dummy".to_string();
            let matrix = QrMatrix::from_uri(&link);
            let mut window = Self {
                ctx,
                time: 0.0,
                ppp,
                size,
                zoom: Zoom::default(),
                link,
                matrix,
                words: Vec::new(),
                boxes: Vec::new(),
                cursor: egui::CursorIcon::Default,
                told: Vec::new(),
            };
            window.frame(Vec::new());
            window.frame(Vec::new());
            window
        }

        fn frame(&mut self, events: Vec<Event>) {
            self.time += 0.2;
            let mut input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)),
                time: Some(self.time),
                events,
                ..Default::default()
            };
            input
                .viewports
                .entry(input.viewport_id)
                .or_default()
                .native_pixels_per_point = Some(self.ppp);
            let (zoom, link, matrix) = (&mut self.zoom, &self.link, &self.matrix);
            let mut output = self.ctx.run_ui(input, |ui| {
                take_keys(ui.ctx(), zoom);
                let view = PairingView {
                    code: Some((link.as_str(), matrix)),
                    pairing_link: Some(link.as_str()),
                    copied: None,
                };
                if connect::add_card(ui, &view) == Some(PairingAction::Enlarge) {
                    zoom.open();
                }
                show(ui.ctx(), zoom, Some((link.as_str(), matrix)));
            });
            output.textures_delta.clear();
            self.cursor = output.platform_output.cursor_icon;
            self.told = output
                .platform_output
                .events
                .iter()
                .filter_map(|event| event.widget_info().label.clone())
                .collect();
            self.words.clear();
            self.boxes.clear();
            for clipped in output.shapes {
                self.collect(&clipped.shape);
            }
        }

        fn collect(&mut self, shape: &Shape) {
            match shape {
                Shape::Text(text) => self
                    .words
                    .push((text.galley.text().to_owned(), text.visual_bounding_rect())),
                Shape::Rect(rect) => self.boxes.push((rect.rect, rect.fill)),
                Shape::Vec(shapes) => shapes.iter().for_each(|s| self.collect(s)),
                _ => {}
            }
        }

        fn says(&self, words: &str) -> bool {
            self.words.iter().any(|(text, _)| text == words)
        }

        /// The white squares on screen, the small one first.
        fn squares(&self) -> Vec<Rect> {
            self.boxes
                .iter()
                .filter(|(rect, fill)| *fill == Color32::WHITE && rect.width() > 100.0)
                .map(|(rect, _)| *rect)
                .collect()
        }

        fn click(&mut self, at: Pos2) {
            let press = |pressed| Event::PointerButton {
                pos: at,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            self.frame(vec![Event::PointerMoved(at)]);
            self.frame(vec![press(true)]);
            self.frame(vec![press(false)]);
            self.frame(Vec::new());
        }

        fn key(&mut self, key: Key) {
            for pressed in [true, false] {
                self.frame(vec![Event::Key {
                    key,
                    physical_key: None,
                    pressed,
                    repeat: false,
                    modifiers: Modifiers::NONE,
                }]);
            }
            self.frame(Vec::new());
        }
    }

    #[test]
    fn a_click_on_the_small_code_opens_it_and_a_click_anywhere_closes_it() {
        let mut window = Window::new();
        assert!(window.says("Click the code to make it larger."));
        let small = window.squares()[0].center();
        for anywhere in [
            pos2(600.0, 380.0),
            pos2(5.0, 5.0),
            pos2(1190.0, 750.0),
            small,
        ] {
            window.click(small);
            assert!(window.zoom.is_open());
            assert!(window.says(CLOSE_WORDS));
            window.click(anywhere);
            assert!(!window.zoom.is_open(), "click at {anywhere:?}");
            assert!(!window.says(CLOSE_WORDS));
        }
    }

    #[test]
    fn enter_on_the_focused_code_opens_it_and_enter_or_esc_closes_it() {
        let mut window = Window::new();
        // The code is the first thing Tab reaches on the card.
        window.key(Key::Tab);
        window.key(Key::Enter);
        assert!(window.zoom.is_open());
        window.key(Key::Enter);
        assert!(!window.zoom.is_open(), "the release does not open it again");
        window.key(Key::Enter);
        assert!(window.zoom.is_open(), "the code still has the keyboard");
        window.key(Key::A);
        assert!(window.zoom.is_open());
        window.key(Key::Escape);
        assert!(!window.zoom.is_open());
    }

    #[test]
    fn the_mouse_shows_a_hand_over_the_code() {
        let mut window = Window::new();
        let small = window.squares()[0].center();
        window.frame(vec![Event::PointerMoved(small)]);
        window.frame(Vec::new());
        assert_eq!(window.cursor, egui::CursorIcon::PointingHand);
    }

    #[test]
    fn a_screen_reader_hears_what_the_code_is_and_that_it_opens() {
        let mut window = Window::new();
        window.frame(vec![Event::Key {
            key: Key::Tab,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }]);
        assert!(
            window
                .told
                .iter()
                .any(|label| label == "Pairing code. Press to show it larger."),
            "{:?}",
            window.told
        );
    }

    #[test]
    fn a_renewed_code_is_the_one_shown_large() {
        let mut window = Window::new();
        window.zoom.open();
        window.frame(Vec::new());
        window.frame(Vec::new());
        let dark = |window: &Window| -> Vec<Rect> {
            let large = *window.squares().last().expect("a large square");
            window
                .boxes
                .iter()
                .filter(|(rect, fill)| *fill == Color32::BLACK && large.contains_rect(*rect))
                .map(|(rect, _)| *rect)
                .collect()
        };
        let before = dark(&window);
        window.link = "https://192.0.2.10:47653/#pair=other-other-other-other".to_string();
        window.matrix = QrMatrix::from_uri(&window.link);
        window.frame(Vec::new());
        assert!(window.zoom.is_open());
        assert_ne!(dark(&window), before);
    }

    #[test]
    fn the_large_code_has_whole_pixels_per_module_on_every_screen() {
        for (height, ppp) in [(760.0, 1.0), (640.0, 1.0), (640.0, 1.25), (760.0, 2.0)] {
            let mut window = Window::sized(vec2(1200.0, height), ppp);
            window.zoom.open();
            window.frame(Vec::new());
            window.frame(Vec::new());
            let large = *window.squares().last().expect("a large square");
            assert!(
                (large.width() - large_side(height)).abs() <= 1.0,
                "{large:?} at {height}"
            );
            let dark: Vec<Rect> = window
                .boxes
                .iter()
                .filter(|(rect, fill)| *fill == Color32::BLACK && large.contains_rect(*rect))
                .map(|(rect, _)| *rect)
                .collect();
            assert!(dark.len() > 100);
            let pixels = |points: f32| points * ppp;
            let module = pixels(dark.iter().map(|r| r.height()).fold(f32::MAX, f32::min));
            assert!(module >= 4.0, "{module}");
            for run in &dark {
                for edge in [run.left(), run.top(), run.right(), run.bottom()] {
                    let edge = pixels(edge);
                    assert!((edge - edge.round()).abs() < 0.01, "{edge} at {ppp}");
                }
                assert!((pixels(run.height()) - module).abs() < 0.01);
            }
            // The quiet room round the code is at least four modules.
            let left = dark.iter().map(|r| r.left()).fold(f32::MAX, f32::min);
            assert!(pixels(left - large.left()) >= 4.0 * module - 1.0);
        }
    }
}
