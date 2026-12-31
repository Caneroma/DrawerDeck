//! The one sheet of every guide (`docs/features/buttons-that-just-work.md` E): the steps at the
//! left, each to be opened at any time; at the right the title, the words, the drawing of the
//! other program's page (`guide_art`) and the fields of one step; at the foot "Back" and "Next".
//! A guide is a table of steps (`Guide`), so that a text is changed in one place. What a step
//! asks for and what Next does is its owner's: Discord, OBS, GitHub, and the one-page sheets of
//! a program that is not on this PC.

use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, Frame, Id, Layout, Modal, Rect, Role, Sense,
    Stroke, StrokeKind, Ui, UiBuilder, WidgetInfo, pos2, vec2,
};

use super::guide_art::{self, Art};
use crate::look::colors::{self, PANEL, SOFT, TEXT, TRAY, Tint};
use crate::look::field;
use crate::look::fonts;
use crate::look::key::{self, Button, Width};
use crate::look::logos;
use crate::look::motion;

/// The words of a guide are never smaller.
pub const SIZE: f32 = 16.0;
/// Paragraphs and numbered lists.
const PARA: f32 = 17.0;
/// Below this width of the content area the left column is narrower, as the way's sheet.
const COMPACT_BELOW: f32 = 900.0;
const LEFT: f32 = 276.0;
const LEFT_COMPACT: f32 = 236.0;
const LEFT_FACE: Color32 = Color32::from_rgb(0x0F, 0x17, 0x28);
const SHADE: Color32 = Color32::from_rgba_unmultiplied_const(5, 9, 19, 184);
const CORNER: u8 = 22;
/// The coral of a refusal's frame and sign.
const WRONG: Color32 = Color32::from_rgb(0xFF, 0x7A, 0x66);
const NOW_WIDTH: f32 = 128.0;

/// Which sheet is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Which {
    Discord,
    Obs,
    GitHub,
    Get(Get),
}

/// The one-page sheets: what a row lacks before it can work.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Get {
    Docker,
    DockerStopped,
    DockerRights,
    Steam,
    Claude,
    Codex,
    OpenCode,
    Antigravity,
}

/// One card of "Before you start".
pub struct Fact {
    pub picture: &'static str,
    pub tint: Tint,
    pub title: &'static str,
    pub words: &'static str,
}

/// One step: everything about it that does not change while the window runs. `**` marks bold.
pub struct Step {
    /// Its name in the list at the left.
    pub title: &'static str,
    pub head: &'static str,
    pub text: &'static str,
    pub list: &'static [&'static str],
    pub art: Option<Art>,
    /// The words stand beside the drawing, not above it.
    pub side: bool,
    pub facts: &'static [Fact],
    /// The blue key at the foot.
    pub next: &'static str,
}

/// What a step has when it says nothing else.
pub const STEP: Step = Step {
    title: "",
    head: "",
    text: "",
    list: &[],
    art: None,
    side: false,
    facts: &[],
    next: "Next",
};

/// The word of the foot key of "Before you start": that step has no number.
pub const START: &str = "Start";

pub struct Guide {
    pub name: &'static str,
    pub about: &'static str,
    pub picture: &'static str,
    pub tint: Tint,
    /// The headings of the list, each with how many steps stand under it.
    pub groups: &'static [(&'static str, usize)],
    pub steps: &'static [Step],
}

impl Guide {
    /// The number a step shows, None for "Before you start".
    pub fn number(&self, at: usize) -> Option<usize> {
        match self.steps.first() {
            Some(first) if first.next == START => (at > 0).then_some(at),
            _ => Some(at + 1),
        }
    }

    /// How many steps have a number.
    pub fn count(&self) -> usize {
        self.number(self.steps.len() - 1).unwrap_or(0)
    }

    /// What a screen reader says of the sheet, such as "Step 5 of 8, Tell Discord where to
    /// answer".
    pub fn said(&self, at: usize) -> String {
        let head = self.steps[at].head;
        match self.number(at) {
            Some(number) if self.count() > 1 => {
                format!("Step {number} of {}, {head}", self.count())
            }
            _ => head.to_string(),
        }
    }
}

