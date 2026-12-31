//! The sheet of the way: over the content area, with the shade. On the left
//! the button as far as it is made, its sentence and three dots for the steps;
//! on the right the question of the page, its answers, the X and Back. A press
//! beside the sheet, the X, or Esc on the first page closes it. Esc and Back on
//! any other page go one page back. The keyboard steers over the page by its
//! stops (`nav`): arrows, Tab, Enter; typing goes to the search field. Nothing is
//! stored here: the caller decides what a step means.

use std::f32::consts::{FRAC_PI_2, PI};
use std::path::PathBuf;

use eframe::egui::{
    self, Color32, Context, Event, Id, Key, Modifiers, Pos2, Rect, Role, Sense, Stroke, Ui,
    WidgetInfo, pos2, vec2,
};

use super::app_pick;
use super::connection_page;
use super::hero_control;
use super::hero_few;
use super::info_hero;
use super::info_page;
use super::limit_pick;
use super::nav::{self, Dir};
use super::parts;
use super::program_pick;
use super::project_pick;
use super::sentence::{self, Piece};
use super::steps;
use super::use_page;
use super::watch;
use super::{
    Backed, OneOf, Only, Page, Tab, Then, Way, hero, last, open, path, pc, pictures, press,
    script_page, sound, teach, what,
};
use crate::buttons::app_tile;
use crate::buttons::choices::Choice;
use crate::buttons::deck::{shown_form, tint_of};
use crate::buttons::deck_media;
use crate::buttons::levels::Levels;
use crate::buttons::logos;
use crate::buttons::overlay;
use crate::buttons::programs::Programs;
use crate::look::colors::{PANEL, SOFT, TEXT};
use crate::look::{fonts, key, motion};
use crate::macros::model::MacroForm;
use deck_host::macros::registry::MacroKind;
use deck_host::programs::look::Seen;

/// The distance of the sheet from the page's edges.
const INSET_X: f32 = 16.0;
const INSET_Y: f32 = 14.0;
const CORNER: f32 = 22.0;
/// Below this width of page the left column and its button are smaller.
const COMPACT_BELOW: f32 = 900.0;
/// The left column, and what it holds, wide and compact.
const HERO_WIDTH: f32 = 276.0;
const HERO_KEY: egui::Vec2 = vec2(178.0, 112.0);
/// The control of a level in the left column: as tall as a button, as wide as the column's text.
const LEVEL_HEIGHT: f32 = 112.0;
const COMPACT_LEVEL_HEIGHT: f32 = 100.0;
const COMPACT_WIDTH: f32 = 220.0;
const COMPACT_KEY: egui::Vec2 = vec2(150.0, 100.0);
const HERO_FACE: Color32 = Color32::from_rgb(0x0F, 0x17, 0x28);
pub(super) const HERO_TOP: f32 = 74.0;
const HERO_SIDE: f32 = 24.0;
/// The room either side of one of a few in a narrow sheet: its outputs are wider then, so a name is read.
const FEW_SIDE_COMPACT: f32 = 10.0;
const SAY_SIZE: f32 = 17.0;
const SAY_GAP: f32 = 26.0;
/// The corner of a key.
/// The corner of a blank button's face.
const KEY_CORNER: f32 = 15.0;
/// A blank button: its face, the centre of its plus, and where its name stands from
/// the left and from the bottom of the face.
const BLANK_FACE: f32 = 106.0;
const BLANK_PLUS: f32 = 30.0;
const BLANK_SIDE: f32 = 13.0;
const BLANK_BOTTOM: f32 = 14.0;
/// A mic button's two looks with their words.
const MIC_LOOKS_HEIGHT: f32 = 144.0;
const DOT: f32 = 9.0;
const DOT_ON: f32 = 26.0;
const DOT_GAP: f32 = 7.0;
/// The right column's padding and the X.
const ASK_LEFT: f32 = 30.0;
const ASK_RIGHT: f32 = 30.0;
const ASK_TOP: f32 = 26.0;
const ASK_BOTTOM: f32 = 20.0;
const CLOSE_TOP: f32 = 20.0;
const CLOSE_RIGHT: f32 = 22.0;
/// The foot row: Back and the button of the page sit 44px high, 4px above its bottom edge.
const FOOT_HEIGHT: f32 = 48.0;
const FOOT_BUTTON: f32 = 44.0;
/// The shade over the content area, and the slide and fade of a page change.
const SHADE: Color32 = Color32::from_rgba_unmultiplied_const(5, 9, 19, 184);
const SLIDE: f32 = 26.0;
const SLIDE_SECS: f32 = 0.24;
const GAP_UNDERLINE: Color32 = Color32::from_rgb(0x46, 0x55, 0x7A);
const STEP_BLUE: Color32 = Color32::from_rgb(0x74, 0xA8, 0xFF);
const STEP_DOT: Color32 = Color32::from_rgb(0x2F, 0x3D, 0x5C);
/// The gap the sentence leaves for the name of a button: 110px, dashed.
const GAP_WIDTH: f32 = 110.0;
/// One line of the sentence: 17px at 1.45.
const SAY_LINE: f32 = SAY_SIZE * 1.45;
/// From the sentence to Try it.
const TRY_GAP: f32 = 24.0;

