//! The script pages of the way: "What should it run?" for a button, and "What
//! should it run to turn it off?" for one that another script turns off. The
//! editor is the column's (`edit_script::editor`); "Larger" fills the page with
//! it, and a chosen file fills it with the file's text. What is made of the text
//! is `script`'s.

use eframe::egui::{self, Id, Rect, Ui, pos2, vec2};

use super::parts::{self, ROOM};
use super::sheet::{Find, Step};
use super::{Page, Way, nav, script};
use crate::buttons::edit_model::{interpreter_name, looks_like};
use crate::buttons::edit_parts::place;
use crate::buttons::edit_script;
use crate::look::colors::{BLUE as BLUE_TINT, GREEN as GREEN_TINT, SOFT, TEXT};
use crate::look::fonts;
use crate::look::key::{self, Button, Width};

pub const TITLE: &str = "What should it run?";
pub const TITLE_OFF: &str = "What should it run to turn it off?";
const SUB: &str = "Write it here, or choose a file you have. Only use scripts you trust.";
const SHORT_LINE: &str = "Shell, Python and others. DrawerDeck sees which one it is.";
const USE_WORDS: &str = "Use this script";
const FILE_WORDS: &str = "Choose a file instead";
const LARGE_WORDS: &str = "Larger";
const DONE_WORDS: &str = "Done";
const LARGE_TITLE: &str = "Script";
const SUB_SIZE: f32 = 16.0;
const SUB_GAP: f32 = 6.0;
const GAP: f32 = 12.0;
/// The editor of the page: 190px high, 15px text on 24px lines; the room round it.
const EDITOR_HEIGHT: f32 = 190.0;
const EDITOR_SIZE: f32 = 15.0;
const EDITOR_LINE: f32 = 24.0;
const EDITOR_GAP: f32 = 16.0;
/// From the line under the title to the editor: the line is taller than its own text.
const SUB_EDITOR_GAP: f32 = 21.0;
const KIND_GAP: f32 = 12.0;
const ROW_HEIGHT: f32 = 44.0;
const LINE_HEIGHT: f32 = 20.0;
const LINE_SIZE: f32 = 15.0;
const LARGE_WIDTH: f32 = 80.0;
const DONE_WIDTH: f32 = 120.0;
const LARGE_TITLE_SIZE: f32 = 26.0;
const LARGE_LINE: f32 = 24.0;
const SALT: &str = "way-script";
const SALT_LARGE: &str = "way-script-large";

/// The editor of the page, and the one of "Larger".
pub fn editor_id() -> Id {
    Id::NULL.with(SALT)
}

pub fn large_id() -> Id {
    Id::NULL.with(SALT_LARGE)
}

/// The id of the "Larger" button: the arrows and Tab find it by this id.
pub fn larger_id() -> Id {
    Id::NULL.with("way-script-larger")
}

/// Shows a script page in `ask`, with its foot at `foot`. "Larger" takes the
/// whole page while it is open.
pub fn show(ui: &mut Ui, ask: Rect, foot: Rect, way: &mut Way) -> Step {
    if way.script_large {
        large(ui, ask, foot, way)
    } else {
        editor_page(ui, ask, foot, way)
    }
}

/// Whether the page is of the script that turns the button off.
fn for_off(way: &Way) -> bool {
    way.page() == &Page::OffScript
}

/// The script the page is editing.
fn edited(way: &mut Way) -> &mut String {
    if for_off(way) {
        &mut way.off_script
    } else {
        &mut way.script
    }
}

