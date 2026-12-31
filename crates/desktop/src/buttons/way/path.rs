//! "Write where it is": the place of a program, a folder or a script that is
//! found by hand where this PC has no file window to find it with. The field
//! takes the path as the program window's does; "Use it" or Enter makes the way
//! take the file, which is the same as a file the window chose.

use std::path::{Path, PathBuf};

use eframe::egui::{Id, Key, Rect, Ui, pos2, vec2};

use super::parts;
use super::sheet::{Find, Step};
use super::{Way, nav};
use crate::buttons::edit_parts::place;
use crate::look::colors::{AMBER, SOFT};
use crate::look::field;
use crate::look::fonts;
use crate::look::key::{self, Button, Width};

const SUB_SIZE: f32 = 16.0;
const SUB_GAP: f32 = 6.0;
const FIELD_HEIGHT: f32 = 50.0;
const GAP: f32 = 12.0;
const USE_WIDTH: f32 = 110.0;
const NOTE_GAP: f32 = 14.0;
const USE_WORDS: &str = "Use it";
/// What a path that is not whole says: a path starts at the top of the PC.
pub const WHOLE_PATH: &str = if cfg!(windows) {
    r"Write the whole path, starting with the drive, like C:\."
} else {
    "Write the whole path, starting with /."
};

/// The field of the path: it keeps the keys, as the search does not.
pub fn field_id() -> Id {
    Id::NULL.with("way-path-field")
}

/// The title of the page, by what is looked for.
pub fn title(kind: Find) -> &'static str {
    match kind {
        Find::Program => "Write where the program is",
        Find::Folder => "Write where the folder is",
        Find::Script => "Write where the script is",
        Find::File => "Write where the file is",
    }
}

/// The example in the field, as the PC's paths are written.
pub fn example(kind: Find) -> &'static str {
    match (kind, cfg!(windows)) {
        (Find::Program, false) => "/home/you/program",
        (Find::Program, true) => r"C:\Tools\program.exe",
        (Find::Folder, false) => "/home/you/Stories",
        (Find::Folder, true) => r"C:\Users\you\Stories",
        (Find::Script, false) => "/home/you/script.sh",
        (Find::Script, true) => r"C:\Scripts\script.ps1",
        (Find::File, false) => "/home/you/script.sh",
        (Find::File, true) => r"C:\Scripts\start.bat",
    }
}

/// The label of the field, as a screen reader names it.
pub fn label(kind: Find) -> &'static str {
    match kind {
        Find::Program => "Path of the program",
        Find::Folder => "Path of the folder",
        Find::Script => "Path of the script",
        Find::File => "Path of the file or folder",
    }
}

/// Shows the page in `ask`: the words that say why, the field and "Use it". The
/// page stays while the path is not found; a note says why it cannot be used.
pub fn show(ui: &mut Ui, ask: Rect, way: &mut Way, kind: Find) -> Step {
    let painter = ui.painter().clone();
    let title_height = parts::title(ui, ask, title(kind));
    // Where a file window answered with a file that cannot be used, there is a window: only the path is asked for.
    let words = if way.note.is_some() {
        "Write its whole path, then press Use it."
    } else {
        "There is no window here to find it with. Write its path, then press Use it."
    };
    let sub = painter.layout(words.to_owned(), fonts::text(SUB_SIZE), SOFT, ask.width());
    let sub_top = ask.top() + title_height + SUB_GAP;
    let sub_bottom = sub_top + sub.size().y;
    painter.galley(pos2(ask.left(), sub_top), sub, SOFT);
    let top = sub_bottom + 22.0;
    let field_at = Rect::from_min_size(
        pos2(ask.left(), top),
        vec2(ask.width() - USE_WIDTH - GAP, FIELD_HEIGHT),
    );
    let response = field::field(
        &mut place(ui, field_at),
        field_id(),
        &mut way.path,
        example(kind),
        label(kind),
        field_at.width(),
    );
    nav::register(ui.ctx(), field_id(), field_at);
    if std::mem::take(&mut way.focus_path) {
        response.request_focus();
    }
    let use_at = Rect::from_min_size(
        pos2(field_at.right() + GAP, top),
        vec2(USE_WIDTH, FIELD_HEIGHT),
    );
    let use_id = Id::NULL.with("way-path-use");
    nav::register(ui.ctx(), use_id, use_at);
    let button = Button {
        width: Width::Exact(USE_WIDTH, FIELD_HEIGHT),
        ..Button::new(use_id, USE_WORDS)
    };
    let pressed = key::button(&mut place(ui, use_at), &button).acted;
    let entered = response.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
    let typed = way.path.trim().to_string();
    if (pressed || entered) && !typed.is_empty() {
        if Path::new(&typed).is_absolute() {
            return Step::Path(kind, PathBuf::from(typed));
        }
        way.note = Some(WHOLE_PATH.to_string());
    }
    if let Some(note) = way.note.clone() {
        let at = pos2(ask.left(), field_at.bottom() + NOTE_GAP);
        let galley = painter.layout(note, fonts::text(SUB_SIZE), AMBER.bright, ask.width());
        painter.galley(at, galley, AMBER.bright);
    }
    Step::Stay
}

#[cfg(test)]
#[path = "path_tests.rs"]
mod tests;