/// Where a guide stands. It stays while the window runs, so a closed guide opens where it was.
#[derive(Debug, Default, Clone)]
pub struct Progress {
    pub at: usize,
    /// One bit for each step left by Next.
    pub done: u32,
    /// Its page was opened in the browser.
    pub opened: bool,
    /// What the step offers to copy was copied.
    pub copied: bool,
    /// Connect was pressed here and its answer is not shown yet.
    pub connecting: bool,
    /// The sign-in had failed at the last look: the last step opens when it does.
    pub failed: bool,
    /// The step just changed: the keyboard goes to what comes first in it.
    pub focus: bool,
}

impl Progress {
    pub fn go(&mut self, at: usize) {
        self.at = at;
        self.focus = true;
    }

    /// Next: the step is done and the one after it opens.
    pub fn next(&mut self, steps: usize) {
        self.done |= 1 << self.at;
        if self.at + 1 < steps {
            self.go(self.at + 1);
        }
    }

    pub fn is_done(&self, at: usize) -> bool {
        self.done & (1 << at) != 0
    }
}

/// The state of the foot.
pub struct Foot<'a> {
    /// The blue key is lit: the step's own condition holds. Not lit, it still goes on.
    pub lit: bool,
    /// Words for the blue key other than the step's own.
    pub label: Option<&'a str>,
    /// "Open the page again", beside Back.
    pub again: Option<&'a str>,
}

/// The two places of a step that its owner draws: above the list and at the end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slot {
    Top,
    Extra,
}

/// What draws a step's slots.
pub type Draw<'a> = dyn FnMut(&mut Ui, Slot, &mut Progress) + 'a;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    Stay,
    Close,
    Go(usize),
    Back,
    Next,
    Again,
}

/// The id of the blue key, for the keyboard.
pub fn next_id() -> Id {
    Id::NULL.with("guide-next")
}

pub fn step_id(at: usize) -> Id {
    Id::NULL.with(("guide-step", at))
}

pub fn back_id() -> Id {
    Id::NULL.with("guide-back")
}

pub fn close_id() -> Id {
    Id::NULL.with("guide-close")
}

/// Draws a sheet over `area`, the content area: Esc and a press beside it close it.
fn modal(ctx: &egui::Context, area: Rect, add: impl FnOnce(&mut Ui, Rect) -> Act) -> Act {
    let id = Id::NULL.with("connections-guide");
    let place = Modal::default_area(id)
        .anchor(Align2::LEFT_TOP, area.min.to_vec2())
        .fade_in(false);
    let response = Modal::new(id)
        .area(place)
        .backdrop_color(Color32::TRANSPARENT)
        .frame(Frame::NONE)
        .show(ctx, |ui| {
            ui.set_min_size(area.size());
            ui.set_max_size(area.size());
            let inside = Rect::from_min_size(ui.max_rect().min, area.size());
            let sheet = inside.shrink2(vec2(16.0, 14.0));
            ui.painter().rect_filled(inside, 0.0, SHADE);
            let beside = ui.input(|i| {
                i.pointer.primary_clicked()
                    && i.pointer
                        .interact_pos()
                        .is_some_and(|at| inside.contains(at) && !sheet.contains(at))
            });
            ui.painter()
                .rect_filled(sheet, CornerRadius::same(CORNER), PANEL);
            let act = add(ui, sheet);
            if beside { Act::Close } else { act }
        });
    if response.should_close() {
        Act::Close
    } else {
        response.inner
    }
}

/// The X at the top right of the sheet.
fn close_key(ui: &mut Ui, sheet: Rect) -> bool {
    let at = Rect::from_min_size(
        pos2(sheet.right() - 68.0, sheet.top() + 20.0),
        vec2(46.0, 48.0),
    );
    let close = Button {
        picture: Some("x"),
        words: None,
        width: Width::Square,
        ..Button::new(close_id(), "Close")
    };
    key::button(&mut ui.new_child(UiBuilder::new().max_rect(at)), &close).acted
}