/// What the sheet's page asks for. The caller acts on it: a button made, a file
/// to find, or nothing.
#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    /// Nothing was asked this frame.
    Stay,
    /// The page is taken and goes on (the sheet does this itself).
    Forward(Page),
    /// A result of the search leads to the tab for files and scripts (the sheet does this itself).
    Files,
    /// A program, website or folder is chosen, with its form: made and stored
    /// at once, then opened in the column.
    Take(Choice, Box<MacroForm>),
    /// "Show on and off" is switched on, or "Show it once" pressed: the watch
    /// starts.
    Watch,
    /// The watch is answered: the button knows it by what was seen, or else by
    /// its last press.
    Know(Option<Seen>),
    /// The script that turns the button off is written.
    OffScript(String),
    /// A program, a folder or a script is to be found by its file.
    Find(Find),
    /// A path written where there is no file window: the file it names is the one found.
    Path(Find, PathBuf),
    /// "Add to my deck": the made button is stored at the end of the open deck.
    Add,
    /// "Music on your deck" when the open deck has one already: the way closes and that one is chosen.
    Show(String),
    /// A picture is chosen on "Choose a picture" for a stored button being changed:
    /// it is stored at once, and the sheet closes.
    Picture(String),
    /// The program of a made or stored button's keys or mic, chosen on "In which
    /// program?": the way sets it, or the column stores it.
    OnlyIn(OneOf, Only),
    /// "Try it": the made button runs without being stored. True when the
    /// question of a button that asks first was answered yes.
    Try(bool),
    /// "Stop" while a tried script runs: the run is asked to end.
    Stop,
    /// The sheet closes and the window opens another section (a line about a connection that is off).
    Section(crate::sections::Section),
    /// The sheet closes: X, a press beside it, or Esc on the first page.
    Closed,
}

/// What to find by its file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Find {
    Program,
    Folder,
    /// A file whose text is a script.
    Script,
    /// Any file, for a button that opens it.
    File,
}

/// Shows the sheet over `area`, the page, and returns what it asked for. Esc is
/// taken before anything else sees it.
pub fn show(
    ctx: &Context,
    way: &mut Way,
    programs: &mut Programs,
    levels: &mut Levels,
    area: Rect,
) -> Step {
    nav::begin_frame(ctx);
    // A plain Esc goes back; Ctrl + Esc is a chord for a page that records keys.
    let mut escape = nav::plain_key(ctx, Key::Escape);
    // Escape first cancels a name being changed in its field: the old name is kept, the sheet stays.
    if escape && way.name_edit.is_some() {
        way.name_edit = None;
        escape = false;
    }
    // Esc closes the list of kinds of step first: the list stays, and the next Esc goes back.
    if escape && way.steps.menu.is_some() {
        way.steps.menu = None;
        escape = false;
    }
    // Esc closes the list of the info tile page first (a disk, a month or a kind): the page stays.
    if escape && way.info_menu.is_some() {
        way.info_menu = None;
        escape = false;
    }
    // Esc closes the list of kinds of script first.
    if escape && way.kind_menu.is_some() {
        way.kind_menu = None;
        escape = false;
    }
    // Esc closes "Larger" first: the page under it is kept, and the next Esc goes back.
    if escape && way.script_large {
        way.script_large = false;
        escape = false;
    }
    let sheet = area.shrink2(vec2(INSET_X, INSET_Y));
    let fresh = way.field.fresh;
    if fresh {
        // The key that opened the way is not typed into its field.
        ctx.input_mut(|input| {
            input
                .events
                .retain(|event| !matches!(event, Event::Text(_)))
        });
    }
    // The field the keyboard types into: the search of the way, or of the pictures.
    let field = if way.page() == &Page::Pictures {
        pictures::field_id()
    } else {
        field_id()
    };
    // A page that records keys or types takes arrows, Enter and typing while its box has the keyboard.
    let keys_box = match way.page() {
        Page::Keys { .. } | Page::WheelLeft(_) => Some(press::box_id()),
        // A level's control on the last page takes the arrows while it has the keyboard.
        Page::Last
            if way
                .made
                .as_ref()
                .is_some_and(|made| made.choice == Choice::Level) =>
        {
            way.made
                .as_ref()
                .map(|made| hero_control::focus_id(made, way.change.as_ref()))
        }
        Page::Last
            if way
                .made
                .as_ref()
                .is_some_and(|made| made.choice == Choice::Few) =>
        {
            way.made
                .as_ref()
                .map(|made| hero_few::focus_id(made, way.change.as_ref()))
        }
        Page::Script | Page::OffScript => Some(if way.script_large {
            script_page::large_id()
        } else {
            script_page::editor_id()
        }),
        Page::Path(_) => Some(path::field_id()),
        // Without a file window, the third tab has the field for a path.
        Page::Open if way.tab == Tab::Files && way.no_window => Some(path::field_id()),
        // An open volume's slider takes the arrows itself; Tab still goes through the page.
        Page::Steps => way.steps.slider_focus(),
        _ => None,
    };
    let enter = steer(ctx, field, fresh, keys_box);
    let compact = area.width() < COMPACT_BELOW;
    let mut step = Step::Stay;
    let closed = overlay::dialog(
        ctx,
        Id::NULL.with("way-sheet"),
        area,
        Color32::TRANSPARENT,
        fresh,
        |ui, _| {
            ui.painter().rect_filled(area, 0.0, SHADE);
            let beside = ui.input(|input| {
                input.pointer.primary_clicked()
                    && input
                        .pointer
                        .interact_pos()
                        .is_some_and(|at| !sheet.contains(at))
            });
            if beside {
                step = Step::Closed;
            }
            let drawn = paint(ui, sheet, way, programs, Some(levels), compact, enter);
            if step == Step::Stay {
                step = drawn;
            }
        },
    );
    if escape && step == Step::Stay {
        step = back_or_store(way);
    }
    if closed && step == Step::Stay {
        step = Step::Closed;
    }
    match step {
        Step::Forward(page) => {
            way.forward(page);
            ctx.request_repaint();
            Step::Stay
        }
        Step::Files => {
            way.tab = Tab::Files;
            way.field.query.clear();
            way.field.at = 0;
            if way.page() != &Page::Open {
                way.forward(Page::Open);
            }
            ctx.request_repaint();
            Step::Stay
        }
        other => other,
    }
}

