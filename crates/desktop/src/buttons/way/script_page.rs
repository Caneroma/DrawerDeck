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
use crate::look::colors::{
    AMBER, BLUE as BLUE_TINT, GREEN as GREEN_TINT, SLATE as SLATE_TINT, SOFT, TEXT,
};
use crate::look::fonts;
use crate::look::key::{self, Button, Width};
use crate::look::list;
use deck_host::macros::script::{Interpreter, available_interpreters};

pub const TITLE: &str = "What should it run?";
pub const TITLE_OFF: &str = "What should it run to turn it off?";
const SUB: &str = "Only use scripts you trust.";
const SUB_OFF: &str = "Write it here, or choose a file you have. Only use scripts you trust.";
const SHORT_LINE: &str = "Shell, Python and others. DrawerDeck sees which one it is.";
const USE_WORDS: &str = "Use this script";
const FILE_WORDS: &str = "Choose a file instead";
const LARGE_WORDS: &str = "Larger";
const DONE_WORDS: &str = "Done";
const SHORT_EMPTY: &str = "DrawerDeck sees which one it is.";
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
/// The box that says which kind the script is: its height, ground and ball.
const BOX_HEIGHT: f32 = 68.0;
const BOX_GROUND: egui::Color32 = egui::Color32::from_rgb(0x1B, 0x27, 0x40);
const BALL: f32 = 40.0;
const CHANGE_WIDTH: f32 = 90.0;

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

/// The editor page: the title, a line, the editor, which kind the script is, and "Use this
/// script". The script for off has "Choose a file instead" under its editor; a button's own
/// does not: a file is linked there, not copied.
fn editor_page(ui: &mut Ui, ask: Rect, foot: Rect, way: &mut Way) -> Step {
    let painter = ui.painter().clone();
    let title = if for_off(way) { TITLE_OFF } else { TITLE };
    let title_height = parts::title(ui, ask, title);
    let words = if for_off(way) { SUB_OFF } else { SUB };
    let sub = painter.layout(words.to_owned(), fonts::text(SUB_SIZE), SOFT, ask.width());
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
    let usable = if for_off(way) {
        off_rows(ui, way, row_at, kind_at, &mut step);
        !way.off_script.trim().is_empty()
    } else {
        let at = Rect::from_min_size(row_at.left_top(), vec2(row_at.width(), BOX_HEIGHT));
        kind_box(ui, way, at)
    };
    if use_button(ui, foot, usable) && step == Step::Stay {
        step = if for_off(way) {
            Step::OffScript(way.off_script.clone())
        } else {
            match script::made(&way.script) {
                Some((choice, mut form)) => {
                    form.interpreter = way.kind;
                    Step::Take(choice, form)
                }
                None => Step::Stay,
            }
        };
    }
    if !for_off(way) {
        kind_list(ui, way);
    }
    step
}

/// "Choose a file instead" at the left of the row, "Larger" at its right, and under them
/// the kind.
fn off_rows(ui: &mut Ui, way: &mut Way, row_at: Rect, kind_at: Rect, step: &mut Step) {
    let choose_at = Rect::from_min_size(
        row_at.left_top(),
        vec2(row_at.width() - LARGE_WIDTH - GAP, ROW_HEIGHT),
    );
    let choose_id = Id::NULL.with("way-script-file");
    if parts::button(ui, choose_at, choose_id, FILE_WORDS, Some("folder")) {
        *step = Step::Find(Find::Script);
    }
    let large_at = Rect::from_min_size(
        pos2(row_at.right() - LARGE_WIDTH, row_at.top()),
        vec2(LARGE_WIDTH, ROW_HEIGHT),
    );
    larger(ui, way, large_at);
    let written = way.off_script.as_str();
    let line = if written.trim().is_empty() {
        SHORT_LINE.to_string()
    } else {
        format!(
            "Looks like {}. DrawerDeck sees which one it is.",
            interpreter_name(looks_like(written))
        )
    };
    ui.painter().text(
        kind_at.left_center(),
        egui::Align2::LEFT_CENTER,
        line,
        fonts::text(LINE_SIZE),
        SOFT,
    );
}