/// The sheet of a guide at its step. The keyboard goes through the steps, what the step holds,
/// Back, Next and the X.
pub fn sheet(
    ctx: &egui::Context,
    area: Rect,
    guide: &Guide,
    progress: &mut Progress,
    foot: &Foot,
    draw: &mut Draw,
) -> Act {
    let compact = area.width() < COMPACT_BELOW;
    let at = progress.at.min(guide.steps.len() - 1);
    let step = &guide.steps[at];
    // The step's own field takes the flag first; else the keyboard goes to the blue key.
    let focus = progress.focus;
    modal(ctx, area, |ui, sheet| {
        let name = guide.said(at);
        ui.interact(sheet, Id::NULL.with("guide-name"), Sense::hover())
            .widget_info(|| WidgetInfo::labeled(Role::Dialog, true, name.clone()));
        let width = if compact { LEFT_COMPACT } else { LEFT };
        let left = Rect::from_min_size(sheet.min, vec2(width, sheet.height()));
        ui.painter().rect_filled(
            left,
            CornerRadius {
                nw: CORNER,
                sw: CORNER,
                ne: 0,
                se: 0,
            },
            LEFT_FACE,
        );
        let mut act = list(ui, left, guide, progress, compact);
        let right = Rect::from_min_max(
            pos2(left.right() + 30.0, sheet.top()),
            pos2(sheet.right() - 30.0, sheet.bottom()),
        );
        // the title, beside the X
        let title = ui.painter().layout(
            step.head.to_string(),
            fonts::medium(26.0),
            TEXT,
            right.width() - 56.0,
        );
        let top = sheet.top() + 26.0;
        let body_top = top + title.size().y.max(34.0) + 14.0;
        ui.painter().galley(pos2(right.left(), top), title, TEXT);
        let foot_top = sheet.bottom() - 24.0 - 48.0;
        let body = Rect::from_min_max(
            pos2(right.left() - 6.0, body_top),
            pos2(right.right() + 12.0, foot_top - 10.0),
        );
        let mut inside = ui.new_child(UiBuilder::new().max_rect(body));
        inside.set_clip_rect(body);
        egui::ScrollArea::vertical()
            .id_salt(("guide-body", guide.name, at))
            .auto_shrink([false, false])
            .show(&mut inside, |ui| {
                // Room round the words, so that the rings and the focus frames are not cut.
                Frame::NONE
                    .inner_margin(egui::Margin {
                        left: 6,
                        right: 12,
                        top: 4,
                        bottom: 6,
                    })
                    .show(ui, |ui| {
                        ui.set_width(right.width());
                        ui.spacing_mut().item_spacing = vec2(8.0, 14.0);
                        contents(ui, guide, step, progress, compact, draw);
                    });
            });
        // the foot
        let row = Rect::from_min_max(
            pos2(right.left(), foot_top),
            pos2(right.right(), sheet.bottom() - 24.0),
        );
        let mut at_foot = ui.new_child(
            UiBuilder::new()
                .max_rect(row)
                .layout(Layout::left_to_right(Align::Min)),
        );
        // A narrow sheet keeps Back, "again" and Next in one row: tighter, and without its sign.
        at_foot.spacing_mut().item_spacing.x = if compact { 8.0 } else { 12.0 };
        if guide.steps.len() > 1 {
            let back = Button {
                picture: Some("arrow-left"),
                enabled: at > 0,
                width: Width::Exact(if compact { 96.0 } else { 104.0 }, 44.0),
                words_size: SIZE,
                ..Button::new(back_id(), "Back")
            };
            if key::button(&mut at_foot, &back).acted {
                act = Act::Back;
            }
        }
        if let Some(words) = foot.again {
            let again = Button {
                picture: (!compact).then_some("arrow-square-out"),
                words_size: SIZE,
                ..Button::new(Id::NULL.with("guide-again"), words)
            };
            if key::button(&mut at_foot, &again).acted {
                act = Act::Again;
            }
        }
        let label = foot.label.unwrap_or(step.next);
        let least = if compact { 100.0 } else { NOW_WIDTH };
        let wide = (width_of(ui, label, false) + 8.0).max(least);
        let place = Rect::from_min_size(pos2(row.right() - wide, row.top()), vec2(wide, 48.0));
        let next = Button {
            lit: foot.lit,
            tint: if foot.lit {
                colors::BLUE
            } else {
                colors::SLATE
            },
            width: Width::Exact(wide, 44.0),
            words_size: SIZE,
            ..Button::new(next_id(), label)
        };
        if key::button(&mut ui.new_child(UiBuilder::new().max_rect(place)), &next).acted {
            act = Act::Next;
        }
        if focus && progress.focus {
            progress.focus = false;
            ui.memory_mut(|m| m.request_focus(next_id()));
        }
        if close_key(ui, sheet) {
            act = Act::Close;
        }
        act
    })
}