/// Back, and Esc: one page back. The list of a stored button is stored when it is left, as its
/// Next stores it; a list with no step is not stored, and the sheet closes.
fn back_or_store(way: &mut Way) -> Step {
    if way.page() == &Page::Steps && way.change.is_some() {
        return match way.made.as_ref() {
            Some(made) if !made.form.steps.is_empty() => {
                Step::Take(Choice::Steps, Box::new(made.form.clone()))
            }
            _ => Step::Closed,
        };
    }
    match way.back() {
        Backed::Moved => Step::Stay,
        Backed::Closes => Step::Closed,
    }
}

/// The sheet of a button that was added, fading while its button flies. It is
/// drawn with no dialog of its own: the deck under it stays usable, and nothing
/// in it can be pressed any more.
pub fn fade(ctx: &Context, way: &mut Way, programs: &mut Programs, area: Rect, alpha: f32) {
    let sheet = area.shrink2(vec2(INSET_X, INSET_Y));
    let compact = area.width() < COMPACT_BELOW;
    egui::Area::new(Id::NULL.with("way-sheet-fade"))
        .order(egui::Order::Foreground)
        .fixed_pos(area.min)
        .interactable(false)
        .show(ctx, |ui| {
            ui.set_opacity(alpha);
            ui.set_clip_rect(area);
            ui.painter().rect_filled(area, 0.0, SHADE);
            paint(ui, sheet, way, programs, None, compact, false);
        });
}

/// The question the page of the way asks: the sheet's name for a screen reader.
pub fn question(way: &Way) -> String {
    let words = match way.page() {
        Page::What => what::TITLE,
        Page::Open => open::TITLE,
        Page::Keys {
            then: Some(Then::Wheel),
            ..
        } => press::WHEEL_RIGHT_TITLE,
        Page::Keys { .. } => press::TITLE,
        Page::Sound | Page::Mic | Page::Speaker(_) | Page::Media => sound::title_of(way.page()),
        Page::ProgramOf(_) => program_pick::TITLE,
        Page::Pc => pc::TITLE,
        Page::Teach => {
            return way.teach.as_ref().map_or(String::new(), |teach| {
                watch::heading(teach.stage()).to_string()
            });
        }
        Page::Script => script_page::TITLE,
        Page::OffScript => script_page::TITLE_OFF,
        Page::Path(kind) => path::title(*kind),
        Page::Last => last::TITLE,
        Page::Pictures => last::TITLE_PICTURES,
        Page::Use(_) => use_page::TITLE,
        Page::WheelLeft(_) => press::WHEEL_LEFT_TITLE,
        Page::VolumeOf => program_pick::VOLUME_TITLE,
        Page::Limits { .. } => limit_pick::TITLE,
        Page::Info(_) => info_page::TITLE,
        Page::Steps => steps::TITLE,
        Page::Connection(connection) => connection.name(),
        Page::Sub(sub) => sub.title(),
        Page::Project(_) => project_pick::PROJECT_TITLE,
        Page::Workflow => project_pick::WORKFLOW_TITLE,
        Page::App(does) => app_pick::question(*does),
        Page::Camera => app_pick::CAMERA.title,
    };
    words.to_string()
}

/// The id of the search field of the way.
fn field_id() -> Id {
    Id::NULL.with("way-search")
}

/// Steers the keyboard by the stops of the last frame. Arrows go to the stop
/// that lies that way; from the field, Down goes into the page, and Left and
/// Right stay with the text. Tab goes through the stops in order. Typing while
/// a stop has the keyboard moves it to the field. While the recording box of
/// "Press the keys now" has the keyboard, the arrows, Enter and the typing are
/// its keys, and only Tab steers. Returns true when Enter was pressed in the
/// field, which takes the result the way is on.
fn steer(ctx: &Context, field: Id, fresh: bool, keys_box: Option<Id>) -> bool {
    if let Some(id) = nav::take_pending(ctx) {
        ctx.memory_mut(|memory| memory.request_focus(id));
    }
    let stops = nav::last(ctx);
    let focus = ctx.memory(|memory| memory.focused());
    let recording = keys_box.is_some() && focus == keys_box;
    if recording {
        return steer_tab(ctx, &stops, focus);
    }
    let on_field = focus.is_none() || focus == Some(field);
    let typing = ctx.input(|input| {
        input
            .events
            .iter()
            .any(|event| matches!(event, Event::Text(text) if !text.trim().is_empty()))
    });
    // Typing goes to the search field, unless a text field of the page has the keyboard:
    // the name of the made button keeps what is typed in it. A space on its own is a
    // press of what has the keyboard, such as a switch.
    if !on_field && typing && !ctx.text_edit_focused() {
        ctx.memory_mut(|memory| memory.request_focus(field));
    }
    if fresh {
        return false;
    }
    let mut to = None;
    if on_field {
        if ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::ArrowDown)) {
            to = nav::nearest(&stops, field, Dir::Down).or_else(|| {
                stops
                    .iter()
                    .find(|stop| stop.id != field)
                    .map(|stop| stop.id)
            });
        }
    } else if let Some(from) = focus.filter(|_| !steps::alt_arrow_pressed(ctx)) {
        // Alt with an arrow moves a row of the steps list, and is not a step of the keyboard.
        for (key, dir) in [
            (Key::ArrowUp, Dir::Up),
            (Key::ArrowDown, Dir::Down),
            (Key::ArrowLeft, Dir::Left),
            (Key::ArrowRight, Dir::Right),
        ] {
            if ctx.input_mut(|input| input.consume_key(Modifiers::NONE, key)) {
                to = nav::nearest(&stops, from, dir).or(if dir == Dir::Up {
                    Some(field)
                } else {
                    None
                });
                break;
            }
        }
    }
    if ctx.input_mut(|input| input.consume_key(Modifiers::SHIFT, Key::Tab)) {
        to = nav::tab_to(&stops, focus, true);
    } else if nav::plain_key(ctx, Key::Tab) {
        to = nav::tab_to(&stops, focus, false);
    }
    if let Some(id) = to {
        nav::set_pending(ctx, id);
        ctx.request_repaint();
    }
    on_field && ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Enter))
}