/// "Larger", in `at`.
fn larger(ui: &mut Ui, way: &mut Way, at: Rect) {
    nav::register(ui.ctx(), larger_id(), at);
    let button = Button {
        words: Some(LARGE_WORDS),
        width: Width::Exact(at.width(), ROW_HEIGHT),
        ..Button::new(larger_id(), LARGE_WORDS)
    };
    if key::button(&mut place(ui, at), &button).acted {
        way.script_large = true;
        way.focus_script = true;
    }
}

/// What the box under the editor says of the script.
#[derive(Debug, PartialEq)]
pub struct Kind {
    pub title: String,
    pub line: String,
    /// Said in amber: a press would fail.
    pub warns: bool,
    pub usable: bool,
}

/// The kind of `text`: the one `chosen` with "Change", else the one its first line or its
/// words say. `kinds` holds whether each is on this PC.
pub fn kind_of(text: &str, chosen: Option<Interpreter>, kinds: &[(Interpreter, bool)]) -> Kind {
    let kind = |title: &str, line: &str, warns, usable| Kind {
        title: title.to_string(),
        line: line.to_string(),
        warns,
        usable,
    };
    if text.trim().is_empty() {
        return kind("Shell, Python and others", SHORT_EMPTY, false, false);
    }
    if chosen.is_none() && written_elsewhere(text) {
        return kind(
            "This kind cannot be written here",
            "Save it as a file and choose the file.",
            true,
            false,
        );
    }
    let looked = looks_like(text);
    let interpreter = chosen.unwrap_or(looked);
    let name = interpreter_name(interpreter);
    let article = if name.starts_with('A') { "an" } else { "a" };
    // "Shell" is a word of the language, not a program's name.
    let (title, plain) = match interpreter {
        Interpreter::Sh => ("This is a shell script".to_string(), "The shell"),
        _ => (
            format!("This is {article} {name} script"),
            interpreter.plain_name(),
        ),
    };
    let found = kinds
        .iter()
        .any(|(kind, found)| *kind == interpreter && *found);
    if !found {
        return kind(&title, &format!("{plain} is not on this PC."), true, true);
    }
    let how = if interpreter != looked {
        "You chose it."
    } else if says_so(text) {
        "It says so in its first line."
    } else {
        "It looks like one."
    };
    kind(
        &title,
        &format!("{how} {plain} is on this PC."),
        false,
        true,
    )
}

/// Whether the first line names the kind: `#!`, `@echo` or AutoHotkey's `#Requires`.
fn says_so(text: &str) -> bool {
    let first = text.lines().map(str::trim).find(|line| !line.is_empty());
    let first = first.unwrap_or_default().to_ascii_lowercase();
    ["#!", "@echo", "#requires autohotkey", "#singleinstance"]
        .iter()
        .any(|start| first.starts_with(start))
}

/// Whether the `#!` line names a program that no written script runs with, such as Node.
fn written_elsewhere(text: &str) -> bool {
    let Some(line) = text.trim_start().strip_prefix("#!") else {
        return false;
    };
    let mut words = line.lines().next().unwrap_or_default().split_whitespace();
    let base = |word: &str| word.rsplit('/').next().unwrap_or(word).to_string();
    let mut program = words.next().map(base).unwrap_or_default();
    if program == "env" {
        program = words
            .find(|word| !word.starts_with('-') && !word.contains('='))
            .map(base)
            .unwrap_or_default();
    }
    !(program.is_empty()
        || matches!(
            program.as_str(),
            "sh" | "bash" | "dash" | "pwsh" | "powershell" | "node"
        )
        || program.starts_with("python"))
}

