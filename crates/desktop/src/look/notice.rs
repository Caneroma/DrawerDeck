//! The notice: a bar on top of the open section that says one thing, with a
//! picture, a title, a soft line, at need a command to copy or a meter, and its
//! buttons at the right. It is as high as what it holds, stands 12px above the
//! section, and opens and closes with a spring, taking its room from the section.

use eframe::egui::{
    self, Align, Color32, CornerRadius, Id, Layout, Rect, Sense, Ui, UiBuilder, pos2, vec2,
};

use super::colors::{METER_FILL, PANEL, SOFT, TEXT, TRAY, Tint};
use super::fonts;
use super::key::{self, Button, Width};
use super::lines::{Line, Lines};
use super::logos;
use super::motion::Spring;

/// The room between the bar and the section under it.
pub const BELOW: f32 = 12.0;
const DAMPING: f32 = 1.0;
const RESPONSE: f32 = 0.34;
const CORNER: u8 = 14;
const PAD_LEFT: f32 = 16.0;
const PAD: f32 = 12.0;
const GAP: f32 = 14.0;
const PICTURE_SIZE: f32 = 26.0;
/// A button's face; its side makes it 48 high.
const BUTTON_FACE: f32 = 44.0;
const BUTTON_HEIGHT: f32 = 48.0;
/// Above a command box or a meter.
const EXTRA_TOP: f32 = 8.0;
const METER_HEIGHT: f32 = 8.0;
const COMMAND_PADDING: egui::Vec2 = egui::Vec2::new(14.0, 10.0);
const COMMAND_GAP: f32 = 10.0;

/// What a notice says and offers.
#[derive(Clone, Debug)]
pub struct Notice {
    pub picture: &'static str,
    /// The program the notice is about: its logo is drawn in the picture's place when it has one.
    pub logo: Option<&'static str>,
    /// The picture's colour.
    pub colour: Color32,
    pub title: String,
    pub line: String,
    /// A line to paste into a terminal, shown in a box with Copy.
    pub command: Option<String>,
    /// How far something has come, from 0 to 1.
    pub meter: Option<f32>,
    /// True for a moment after the command was copied: its Copy button reads "Copied".
    pub copied: bool,
    pub buttons: Vec<Action>,
}

/// One button at the right of the bar.
#[derive(Clone, Copy, Debug)]
pub struct Action {
    pub words: &'static str,
    pub tint: Tint,
    pub lit: bool,
}

/// The button pressed: one of `Notice::buttons`, or Copy beside the command.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pressed {
    Button(usize),
    Copy,
}

#[derive(Clone)]
struct State {
    open: Spring,
    /// What the bar said last, drawn while it closes.
    last: Option<Notice>,
    pass: u64,
}

/// Draws the bar for `notice` on top of what follows, or closes it when there is
/// none. Returns the button pressed; a bar that is closing reports nothing.
pub fn bar(ui: &mut Ui, id: Id, notice: Option<&Notice>) -> Option<Pressed> {
    let now = ui.input(|input| input.time);
    let pass = ui.ctx().cumulative_pass_nr();
    let target = if notice.is_some() { 1.0 } else { 0.0 };
    let mut state = ui
        .ctx()
        .data(|data| data.get_temp::<State>(id))
        // A bar that was not on the screen just now is shown as it is, without moving.
        .filter(|state| state.pass + 1 >= pass)
        .unwrap_or_else(|| State {
            open: Spring::resting(target, now),
            last: None,
            pass,
        });
    state.open.advance(target, DAMPING, RESPONSE, now);
    state.pass = pass;
    if let Some(notice) = notice {
        state.last = Some(notice.clone());
    }
    if !state.open.at_rest(target) {
        ui.ctx().request_repaint();
    }
    let progress = state.open.x.clamp(0.0, 1.0);
    let shown = state.last.clone();
    ui.data_mut(|data| data.insert_temp(id, state));
    let shown = shown.filter(|_| notice.is_some() || progress > 0.0)?;
    let pressed = draw(ui, id, &shown, progress);
    pressed.filter(|_| notice.is_some())
}