/// Tab on its own goes through the stops in order, also while a box records keys.
pub(crate) fn steer_tab(ctx: &Context, stops: &[nav::Stop], focus: Option<Id>) -> bool {
    let to = if ctx.input_mut(|input| input.consume_key(Modifiers::SHIFT, Key::Tab)) {
        nav::tab_to(stops, focus, true)
    } else if nav::plain_key(ctx, Key::Tab) {
        nav::tab_to(stops, focus, false)
    } else {
        None
    };
    if let Some(id) = to {
        nav::set_pending(ctx, id);
        ctx.request_repaint();
    }
    false
}

/// Paints the sheet, its left column and its page; returns the page's step, or
/// the step of Back and the X. Back and the X come after the page, so that the
/// keyboard reaches them after the page's stops.
fn paint(
    ui: &mut Ui,
    sheet: Rect,
    way: &mut Way,
    programs: &mut Programs,
    levels: Option<&mut Levels>,
    compact: bool,
    enter: bool,
) -> Step {
    // A screen reader names the sheet by the question it shows.
    let name = question(way);
    ui.interact(sheet, Id::NULL.with("way-sheet-name"), Sense::hover())
        .widget_info(|| WidgetInfo::labeled(Role::Dialog, true, name.clone()));
    let painter = ui.painter().clone();
    painter.rect_filled(sheet, egui::CornerRadius::same(CORNER as u8), PANEL);
    let hero_width = if compact { COMPACT_WIDTH } else { HERO_WIDTH };
    let hero = Rect::from_min_size(sheet.min, vec2(hero_width, sheet.height()));
    painter.rect_filled(
        hero,
        egui::CornerRadius {
            nw: CORNER as u8,
            sw: CORNER as u8,
            ne: 0,
            se: 0,
        },
        HERO_FACE,
    );
    // The info tile page has its own left side: the tile as it will show, and its sentence.
    let (try_top, hero_step) = if matches!(way.page(), Page::Info(_)) {
        (None, info_hero::paint(ui, hero, way))
    } else if let Page::Connection(connection) = *way.page() {
        connection_page::paint_hero(ui, hero, connection);
        (None, Step::Stay)
    } else if let Page::Sub(sub) = *way.page() {
        connection_page::paint_hero(ui, hero, sub.connection());
        (None, Step::Stay)
    } else if matches!(way.page(), Page::Limits { .. }) {
        limit_pick::paint_hero(ui, hero, way);
        paint_dots(ui.painter(), hero, way.step());
        (None, Step::Stay)
    } else if matches!(way.page(), Page::Project(_) | Page::Workflow) {
        let page = way.page().clone();
        project_pick::paint_hero(ui, hero, &page, way);
        (None, Step::Stay)
    } else {
        (
            paint_hero(ui, hero, way, programs, compact, levels),
            Step::Stay,
        )
    };
    let ask = Rect::from_min_max(
        pos2(hero.right() + ASK_LEFT, sheet.top() + ASK_TOP),
        pos2(sheet.right() - ASK_RIGHT, sheet.bottom() - ASK_BOTTOM),
    );
    let foot = Rect::from_min_max(pos2(ask.left(), ask.bottom() - FOOT_HEIGHT), ask.max);
    // The lists take their room round them: the body ends above that room, so the Back line stays clear.
    let body = Rect::from_min_max(ask.min, pos2(ask.right(), foot.top() - 8.0 - parts::ROOM));
    let (offset, alpha) = slide(ui, way);
    // The last two pages take the whole of the right column: their title is above the list.
    let whole = matches!(
        way.page(),
        Page::Last
            | Page::Pictures
            | Page::Keys { .. }
            | Page::WheelLeft(_)
            | Page::Sound
            | Page::Mic
            | Page::Speaker(_)
            | Page::Media
            | Page::Sub(_)
            | Page::Pc
            | Page::ProgramOf(_)
            | Page::VolumeOf
            | Page::Limits { .. }
            | Page::Info(_)
            | Page::Connection(_)
            | Page::Project(_)
            | Page::Workflow
            | Page::App(_)
            | Page::Camera
            | Page::Steps
            | Page::Teach
            | Page::Script
            | Page::OffScript
            | Page::Path(_)
    );
    let room = if whole { ask } else { body };
    let mut page = ui.new_child(egui::UiBuilder::new().max_rect(room.translate(vec2(offset, 0.0))));
    page.multiply_opacity(alpha);
    // The connection's arrow is Back: it is the page's own, so the foot has none there.
    let mut back_pressed = false;
    let mut step = match way.page().clone() {
        Page::Open => open::show(&mut page, body, way, programs, enter),
        Page::Last => last::show(&mut page, ask, foot, way, programs),
        // A long list: it ends above Back.
        Page::ProgramOf(_) | Page::VolumeOf => {
            program_pick::show(&mut page, body, way, programs, enter)
        }
        Page::Use(pick) => use_page::show(&mut page, ask, foot, way, &pick),
        Page::Pictures => pictures::show(&mut page, ask, foot, way, enter),
        Page::Keys { .. } | Page::WheelLeft(_) => {
            press::show(&mut page, ask, foot, way, programs.list())
        }
        Page::Teach => teach::show(&mut page, ask, foot, way, programs),
        Page::Script | Page::OffScript => script_page::show(&mut page, ask, foot, way),
        Page::Path(kind) => path::show(&mut page, ask, way, kind),
        Page::Sound | Page::Mic | Page::Speaker(_) | Page::Media => {
            sound::show(&mut page, ask, foot, way, compact)
        }
        Page::Pc => pc::show(&mut page, ask, foot, compact, way.change.as_ref()),
        Page::Limits { .. } => limit_pick::show(&mut page, ask, foot, way),
        Page::Info(_) => info_page::show(&mut page, ask, foot, way),
        Page::Steps => steps::show(&mut page, ask, foot, way),
        Page::Connection(connection) => {
            let press = connection_page::show(&mut page, ask, way, connection);
            back_pressed = press.back;
            press.step
        }
        Page::Sub(sub) => {
            let press = connection_page::show_sub(&mut page, ask, way, sub);
            back_pressed = press.back;
            press.step
        }
        Page::Project(kind) => project_pick::show_project(&mut page, ask, foot, way, kind),
        Page::Workflow => {
            let (step, back) = project_pick::show_workflow(&mut page, ask, foot, way);
            back_pressed = back;
            step
        }
        Page::App(does) => app_pick::show(&mut page, ask, foot, way, does),
        Page::Camera => app_pick::show(&mut page, ask, foot, way, deck_host::apps::Does::Source),
        // The first page has no Back, so its list takes the room the foot would keep.
        _ => {
            let first = if way.depth() > 1 { body } else { ask };
            what::show(&mut page, first, way, programs, compact, enter)
        }
    };
    if step == Step::Stay {
        step = hero_step;
    }
    if back_pressed {
        step = back_or_store(way);
    }
    if way.depth() > 1 && !matches!(way.page(), Page::Connection(_) | Page::Sub(_)) {
        let back = Rect::from_min_size(foot.left_top(), vec2(120.0, FOOT_BUTTON));
        if parts::button(
            ui,
            back,
            Id::NULL.with("way-back"),
            "Back",
            Some("arrow-left"),
        ) {
            step = back_or_store(way);
        }
    }
    // "Try it" comes after Back and before the X, the order the keyboard goes in.
    if let Some(top) = try_top {
        let tried = hero::try_area(ui, hero, top, way);
        hero::run_rows(ui, hero, top, way);
        if step == Step::Stay {
            step = tried;
        }
    }
    let row = Rect::from_min_max(
        pos2(hero.right() + ASK_LEFT, sheet.top() + CLOSE_TOP),
        pos2(
            sheet.right() - CLOSE_RIGHT,
            sheet.top() + CLOSE_TOP + FOOT_BUTTON,
        ),
    );
    let close = Id::NULL.with("way-close");
    nav::register(ui.ctx(), close, close_rect(row));
    if overlay::close_button(ui, row, close) && step == Step::Stay {
        step = Step::Closed;
    }
    step
}