/// The list at the left: who is connected, then every step under its heading.
fn list(ui: &mut Ui, left: Rect, guide: &Guide, progress: &Progress, compact: bool) -> Act {
    let mut act = Act::Stay;
    let (side, top) = if compact { (10.0, 16.0) } else { (14.0, 24.0) };
    let inside = left.shrink2(vec2(side, top));
    let mut column = ui.new_child(UiBuilder::new().max_rect(inside));
    column.set_clip_rect(inside.expand(4.0));
    egui::ScrollArea::vertical()
        .id_salt(("guide-list", guide.name))
        .auto_shrink([false, false])
        .scroll_bar_visibility(egui::containers::scroll_area::ScrollBarVisibility::AlwaysHidden)
        .show(&mut column, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let width = ui.available_width();
            // who
            let about = ui.painter().layout(
                guide.about.to_string(),
                fonts::text(SIZE),
                SOFT,
                width - 46.0,
            );
            let height = (24.0 + about.size().y).max(44.0);
            let (area, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
            let mark = pos2(area.left() + 19.0, area.center().y);
            ui.painter().circle_filled(mark, 19.0, guide.tint.deep);
            let stand_in = Rect::from_center_size(mark, vec2(24.0, 24.0));
            if !logos::draw(ui.painter(), stand_in, guide.name, true) {
                key::picture(ui.painter(), mark, guide.picture, 24.0, guide.tint.bright);
            }
            let x = area.left() + 46.0;
            let name = key::cut_galley(
                ui.painter(),
                guide.name,
                fonts::medium(17.0),
                TEXT,
                width - 46.0,
            );
            ui.painter().galley(pos2(x, area.top()), name, TEXT);
            ui.painter().galley(pos2(x, area.top() + 23.0), about, SOFT);
            ui.add_space(if compact { 10.0 } else { 14.0 });
            let row_height = if compact { 36.0 } else { 40.0 };
            let mut at = 0;
            for &(heading, count) in guide.groups {
                if !heading.is_empty() {
                    ui.add_space(if compact { 4.0 } else { 10.0 });
                    let (area, _) = ui.allocate_exact_size(vec2(width, 22.0), Sense::hover());
                    ui.painter().text(
                        pos2(area.left() + 10.0, area.center().y),
                        Align2::LEFT_CENTER,
                        heading,
                        fonts::medium(SIZE),
                        SOFT,
                    );
                }
                for _ in 0..count {
                    if row_of(ui, guide, at, progress, row_height) {
                        act = Act::Go(at);
                    }
                    at += 1;
                }
            }
        });
    act
}