/// The box: a tick or a mark, the two lines, "Larger" and "Change". True when the script
/// can be used.
fn kind_box(ui: &mut Ui, way: &mut Way, at: Rect) -> bool {
    if way.kinds.is_empty() {
        way.kinds = available_interpreters();
    }
    let kind = kind_of(&way.script, way.kind, &way.kinds);
    let painter = ui.painter().clone();
    painter.rect_filled(at, key::corners(14.0), BOX_GROUND);
    let ball = Rect::from_min_size(
        pos2(at.left() + 14.0, at.center().y - BALL / 2.0),
        vec2(BALL, BALL),
    );
    let (tint, picture) = if way.script.trim().is_empty() {
        (SLATE_TINT, "code")
    } else if kind.warns {
        (AMBER, "warning")
    } else {
        (GREEN_TINT, "check")
    };
    painter.rect_filled(ball, key::corners(12.0), tint.deep);
    key::picture(&painter, ball.center(), picture, 22.0, tint.bright);
    let change_at = Rect::from_min_size(
        pos2(
            at.right() - 14.0 - CHANGE_WIDTH,
            at.center().y - ROW_HEIGHT / 2.0,
        ),
        vec2(CHANGE_WIDTH, ROW_HEIGHT),
    );
    let large_at = Rect::from_min_size(
        pos2(change_at.left() - 10.0 - LARGE_WIDTH, change_at.top()),
        vec2(LARGE_WIDTH, ROW_HEIGHT),
    );
    let left = ball.right() + 14.0;
    let width = large_at.left() - 10.0 - left;
    let title = painter.layout(kind.title, fonts::medium(16.0), TEXT, width);
    let colour = if kind.warns { AMBER.bright } else { SOFT };
    let line = painter.layout(kind.line, fonts::text(14.0), colour, width);
    let top = at.center().y - (title.size().y + 2.0 + line.size().y) / 2.0;
    let line_at = pos2(left, top + title.size().y + 2.0);
    painter.galley(pos2(left, top), title, TEXT);
    painter.galley(line_at, line, colour);
    larger(ui, way, large_at);
    let id = change_id();
    nav::register(ui.ctx(), id, change_at);
    let change = Button {
        words: Some("Change"),
        width: Width::Exact(CHANGE_WIDTH, ROW_HEIGHT),
        ..Button::new(id, "Change")
    };
    if key::button(&mut place(ui, change_at), &change).acted {
        way.kind_menu = Some(change_at);
    }
    kind.usable
}

/// The id of the kind box's "Change".
fn change_id() -> Id {
    Id::NULL.with("way-script-kind")
}

/// The list "Change" opens: the kinds, the one that runs marked.
fn kind_list(ui: &mut Ui, way: &mut Way) {
    let Some(anchor) = way.kind_menu else {
        return;
    };
    let now = way.kind.unwrap_or_else(|| looks_like(&way.script));
    let entries: Vec<list::Entry> = way
        .kinds
        .iter()
        .map(|(kind, found)| list::Entry {
            picture: None,
            name: interpreter_name(*kind),
            note: (!found).then_some("Not on this PC"),
            chosen: *kind == now,
            enabled: *found,
        })
        .collect();
    let id = Id::NULL.with("way-script-kinds");
    match list::list(ui, id, anchor, &entries, true, list::Columns::One) {
        Some(list::Event::Picked(index)) => {
            way.kind = way.kinds.get(index).map(|(kind, _)| *kind);
            way.kind_menu = None;
        }
        Some(list::Event::Closed) => way.kind_menu = None,
        None => {}
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_box_says_how_it_knows_the_kind_and_whether_it_is_here() {
        let kinds = [(Interpreter::Sh, true), (Interpreter::Python, false)];
        let says = kind_of("#!/bin/sh\necho", None, &kinds);
        assert_eq!(says.title, "This is a shell script");
        assert_eq!(
            says.line,
            "It says so in its first line. The shell is on this PC."
        );
        let looks = kind_of("ls", None, &kinds);
        assert_eq!(looks.line, "It looks like one. The shell is on this PC.");
        let missing = kind_of("print(1)", None, &kinds);
        assert_eq!(missing.line, "Python is not on this PC.");
        assert!(missing.warns);
        let chosen = kind_of("print(1)", Some(Interpreter::Sh), &kinds);
        assert_eq!(chosen.line, "You chose it. The shell is on this PC.");
        let node = kind_of("#!/usr/bin/env node\nx", None, &kinds);
        assert_eq!(node.line, "Node.js is not on this PC.");
        assert!(node.warns);
        assert!(!kind_of("  ", None, &kinds).usable);
    }

    #[test]
    fn a_node_script_is_named_as_one_and_checked_for_node() {
        let kinds = [(Interpreter::Node, true)];
        let says = kind_of("#!/usr/bin/env node\nconsole.log(1)", None, &kinds);
        assert_eq!(says.title, "This is a Node script");
        assert_eq!(
            says.line,
            "It says so in its first line. Node.js is on this PC."
        );
        assert!(says.usable && !says.warns);
    }
}