/// The place of the X: a square at the top right of the row.
fn close_rect(row: Rect) -> Rect {
    Rect::from_min_size(
        pos2(row.right() - 46.0, row.top()),
        vec2(46.0, row.height()),
    )
}

/// Where the page is drawn now: sideways, and how far it has faded in. A page
/// slides in from the side it came from and fades in over 240ms; reduced motion
/// jumps to the end.
fn slide(ui: &Ui, way: &Way) -> (f32, f32) {
    let id = Id::NULL.with("way-page");
    let now = ui.input(|input| input.time);
    let depth = way.depth();
    let shown = ui.ctx().data(|data| data.get_temp::<(usize, f64)>(id));
    let since = match shown {
        Some((shown_depth, since)) if shown_depth == depth => since,
        _ => {
            ui.ctx().data_mut(|data| data.insert_temp(id, (depth, now)));
            now
        }
    };
    if motion::reduced() {
        return (0.0, 1.0);
    }
    let t = ((now - since) as f32 / SLIDE_SECS).clamp(0.0, 1.0);
    if t < 1.0 {
        ui.ctx().request_repaint();
    }
    let eased = motion::EASE.at(t);
    let from = if way.backwards { -SLIDE } else { SLIDE };
    (from * (1.0 - eased), eased)
}

/// The height of a tile's drawing against its width: a 4 by 2 tile is 268 high for 548 wide.
const TILE_SHAPE: f32 = 0.49;