/// One step of the list. Returns true when pressed.
fn row_of(ui: &mut Ui, guide: &Guide, at: usize, progress: &Progress, height: f32) -> bool {
    let step = &guide.steps[at];
    let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let id = step_id(at);
    let response = ui.interact(area, id, Sense::click());
    let (acted, _) = key::press(ui, id, true, &response);
    let current = progress.at == at;
    let done = progress.is_done(at);
    let painter = ui.painter();
    if current {
        painter.rect_filled(area, CornerRadius::same(12), colors::TAB_FACE);
        painter.line_segment(
            [
                pos2(area.left() + 10.0, area.top() + 0.5),
                pos2(area.right() - 10.0, area.top() + 0.5),
            ],
            Stroke::new(1.0, colors::TAB_EDGE),
        );
    } else if response.hovered() {
        painter.rect_filled(area, CornerRadius::same(12), colors::SHEET);
    }
    let mark = pos2(area.left() + 23.0, area.center().y);
    if done {
        painter.circle_filled(mark, 13.0, colors::DONE);
        key::picture(painter, mark, "check", 16.0, colors::INK);
    } else {
        painter.circle_filled(mark, 13.0, colors::LINE);
        match guide.number(at) {
            Some(number) => {
                painter.text(
                    mark,
                    Align2::CENTER_CENTER,
                    number.to_string(),
                    fonts::medium(SIZE),
                    TEXT,
                );
            }
            None => key::picture(painter, mark, "flag", 15.0, TEXT),
        }
    }
    let font = if current {
        fonts::medium(SIZE)
    } else {
        fonts::text(SIZE)
    };
    let title = key::cut_galley(painter, step.title, font, TEXT, area.width() - 50.0);
    painter.galley(
        pos2(area.left() + 46.0, area.center().y - title.size().y / 2.0),
        title,
        TEXT,
    );
    if response.has_focus() && key::keyboard_in_use(ui) {
        key::outline(ui.painter(), area, 12.0);
    }
    let said = format!(
        "{}{}{}",
        step.title,
        if current { ", current step" } else { "" },
        if done { ", done" } else { "" },
    );
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, said.clone()));
    acted
}

/// What a step holds, from its table and its owner.
fn contents(
    ui: &mut Ui,
    guide: &Guide,
    step: &Step,
    progress: &mut Progress,
    compact: bool,
    draw: &mut Draw,
) {
    let words = |ui: &mut Ui, progress: &mut Progress, draw: &mut Draw| {
        if !step.text.is_empty() {
            rich(ui, step.text, PARA, SOFT);
        }
        draw(ui, Slot::Top, progress);
        if !step.list.is_empty() {
            numbered(ui, step.list);
        }
    };
    let logo = (guide.picture, guide.tint);
    match step.art {
        Some(art) if step.side => {
            let full = ui.available_width();
            let left = ((full - 18.0) * 5.0 / 12.0).floor();
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 18.0;
                let down = Layout::top_down(Align::Min);
                ui.allocate_ui_with_layout(vec2(left, 0.0), down, |ui| {
                    ui.set_width(left);
                    words(ui, progress, draw);
                });
                let right = full - 18.0 - left;
                ui.allocate_ui_with_layout(vec2(right, 0.0), down, |ui| {
                    ui.set_width(right);
                    guide_art::show(ui, art, logo, compact);
                });
            });
        }
        art => {
            words(ui, progress, draw);
            if let Some(art) = art {
                guide_art::show(ui, art, logo, compact);
            }
        }
    }
    for fact in step.facts {
        fact_card(ui, fact);
    }
    draw(ui, Slot::Extra, progress);
}

/// The parts of a line: the words between ** marks (true), the rest (false). Empty parts are
/// left out.
pub fn parts(text: &str) -> Vec<(&str, bool)> {
    text.split("**")
        .enumerate()
        .filter(|(_, part)| !part.is_empty())
        .map(|(i, part)| (part, i % 2 == 1))
        .collect()
}

/// One wrapping text whose ** words are medium and white, the rest in `colour`.
pub fn rich(ui: &mut Ui, text: &str, size: f32, colour: Color32) {
    let mut job = egui::text::LayoutJob::default();
    for (part, bold) in parts(text) {
        let (font_id, color) = if bold {
            (fonts::medium(size), TEXT)
        } else {
            (fonts::text(size), colour)
        };
        job.append(
            part,
            0.0,
            egui::TextFormat {
                font_id,
                color,
                line_height: Some((size * 1.4).round()),
                ..Default::default()
            },
        );
    }
    ui.add(egui::Label::new(job).wrap());
}