/// The editor page: the title, a line, the editor, "Choose a file instead" and
/// "Larger", the line that says which kind the script is, and "Use this script".
fn editor_page(ui: &mut Ui, ask: Rect, foot: Rect, way: &mut Way) -> Step {
    let painter = ui.painter().clone();
    let title = if for_off(way) { TITLE_OFF } else { TITLE };
    let title_height = parts::title(ui, ask, title);
    let sub = painter.layout(SUB.to_owned(), fonts::text(SUB_SIZE), SOFT, ask.width());
    let sub_top = ask.top() + title_height + SUB_GAP;
    let sub_bottom = sub_top + sub.size().y;
    painter.galley(pos2(ask.left(), sub_top), sub, SOFT);
    // The editor is 190px high, with the row and the kind line under it.
    let editor_at = Rect::from_min_size(
        pos2(ask.left(), sub_bottom + SUB_EDITOR_GAP),
        vec2(ask.width(), EDITOR_HEIGHT),
    );
    let row_at = Rect::from_min_size(
        pos2(ask.left(), editor_at.bottom() + EDITOR_GAP),
        vec2(ask.width(), ROW_HEIGHT),
    );
    let kind_at = Rect::from_min_size(
        pos2(ask.left(), row_at.bottom() + KIND_GAP),
        vec2(ask.width(), LINE_HEIGHT),
    );
    let mut step = Step::Stay;
    let response = edit_script::editor(
        &mut place(ui, editor_at),
        edited(way),
        EDITOR_SIZE,
        EDITOR_LINE,
        SALT,
    );
    nav::register(ui.ctx(), editor_id(), editor_at);
    if std::mem::take(&mut way.focus_script) {
        response.request_focus();
    }
    // "Choose a file instead" at the left of the row, "Larger" at its right.
    let choose_at = Rect::from_min_size(
        row_at.left_top(),
        vec2(row_at.width() - LARGE_WIDTH - GAP, ROW_HEIGHT),
    );
    let choose_id = Id::NULL.with("way-script-file");
    if parts::button(ui, choose_at, choose_id, FILE_WORDS, Some("folder")) {
        step = Step::Find(Find::Script);
    }
    let large_at = Rect::from_min_size(
        pos2(row_at.right() - LARGE_WIDTH, row_at.top()),
        vec2(LARGE_WIDTH, ROW_HEIGHT),
    );
    nav::register(ui.ctx(), larger_id(), large_at);
    let larger = Button {
        words: Some(LARGE_WORDS),
        width: Width::Exact(LARGE_WIDTH, ROW_HEIGHT),
        ..Button::new(larger_id(), LARGE_WORDS)
    };
    if key::button(&mut place(ui, large_at), &larger).acted && step == Step::Stay {
        way.script_large = true;
        way.focus_script = true;
    }
    let written = edited(way);
    let line = if written.trim().is_empty() {
        SHORT_LINE.to_string()
    } else {
        format!(
            "Looks like {}. DrawerDeck sees which one it is.",
            interpreter_name(looks_like(written))
        )
    };
    painter.text(
        kind_at.left_center(),
        egui::Align2::LEFT_CENTER,
        line,
        fonts::text(LINE_SIZE),
        SOFT,
    );
    let usable = !edited(way).trim().is_empty();
    if use_button(ui, foot, usable) && step == Step::Stay {
        step = if for_off(way) {
            Step::OffScript(way.off_script.clone())
        } else {
            match script::made(&way.script) {
                Some((choice, form)) => Step::Take(choice, form),
                None => Step::Stay,
            }
        };
    }
    step
}

/// "Use this script" at the right of the foot: lit when there is text to run.
fn use_button(ui: &mut Ui, foot: Rect, usable: bool) -> bool {
    let id = Id::NULL.with("way-script-use");
    let width = 2.0 * 16.0 + 20.0 + 8.0 + text_width(ui, USE_WORDS);
    let at = Rect::from_min_size(
        pos2(foot.right() - width, foot.top()),
        vec2(width, ROW_HEIGHT),
    );
    nav::register(ui.ctx(), id, at);
    let button = Button {
        picture: Some("check"),
        lit: true,
        tint: GREEN_TINT,
        enabled: usable,
        width: Width::Exact(width, ROW_HEIGHT),
        ..Button::new(id, USE_WORDS)
    };
    key::button(&mut place(ui, at), &button).acted
}

/// The width of `words` in the medium weight of a button.
fn text_width(ui: &Ui, words: &str) -> f32 {
    ui.painter()
        .layout_no_wrap(words.to_owned(), fonts::medium(15.0), TEXT)
        .size()
        .x
}

/// "Larger": the editor fills the page, with its title and "Done" above it. Done
/// and Esc go back to the editor of the page.
fn large(ui: &mut Ui, ask: Rect, foot: Rect, way: &mut Way) -> Step {
    let painter = ui.painter().clone();
    let top = Rect::from_min_size(ask.min, vec2(ask.width(), ROW_HEIGHT));
    painter.text(
        pos2(top.left(), top.center().y),
        egui::Align2::LEFT_CENTER,
        LARGE_TITLE,
        fonts::medium(LARGE_TITLE_SIZE),
        TEXT,
    );
    let done_at = Rect::from_min_size(
        pos2(top.right() - DONE_WIDTH, top.top()),
        vec2(DONE_WIDTH, ROW_HEIGHT),
    );
    let done_id = Id::NULL.with("way-script-done");
    nav::register(ui.ctx(), done_id, done_at);
    let done = Button {
        words: Some(DONE_WORDS),
        lit: true,
        tint: BLUE_TINT,
        width: Width::Exact(DONE_WIDTH, ROW_HEIGHT),
        ..Button::new(done_id, DONE_WORDS)
    };
    if key::button(&mut place(ui, done_at), &done).acted {
        way.script_large = false;
        way.focus_script = true;
    }
    let line_at = Rect::from_min_max(
        pos2(ask.left(), foot.top() - 8.0 - ROOM - LINE_HEIGHT),
        pos2(ask.right(), foot.top() - 8.0 - ROOM),
    );
    let editor_at = Rect::from_min_max(
        pos2(ask.left(), top.bottom() + GAP),
        pos2(ask.right(), line_at.top() - GAP),
    );
    let response = edit_script::editor(
        &mut place(ui, editor_at),
        edited(way),
        edit_script::SMALL_SIZE + 2.0,
        LARGE_LINE,
        SALT_LARGE,
    );
    nav::register(ui.ctx(), large_id(), editor_at);
    if std::mem::take(&mut way.focus_script) {
        response.request_focus();
    }
    let written = edited(way);
    painter.text(
        line_at.left_center(),
        egui::Align2::LEFT_CENTER,
        if written.trim().is_empty() {
            SHORT_LINE.to_string()
        } else {
            format!("Looks like {}.", interpreter_name(looks_like(written)))
        },
        fonts::text(LINE_SIZE),
        SOFT,
    );
    Step::Stay
}