/// The left column: the button as it is made so far (a dashed place until a
/// choice is made), its sentence, and the three dots. Returns the top of "Try it"
/// when the page has one: it is drawn after Back, by `paint`.
fn paint_hero(
    ui: &mut Ui,
    hero: Rect,
    way: &mut Way,
    programs: &mut Programs,
    compact: bool,
    levels: Option<&mut Levels>,
) -> Option<f32> {
    // A made info tile on its name page: the tile as it will show, and what it shows. Nothing to try.
    if let Some(made) = way
        .made
        .as_ref()
        .filter(|made| made.form.kind == MacroKind::Info)
        && let Some(spec) = made.form.info.clone()
    {
        let name = made.form.label.clone();
        info_hero::draw_made(ui, hero, &name, &spec, way.info_look.shown());
        return None;
    }
    let painter = ui.painter().clone();
    // A list of an app's targets shows the button as what is chosen there makes it.
    let listed = match way.page() {
        Page::App(does) => app_pick::button_of(*does, &way.apps),
        Page::Camera => app_pick::button_of(deck_host::apps::Does::Source, &way.apps),
        _ => None,
    }
    .map(|form| super::Made::new(Choice::App, form));
    // On "How do you want to use it?" of a change, the level chosen is shown (read only), not the stored button.
    let shown = listed
        .or_else(|| hero_control::on_use_page(way.page(), way.made.as_ref(), way.change.as_ref()));
    let on_use = matches!(way.page(), Page::Use(_));
    // A wheel, a slider and one of a few are the same control on the hero: as wide as the column.
    let level = shown
        .as_ref()
        .is_some_and(|made| matches!(made.choice, Choice::Level | Choice::Few));
    let few = shown
        .as_ref()
        .is_some_and(|made| made.choice == Choice::Few);
    // A Music or AI limits tile is drawn as the tile is, shorter than a key: no picture, no try.
    let media = shown.as_ref().is_some_and(|made| {
        matches!(
            made.form.kind,
            MacroKind::Music | MacroKind::Limits | MacroKind::Timer
        )
    });
    // A timer tile is a square, as a key of one tile is.
    let timer = shown
        .as_ref()
        .is_some_and(|made| made.form.kind == MacroKind::Timer);
    // An app button that is not an ordinary key is drawn as its tile is.
    let app = shown.as_ref().and_then(|made| {
        let spec = made.form.app.as_ref()?;
        let kind = app_tile::kind_of(spec, None)
            .filter(|kind| *kind != app_tile::Kind::Scenes || spec.targets.len() > 1)?;
        Some((kind, made.clone()))
    });
    let side = if few && compact {
        FEW_SIDE_COMPACT
    } else {
        HERO_SIDE
    };
    let size = match (level, compact) {
        _ if app
            .as_ref()
            .is_some_and(|(kind, _)| *kind == app_tile::Kind::Game) =>
        {
            let width = hero.width() - 2.0 * HERO_SIDE;
            vec2(width, width * app_tile::GAME_SHAPE)
        }
        _ if app
            .as_ref()
            .is_some_and(|(kind, _)| *kind == app_tile::Kind::Voice) =>
        {
            let width = hero.width() - 2.0 * HERO_SIDE;
            vec2(width, width * app_tile::VOICE_SHAPE)
        }
        _ if app.is_some() && !compact => vec2(hero.width() - 2.0 * HERO_SIDE, LEVEL_HEIGHT),
        // In a short window the scenes' names need the column's width.
        _ if app.is_some() => vec2(hero.width() - 24.0, COMPACT_LEVEL_HEIGHT),
        _ if timer => {
            let side = if compact { COMPACT_KEY.y } else { HERO_KEY.y };
            vec2(side, side)
        }
        _ if media => {
            let width = hero.width() - 2.0 * HERO_SIDE;
            vec2(width, width * TILE_SHAPE)
        }
        // A wheel or a slider is as wide as the column of the sentence.
        (true, false) => vec2(hero.width() - 2.0 * HERO_SIDE, LEVEL_HEIGHT),
        (true, true) => vec2(hero.width() - 2.0 * side, COMPACT_LEVEL_HEIGHT),
        (false, true) => COMPACT_KEY,
        (false, false) => HERO_KEY,
    };
    // A mic button on its last page shows both its looks, side by side.
    let looks = way.page() == &Page::Last
        && shown
            .as_ref()
            .is_some_and(|made| matches!(made.choice, Choice::Mic | Choice::Talk));
    let size = if looks {
        vec2(hero.width() - 2.0 * HERO_SIDE, MIC_LOOKS_HEIGHT)
    } else {
        size
    };
    let key = Rect::from_center_size(
        pos2(hero.center().x, hero.top() + HERO_TOP + size.y / 2.0),
        size,
    );
    way.level_says = None;
    let mut control_drawn = false;
    if let Some(levels) = levels {
        // The control of a button not stored yet is read and set while this page shows it.
        let change = way.change.clone();
        let control = shown
            .as_ref()
            .and_then(|made| hero_control::preview_of(made, change.as_ref()));
        levels.preview(control);
        let few = shown
            .as_ref()
            .and_then(|made| hero_few::preview_of(made, change.as_ref()));
        levels.preview_few(few);
        if let Some(made) = shown.clone().filter(|made| made.choice == Choice::Few)
            && !way.flying
        {
            hero_few::show(ui, key, &made, change.as_ref(), !on_use, levels);
            control_drawn = true;
        }
        if let Some(made) = shown.clone().filter(|made| made.choice == Choice::Level)
            && !way.flying
        {
            way.level_says = Some(hero_control::show(
                ui,
                key,
                &made,
                change.as_ref(),
                !on_use,
                levels,
            ));
            control_drawn = true;
        }
    }
    let pieces = match shown.as_ref().filter(|_| !on_use) {
        // The made button is drawn as it is, with its own sentence.
        Some(made) => {
            // A button that is flying has left its place: the place stays empty.
            if !way.flying && media {
                deck_media::face_of(
                    &painter,
                    key,
                    made.form.kind,
                    made.form.limits.as_deref(),
                    false,
                );
            } else if !way.flying
                && let Some((kind, made)) = app.as_ref()
                && let Some(spec) = made.form.app.as_ref()
            {
                // Where it is drawn is kept: a button that is added flies from here.
                ui.ctx()
                    .data_mut(|data| data.insert_temp(crate::buttons::flight::hero_id(), key));
                let (picture, colour) = shown_form(&made.form);
                app_tile::Face::new(
                    *kind,
                    &made.form.label,
                    picture,
                    tint_of(&colour),
                    spec,
                    None,
                    // The Voice tile counts its channel's time here too.
                    crate::device_model::now_unix_ms(),
                    &way.apps.art,
                )
                .with_voice(super::app_pick::voice_now(), false)
                .paint(&painter, key, false);
            } else if !way.flying && looks {
                hero::mic_looks(ui, key, made);
            } else if !way.flying && !matches!(made.choice, Choice::Level | Choice::Few) {
                // The logo it will take, or, while a stored one is changed, the one it has.
                let logo = match way.change.as_ref() {
                    None => logos::of_made(ui.ctx(), programs, made)
                        .map(|(got, colour)| (got.texture.id(), colour.then_some(got.logo.colour))),
                    Some(_) => made
                        .form
                        .site_icon
                        .as_deref()
                        .filter(|_| made.form.icon.is_empty())
                        .and_then(|hash| programs.logos.of_hash(hash))
                        .map(|texture| (texture.id(), None)),
                };
                hero::hero_key(ui, key, made, logo);
            }
            if made.choice == Choice::Talk {
                let one = way.talk_one || made.form.of.is_some();
                sentence::talk_said(&made.form, programs.list(), one)
            } else {
                sentence::sentence(&made.form, made.choice, programs.list(), None)
            }
        }
        None => {
            if !control_drawn {
                // The group of the page is said by its picture.
                let picture = match way.page() {
                    Page::Mic => "microphone",
                    Page::Sound | Page::Speaker(_) => "speaker-high",
                    Page::Media => "music-notes",
                    Page::Open => "rocket-launch",
                    _ => "plus",
                };
                paint_blank(&painter, key, picture);
            }
            // Once the keys are recorded, the sentence names them: no gap is left.
            match way.page() {
                Page::Keys { only, then } if way.keys.recorded() && *then != Some(Then::Wheel) => {
                    let only = only
                        .as_ref()
                        .map(|only| sentence::named_program(&only.to, programs.list()));
                    sentence::recorded_keys(way.keys.keys(), only.as_deref())
                }
                // A script typed on its page is named in the sentence as it is typed.
                Page::Script if !way.script.trim().is_empty() => sentence::script_said(),
                _ => sentence::unfinished(way.page()),
            }
        }
    };
    let say_top = key.bottom() + SAY_GAP;
    let width = hero.width() - 2.0 * HERO_SIDE;
    let lines = say_lines(&painter, pos2(hero.center().x, say_top), width, &pieces);
    // A screen reader reads the sentence as one line of words.
    let said = Rect::from_min_size(
        pos2(hero.left() + HERO_SIDE, say_top),
        vec2(width, lines as f32 * SAY_LINE),
    );
    let words = sentence::plain(&pieces);
    ui.interact(said, Id::NULL.with("way-said"), egui::Sense::hover())
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, words.clone()));
    // The step dots give way to the rows of a try, which reach down to them in a short window.
    if way.run_rows.is_empty() {
        paint_dots(&painter, hero, way.step());
    }
    // A level has no "Try it": its control on this page turns the PC at once.
    // An app button runs through its program's link, never from here.
    let app = shown
        .as_ref()
        .is_some_and(|made| made.form.kind == MacroKind::App);
    // A hold-to-talk tile is held, not tried.
    let talk = shown
        .as_ref()
        .is_some_and(|made| made.choice == Choice::Talk);
    (way.made.is_some() && !level && !media && !app && !talk && way.page() == &Page::Last)
        .then_some(say_top + lines as f32 * SAY_LINE + TRY_GAP)
}