/// The numbered list of a step, with the numbers the drawing shows.
fn numbered(ui: &mut Ui, list: &[&str]) {
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 10.0;
        for (i, line) in list.iter().enumerate() {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                let (mark, _) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::hover());
                guide_art::badge(ui.painter(), mark.center(), i + 1);
                ui.vertical(|ui| rich(ui, line, PARA, SOFT));
            });
        }
    });
}

fn well() -> Frame {
    Frame::NONE
        .fill(TRAY)
        .corner_radius(CornerRadius::same(14))
        .inner_margin(egui::Margin::symmetric(14, 12))
}

fn words(ui: &mut Ui, text: &str, font: egui::FontId, colour: Color32) {
    ui.add(egui::Label::new(egui::RichText::new(text).font(font).color(colour)).wrap());
}

fn fact_card(ui: &mut Ui, fact: &Fact) {
    well().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 16.0;
            let (tile, _) = ui.allocate_exact_size(vec2(52.0, 52.0), Sense::hover());
            ui.painter()
                .rect_filled(tile, CornerRadius::same(15), fact.tint.deep);
            key::picture(
                ui.painter(),
                tile.center(),
                fact.picture,
                30.0,
                fact.tint.bright,
            );
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                words(ui, fact.title, fonts::medium(PARA), TEXT);
                rich(ui, fact.words, SIZE, SOFT);
            });
        });
    });
}

/// A soft line of the guide's smallest size.
pub fn note(ui: &mut Ui, text: &str) {
    rich(ui, text, SIZE, SOFT);
}

/// An amber line: what is wrong with a field. Nothing for no words.
pub fn say(ui: &mut Ui, text: &str) {
    if !text.is_empty() {
        rich(ui, text, SIZE, colors::WARN_FILL);
    }
}

/// An ordinary button of a guide, where the layout stands.
pub fn button(ui: &mut Ui, id: &str, label: &str, picture: Option<&str>, lit: bool) -> bool {
    let button = Button {
        picture,
        lit,
        tint: if lit { colors::BLUE } else { colors::SLATE },
        words_size: SIZE,
        ..Button::new(Id::NULL.with(("guide", id)), label)
    };
    key::button(ui, &button).acted
}

/// How wide `label` makes such a button.
fn width_of(ui: &Ui, label: &str, picture: bool) -> f32 {
    let text = ui
        .painter()
        .layout_no_wrap(label.to_string(), fonts::medium(SIZE), TEXT)
        .size()
        .x;
    text + 32.0 + if picture { 28.0 } else { 0.0 }
}

/// A row: words at the left, one button at the right. Returns true when pressed.
pub fn line_with_button(
    ui: &mut Ui,
    add: impl FnOnce(&mut Ui),
    id: &str,
    label: &str,
    picture: Option<&str>,
    lit: bool,
) -> bool {
    let mut pressed = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 14.0;
        let room = ui.available_width() - width_of(ui, label, picture.is_some()) - 14.0;
        ui.allocate_ui_with_layout(vec2(room, 0.0), Layout::top_down(Align::Min), |ui| {
            ui.set_width(room);
            add(ui);
        });
        pressed = button(ui, id, label, picture, lit);
    });
    pressed
}

/// The text to copy, with its Copy key. Returns true when it was copied.
pub fn copy_box(ui: &mut Ui, id: &str, text: &str, copied: bool) -> bool {
    let mut pressed = false;
    well()
        .inner_margin(egui::Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let (label, picture) = if copied {
                ("Copied", "check")
            } else {
                ("Copy", "copy")
            };
            pressed = line_with_button(
                ui,
                |ui| {
                    words(ui, text, fonts::fixed(SIZE), TEXT);
                },
                id,
                label,
                Some(picture),
                !copied,
            );
        });
    if pressed {
        ui.ctx().copy_text(text.to_string());
    }
    pressed
}

/// A well with a sentence and its button, such as "Open the download page".
pub fn offer(ui: &mut Ui, text: &str, label: &str) -> bool {
    let mut pressed = false;
    well().show(ui, |ui| {
        ui.set_width(ui.available_width());
        pressed = line_with_button(
            ui,
            |ui| note(ui, text),
            "download",
            label,
            Some("arrow-square-out"),
            true,
        );
    });
    pressed
}