/// The bar at `progress` of the way open: it comes down out of the top of its room.
fn draw(ui: &mut Ui, id: Id, notice: &Notice, progress: f32) -> Option<Pressed> {
    let width = ui.available_width();
    let fit = |words: &str, picture: f32| {
        let font = fonts::medium(15.0);
        let galley = ui.painter().layout_no_wrap(words.to_owned(), font, TEXT);
        galley.size().x + picture + 32.0
    };
    let widths: Vec<f32> = notice.buttons.iter().map(|b| fit(b.words, 0.0)).collect();
    let copy_width = fit("Copy", 28.0);
    let buttons_width: f32 = widths.iter().map(|w| w + GAP).sum();
    let text_left = PAD_LEFT + PICTURE_SIZE + GAP;
    let text_width = width - text_left - buttons_width - PAD;
    let words = Lines::lay(
        ui,
        text_width,
        &[
            Line::new(&notice.title, fonts::medium(16.0), TEXT, 21.6),
            Line::new(&notice.line, fonts::text(14.0), SOFT, 18.9),
        ],
    );
    let command = notice.command.as_deref().map(|command| {
        let box_width = text_width - COMMAND_GAP - copy_width;
        let mut line = Line::new(command, fonts::fixed(13.0), TEXT, 20.0);
        line.colour = Color32::from_rgb(0xD3, 0xDB, 0xEC);
        // A long command has no spaces where it must be cut.
        let mut job = egui::text::LayoutJob::single_section(
            line.text.to_owned(),
            egui::TextFormat {
                font_id: line.font,
                color: line.colour,
                line_height: Some(line.height),
                ..Default::default()
            },
        );
        job.wrap.max_width = box_width - 2.0 * COMMAND_PADDING.x;
        job.wrap.break_anywhere = true;
        let galley = ui.painter().layout_job(job);
        let size = vec2(box_width, galley.size().y + 2.0 * COMMAND_PADDING.y);
        (galley, size)
    });
    let mut text_height = words.height;
    if let Some((_, size)) = &command {
        text_height += EXTRA_TOP + size.y.max(BUTTON_HEIGHT);
    }
    if notice.meter.is_some() {
        text_height += EXTRA_TOP + METER_HEIGHT;
    }
    let buttons_height = if notice.buttons.is_empty() {
        0.0
    } else {
        BUTTON_HEIGHT
    };
    let height = 2.0 * PAD + text_height.max(PICTURE_SIZE).max(buttons_height);

    // The room is exactly the bar and the space under it; the layout adds nothing.
    let spacing = std::mem::replace(&mut ui.spacing_mut().item_spacing.y, 0.0);
    let (slot, _) =
        ui.allocate_exact_size(vec2(width, (height + BELOW) * progress), Sense::hover());
    ui.spacing_mut().item_spacing.y = spacing;
    let bar = Rect::from_min_size(
        pos2(slot.left(), slot.bottom() - BELOW * progress - height),
        vec2(width, height),
    );
    let mut child = ui.new_child(
        UiBuilder::new()
            .id_salt(id)
            .max_rect(bar)
            .layout(Layout::top_down(Align::LEFT)),
    );
    if progress < 1.0 {
        child.set_clip_rect(slot.intersect(child.clip_rect()));
    }
    let ui = &mut child;
    let painter = ui.painter().clone();
    painter.rect_filled(bar, CornerRadius::same(CORNER), PANEL);
    let centre = pos2(bar.left() + PAD_LEFT + PICTURE_SIZE / 2.0, bar.center().y);
    let stand_in = Rect::from_center_size(centre, vec2(PICTURE_SIZE, PICTURE_SIZE));
    let logo = notice
        .logo
        .is_some_and(|name| logos::draw(&painter, stand_in, name, false));
    if !logo {
        key::picture(
            &painter,
            centre,
            notice.picture,
            PICTURE_SIZE,
            notice.colour,
        );
    }

    let mut pressed = None;
    let at = pos2(bar.left() + text_left, bar.center().y - text_height / 2.0);
    words.paint(&painter, at);
    let mut below = at.y + words.height;
    if let Some((galley, size)) = command {
        below += EXTRA_TOP;
        let row = size.y.max(BUTTON_HEIGHT);
        let field = Rect::from_min_size(pos2(at.x, below + (row - size.y) / 2.0), size);
        painter.rect_filled(field, CornerRadius::same(12), TRAY);
        painter.galley(field.min + COMMAND_PADDING, galley, TEXT);
        let spot = Rect::from_min_size(
            pos2(
                field.right() + COMMAND_GAP,
                below + (row - BUTTON_HEIGHT) / 2.0,
            ),
            vec2(copy_width, BUTTON_HEIGHT),
        );
        let copy = Button {
            words: Some(if notice.copied { "Copied" } else { "Copy" }),
            picture: Some("copy"),
            width: Width::Exact(copy_width, BUTTON_FACE),
            ..Button::new(id.with("copy"), "Copy")
        };
        if key::button(&mut ui.new_child(UiBuilder::new().max_rect(spot)), &copy).acted {
            pressed = Some(Pressed::Copy);
        }
        below += row;
    }
    if let Some(done) = notice.meter {
        below += EXTRA_TOP;
        let track = Rect::from_min_size(pos2(at.x, below), vec2(text_width, METER_HEIGHT));
        painter.rect_filled(track, CornerRadius::same(4), TRAY);
        let filled = vec2(text_width * done.clamp(0.0, 1.0), METER_HEIGHT);
        painter.rect_filled(
            Rect::from_min_size(track.min, filled),
            CornerRadius::same(4),
            METER_FILL,
        );
    }

    let mut left = bar.right() - PAD - buttons_width + GAP;
    for (index, (action, button_width)) in notice.buttons.iter().zip(widths).enumerate() {
        let spot = Rect::from_min_size(
            pos2(left, bar.center().y - BUTTON_HEIGHT / 2.0),
            vec2(button_width, BUTTON_HEIGHT),
        );
        let button = Button {
            words: Some(action.words),
            tint: action.tint,
            lit: action.lit,
            width: Width::Exact(button_width, BUTTON_FACE),
            ..Button::new(id.with(("button", index)), action.words)
        };
        if key::button(&mut ui.new_child(UiBuilder::new().max_rect(spot)), &button).acted {
            pressed = Some(Pressed::Button(index));
        }
        left += button_width + GAP;
    }
    pressed
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::look::colors::AMBER;

    fn request() -> Notice {
        Notice {
            logo: None,
            picture: "device-mobile",
            colour: AMBER.bright,
            title: "Pixel 9 wants to connect".to_owned(),
            line: "Only allow it if this is you.".to_owned(),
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

    /// The section's room under the bar in a window without a screen, on a made-up clock.
    struct Window {
        ctx: egui::Context,
    }

    impl Window {
        fn new() -> Self {
            let ctx = egui::Context::default();
            crate::theme::install(&ctx);
            Self { ctx }
        }

        /// Draws the bar `millis` after the start and returns how far it moved
        /// the section down and how much lower the section became.
        fn frame(&self, millis: u64, notice: Option<&Notice>) -> (f32, f32) {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(900.0, 640.0))),
                time: Some(millis as f64 / 1000.0),
                ..Default::default()
            };
            let mut taken = (0.0, 0.0);
            let mut output = self.ctx.run_ui(input, |ui| {
                let before = ui.available_rect_before_wrap();
                bar(ui, Id::NULL.with("test-notice"), notice);
                let after = ui.available_rect_before_wrap();
                taken = (after.top() - before.top(), before.height() - after.height());
            });
            // Nothing is painted, so the textures are dropped on purpose.
            output.textures_delta.clear();
            taken
        }

        /// Runs from `from` in steps of 16 ms for two seconds and returns the last room.
        fn settle(&self, from: u64, notice: Option<&Notice>) -> (f32, f32) {
            let mut taken = (0.0, 0.0);
            for step in 0..125 {
                taken = self.frame(from + step * 16, notice);
            }
            taken
        }
    }

    #[test]
    fn the_bar_takes_its_own_height_and_12px_from_the_section() {
        let window = Window::new();
        assert_eq!(window.frame(0, None), (0.0, 0.0), "no notice, no room");
        // Two lines of words and a button: 48 high and 12 of padding above and below.
        let (down, less) = window.settle(16, Some(&request()));
        assert_eq!((down, less), (72.0 + BELOW, 72.0 + BELOW));
    }

    #[test]
    fn the_bar_is_as_high_as_what_it_holds() {
        let window = Window::new();
        let mut words_only = request();
        words_only.buttons.clear();
        window.frame(0, None);
        let (low, _) = window.settle(16, Some(&words_only));
        // The title is 16px on a 21.6px line, the words under it 14px on 18.9px, with 2px between.
        assert!((low - BELOW - 66.5).abs() < 1.0, "two lines alone: {low}");
        let mut with_meter = request();
        with_meter.meter = Some(0.5);
        let (metered, _) = window.settle(2016, Some(&with_meter));
        assert!(metered > 72.0 + BELOW, "the meter adds room: {metered}");
        let mut with_command = request();
        with_command.command = Some("sudo ufw allow 47653/tcp".to_owned());
        let (boxed, _) = window.settle(4016, Some(&with_command));
        assert!(boxed > 110.0 + BELOW, "the box adds room: {boxed}");
    }

    #[test]
    fn the_bar_opens_and_closes_with_a_spring() {
        let window = Window::new();
        window.frame(0, None);
        window.frame(16, Some(&request()));
        let (opening, _) = window.frame(116, Some(&request()));
        assert!(opening > 0.0 && opening < 72.0 + BELOW, "{opening}");
        window.settle(132, Some(&request()));
        window.frame(2132, None);
        let (closing, _) = window.frame(2232, None);
        assert!(closing > 0.0 && closing < 72.0 + BELOW, "{closing}");
        assert_eq!(window.settle(2248, None), (0.0, 0.0), "closed, no room");
    }

    #[test]
    fn a_bar_that_comes_back_into_view_is_there_at_once() {
        let window = Window::new();
        assert_eq!(window.frame(0, Some(&request())).0, 72.0 + BELOW);
    }
}