/// One piece of the sentence's lines: words in a colour and a weight, or a dashed gap.
enum Part {
    Words(String, Color32, egui::FontId),
    Gap,
}

/// The font of a piece of the sentence: a name is medium, the rest regular.
fn piece_font(piece: &Piece, size: f32) -> egui::FontId {
    match piece {
        Piece::Strong(_) => fonts::medium(size),
        Piece::Plain(_) | Piece::Gap => fonts::text(size),
    }
}

/// The sentence in lines centred on `top_centre`, `width` wide, at the page's size.
/// Returns how many lines it takes.
fn say_lines(painter: &egui::Painter, top_centre: Pos2, width: f32, pieces: &[Piece]) -> usize {
    say_block(
        painter,
        top_centre,
        width,
        pieces,
        &Say {
            size: SAY_SIZE,
            line: SAY_LINE,
            centred: true,
            paint: true,
        },
    )
}

/// How a sentence is set: its size, its line, whether its lines are centred
/// (else they start at the left), and whether it is drawn or only measured.
pub struct Say {
    pub size: f32,
    pub line: f32,
    pub centred: bool,
    pub paint: bool,
}

/// The number of lines `pieces` takes in `width`, without drawing anything. Used
/// where a box must be as high as its sentence before the sentence is drawn.
pub fn say_height_lines(painter: &egui::Painter, width: f32, pieces: &[Piece], say: &Say) -> usize {
    say_block(
        painter,
        Pos2::ZERO,
        width,
        pieces,
        &Say {
            paint: false,
            ..*say
        },
    )
}