/// The waiting line with its amber lamp. With `cancel`, true when Cancel was pressed.
pub fn waiting(ui: &mut Ui, text: &str, cancel: bool) -> bool {
    let mut pressed = false;
    let now = ui.input(|i| i.time);
    let lamp = if motion::reduced() || ((now / 0.6) as u64).is_multiple_of(2) {
        colors::RUNNING
    } else {
        colors::dim(colors::RUNNING, 0.4)
    };
    if !motion::reduced() {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(600));
    }
    well().show(ui, |ui| {
        ui.set_width(ui.available_width());
        let line = |ui: &mut Ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                let (dot, _) = ui.allocate_exact_size(vec2(12.0, 22.0), Sense::hover());
                ui.painter().circle_filled(dot.center(), 6.0, lamp);
                ui.vertical(|ui| note(ui, text));
            });
        };
        if cancel {
            pressed = line_with_button(ui, line, "cancel", "Cancel", None, false);
        } else {
            line(ui);
        }
    });
    pressed
}

/// The box of a refusal: what happened, why, and the button to where it is put right.
pub fn refused(ui: &mut Ui, title: &str, text: &str, label: &str) -> bool {
    let mut pressed = false;
    let shown = well().show(ui, |ui| {
        ui.set_width(ui.available_width());
        pressed = line_with_button(
            ui,
            |ui| {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    let (sign, _) = ui.allocate_exact_size(vec2(20.0, 22.0), Sense::hover());
                    key::picture(ui.painter(), sign.center(), "warning", 20.0, WRONG);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        words(ui, title, fonts::medium(SIZE), TEXT);
                        note(ui, text);
                    });
                });
            },
            "to-the-step",
            label,
            None,
            false,
        );
    });
    ui.painter().rect_stroke(
        shown.response.rect,
        CornerRadius::same(14),
        Stroke::new(2.0, WRONG),
        StrokeKind::Inside,
    );
    pressed
}

/// A field of a step, with its name above.
pub struct Input<'a> {
    pub id: Id,
    pub name: &'a str,
    pub example: &'a str,
    /// What is typed is right: a check stands in the field.
    pub right: bool,
    /// What is wrong with it: an amber frame and these words. Empty for nothing.
    pub wrong: &'a str,
}

/// What of a field's text can be read.
pub enum Shows<'a> {
    All,
    /// Dots, as a password.
    Dots,
    /// Dots until Show is pressed.
    Asked(&'a mut bool),
}

pub fn field(ui: &mut Ui, input: &Input, text: &mut String, shows: Shows) -> egui::Response {
    let response = ui
        .scope(|ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 7.0);
            words(ui, input.name, fonts::medium(SIZE), TEXT);
            let (response, width) = ui
                .horizontal(|ui| {
                    let full = ui.available_width();
                    let (width, hidden, asked) = match shows {
                        Shows::All => (full, false, None),
                        Shows::Dots => (full, true, None),
                        Shows::Asked(shown) => (full - 100.0, !*shown, Some(shown)),
                    };
                    let response = field::secret_field(
                        ui,
                        input.id,
                        text,
                        input.example,
                        input.name,
                        width,
                        hidden,
                    );
                    if let Some(shown) = asked {
                        let label = if *shown { "Hide" } else { "Show" };
                        let show = Button {
                            width: Width::Exact(92.0, 44.0),
                            words_size: SIZE,
                            ..Button::new(input.id.with("show"), label)
                        };
                        if key::button(ui, &show).acted {
                            *shown = !*shown;
                        }
                    }
                    (response, width)
                })
                .inner;
            // The field's own box: the text edit stands 14 inside it.
            let edge = Rect::from_min_size(
                pos2(
                    response.rect.left() - 14.0,
                    response.rect.center().y - field::FIELD_HEIGHT / 2.0,
                ),
                vec2(width, field::FIELD_HEIGHT),
            );
            if input.right {
                key::picture(
                    ui.painter(),
                    pos2(edge.right() - 20.0, edge.center().y),
                    "check",
                    18.0,
                    colors::DONE,
                );
            }
            if !input.wrong.is_empty() && !response.has_focus() {
                ui.painter().rect_stroke(
                    edge,
                    CornerRadius::same(14),
                    Stroke::new(2.0, colors::WARN_FILL),
                    StrokeKind::Inside,
                );
            }
            response
        })
        .inner;
    say(ui, input.wrong);
    response
}

/// What the end of a guide asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    Stay,
    Close,
    Make,
    Who,
}

/// "… is connected": what now.
pub fn done(
    ctx: &egui::Context,
    area: Rect,
    guide: &Guide,
    head: &str,
    make: &str,
    tip: &str,
) -> End {
    let mut end = End::Stay;
    let act = modal(ctx, area, |ui, sheet| {
        ui.interact(sheet, Id::NULL.with("guide-name"), Sense::hover())
            .widget_info(|| WidgetInfo::labeled(Role::Dialog, true, head.to_string()));
        let painter = ui.painter();
        let middle = sheet.center().x;
        let top = sheet.center().y - 190.0;
        let mark = pos2(middle, top + 52.0);
        painter.circle_filled(mark, 52.0, guide.tint.deep);
        let stand_in = Rect::from_center_size(mark, vec2(62.0, 62.0));
        if !logos::draw(painter, stand_in, guide.name, true) {
            key::picture(painter, mark, guide.picture, 62.0, guide.tint.bright);
        }
        let tick = mark + vec2(39.0, 37.0);
        painter.circle_filled(tick, 26.0, PANEL);
        painter.circle_filled(tick, 21.0, colors::DONE);
        key::picture(painter, tick, "check", 24.0, colors::INK);
        for (y, words, font, colour) in [
            (146.0, head, fonts::medium(30.0), TEXT),
            (
                184.0,
                "You never have to do this again on this PC.",
                fonts::text(PARA),
                SOFT,
            ),
        ] {
            painter.text(
                pos2(middle, top + y),
                Align2::CENTER_CENTER,
                words,
                font,
                colour,
            );
        }
        let other = "Choose who sees it";
        let wide = width_of(ui, make, true) + 8.0;
        let narrow = width_of(ui, other, true) + 8.0;
        let both = wide + 12.0 + narrow;
        let row = Rect::from_min_size(pos2(middle - both / 2.0, top + 222.0), vec2(both, 48.0));
        let mut keys = ui.new_child(
            UiBuilder::new()
                .max_rect(row)
                .layout(Layout::left_to_right(Align::Min)),
        );
        keys.spacing_mut().item_spacing.x = 12.0;
        let first = Id::NULL.with("guide-make");
        let making = Button {
            picture: Some("plus"),
            lit: true,
            tint: colors::BLUE,
            width: Width::Exact(wide, 44.0),
            words_size: SIZE,
            ..Button::new(first, make)
        };
        if key::button(&mut keys, &making).acted {
            end = End::Make;
        }
        let who = Button {
            picture: Some("device-mobile"),
            width: Width::Exact(narrow, 44.0),
            words_size: SIZE,
            ..Button::new(Id::NULL.with("guide-who"), other)
        };
        if key::button(&mut keys, &who).acted {
            end = End::Who;
        }
        let mut job =
            egui::text::LayoutJob::simple(tip.to_string(), fonts::text(SIZE), SOFT, 440.0);
        job.halign = Align::Center;
        let tip = ui.painter().layout_job(job);
        ui.painter().galley(pos2(middle, top + 298.0), tip, SOFT);
        if ui.memory(|m| m.focused()).is_none() {
            ui.memory_mut(|m| m.request_focus(first));
        }
        if close_key(ui, sheet) {
            Act::Close
        } else {
            Act::Stay
        }
    });
    if act == Act::Close { End::Close } else { end }
}

#[cfg(test)]
#[path = "guide_tests.rs"]
mod tests;