/// The sentence in lines from `anchor` (the centre of the top line, or its
/// left end), `width` wide, set as `say` says. Words break a line where the next
/// word does not fit; a gap that does not fit on
/// the line with the words before it goes on a line of its own. A name is medium
/// weight and in the text colour, the rest soft and regular. Returns how many
/// lines it takes.
pub fn say_block(
    painter: &egui::Painter,
    anchor: Pos2,
    width: f32,
    pieces: &[Piece],
    say: &Say,
) -> usize {
    let size = say.size;
    let line_height = say.line;
    let mut lines: Vec<Vec<(Part, f32)>> = vec![Vec::new()];
    let mut used = 0.0;
    for piece in pieces {
        match piece {
            Piece::Plain(words) | Piece::Strong(words) => {
                let strong = matches!(piece, Piece::Strong(_));
                let colour = if strong { TEXT } else { SOFT };
                let font = piece_font(piece, size);
                // Each word keeps the space after it, so the line can be drawn word by word.
                for token in words.split_inclusive(' ') {
                    let whole = painter
                        .layout_no_wrap(token.to_owned(), font.clone(), colour)
                        .size()
                        .x;
                    let visible = token.trim_end().to_owned();
                    let fits = painter
                        .layout_no_wrap(visible, font.clone(), colour)
                        .size()
                        .x;
                    if used > 0.0 && used + fits > width {
                        lines.push(Vec::new());
                        used = 0.0;
                    }
                    lines
                        .last_mut()
                        .expect("a line")
                        .push((Part::Words(token.to_owned(), colour, font.clone()), whole));
                    used += whole;
                }
            }
            Piece::Gap => {
                if used > 0.0 && used + GAP_WIDTH > width {
                    lines.push(Vec::new());
                    used = 0.0;
                }
                lines
                    .last_mut()
                    .expect("a line")
                    .push((Part::Gap, GAP_WIDTH));
                used += GAP_WIDTH;
            }
        }
    }
    if !say.paint {
        return lines.len();
    }
    for (row, line) in lines.iter().enumerate() {
        let total: f32 = line.iter().map(|(_, w)| w).sum();
        let y = anchor.y + row as f32 * line_height;
        let mut x = if say.centred {
            anchor.x - total / 2.0
        } else {
            anchor.x
        };
        for (part, w) in line {
            match part {
                Part::Words(words, colour, font) => {
                    let galley = painter.layout_no_wrap(words.clone(), font.clone(), *colour);
                    painter.galley(pos2(x, y), galley, *colour);
                }
                Part::Gap => {
                    let at = y + line_height * 0.64;
                    painter.extend(egui::Shape::dashed_line(
                        &[pos2(x, at), pos2(x + w, at)],
                        Stroke::new(2.0, GAP_UNDERLINE),
                        6.0,
                        4.0,
                    ));
                }
            }
            x += w;
        }
    }
    lines.len()
}

/// The place of a button not made yet: a dashed outline
/// inside the face (106px high; the 6px side of a button is not drawn for a blank),
/// a plus where a button's picture stands, and "Your button" where its name stands.
fn paint_blank(painter: &egui::Painter, key: Rect, picture: &str) {
    let face = Rect::from_min_size(key.min, vec2(key.width(), BLANK_FACE));
    // The stroke is 2px wide and lies inside the face.
    let mut points = rounded_points(face.shrink(1.0), KEY_CORNER);
    points.push(points[0]);
    painter.extend(egui::Shape::dashed_line(
        &points,
        Stroke::new(2.0, GAP_UNDERLINE),
        8.0,
        6.0,
    ));
    key::picture(
        painter,
        key.min + vec2(BLANK_PLUS, BLANK_PLUS),
        picture,
        34.0,
        SOFT,
    );
    painter.text(
        pos2(key.left() + BLANK_SIDE, face.bottom() - BLANK_BOTTOM),
        egui::Align2::LEFT_BOTTOM,
        "Your button",
        fonts::medium(15.5),
        SOFT,
    );
}

/// The outline of a rounded rectangle as points, clockwise from the top left.
pub(super) fn rounded_points(rect: Rect, radius: f32) -> Vec<Pos2> {
    let corners = [
        (rect.left() + radius, rect.top() + radius, PI),
        (rect.right() - radius, rect.top() + radius, PI + FRAC_PI_2),
        (rect.right() - radius, rect.bottom() - radius, 0.0),
        (rect.left() + radius, rect.bottom() - radius, FRAC_PI_2),
    ];
    let mut points = Vec::new();
    for (cx, cy, start) in corners {
        for step in 0..=8 {
            let angle = start + FRAC_PI_2 * step as f32 / 8.0;
            points.push(pos2(cx + radius * angle.cos(), cy + radius * angle.sin()));
        }
    }
    points
}

/// Three dots: the steps before the page shown are blue, the page shown is a long one.
/// `shown` is the step of the page, 1 to 3.
fn paint_dots(painter: &egui::Painter, hero: Rect, shown: usize) {
    let total = 3;
    let shown = shown.clamp(1, total);
    let width: f32 = (0..total)
        .map(|index| if index + 1 == shown { DOT_ON } else { DOT })
        .sum::<f32>()
        + DOT_GAP * (total - 1) as f32;
    let mut at = pos2(
        hero.center().x - width / 2.0,
        hero.bottom() - HERO_SIDE - DOT,
    );
    for index in 0..total {
        let on = index + 1 == shown;
        let past = index + 1 < shown;
        let w = if on { DOT_ON } else { DOT };
        let fill = if on || past { STEP_BLUE } else { STEP_DOT };
        painter.rect_filled(
            Rect::from_min_size(at, vec2(w, DOT)),
            egui::CornerRadius::same((DOT / 2.0) as u8),
            fill,
        );
        at.x += w + DOT_GAP;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A name of the sentence is medium weight, the rest of it regular.
    #[test]
    fn a_name_in_the_sentence_is_medium_and_the_words_around_it_are_regular() {
        assert_eq!(
            piece_font(&Piece::Strong("Discord".into()), SAY_SIZE),
            fonts::medium(SAY_SIZE)
        );
        assert_eq!(
            piece_font(&Piece::Plain("When you press it, ".into()), SAY_SIZE),
            fonts::text(SAY_SIZE)
        );
        assert_eq!(piece_font(&Piece::Gap, SAY_SIZE), fonts::text(SAY_SIZE));
    }
}
