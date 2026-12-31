//! A file as a button opens it: what a chosen or dropped file becomes, its name and look, and
//! what the window knows of the file of a stored button. What opens how is the host's to say.

use std::cell::RefCell;
use std::io::Read;
use std::path::Path;
use std::time::{Duration, Instant};

use deck_host::macros::open::{self, FileKind, How};
use deck_host::programs::{OPENER, Program};

use super::choices::Choice;
use super::way::{choose, results};
use crate::macros::colour::SWATCHES;
use crate::macros::model::MacroForm;

/// The host takes no longer path.
const MAX_PATH_CHARS: usize = 1024;
/// The limit "Run it quietly" starts with.
pub const QUIET_SECS: u64 = 300;
/// How long what was seen of a file is used before it is looked at again.
const SEEN_FOR: Duration = Duration::from_secs(1);

/// What a chosen or dropped file becomes: a program of the list, or a program file, as a
/// program's button; a folder as a folder's; everything else a button that opens it.
pub fn made(path: &Path, programs: &[Program]) -> Result<(Choice, Box<MacroForm>), &'static str> {
    let text = path
        .to_str()
        .filter(|text| {
            text.chars().count() <= MAX_PATH_CHARS && !text.chars().any(char::is_control)
        })
        .ok_or("This file's name cannot be used.")?;
    let meta = std::fs::metadata(path).map_err(|_| "This file is not on this PC.")?;
    if meta.is_dir() {
        return choose::folder_file(path);
    }
    let listed = programs.iter().position(|program| {
        (program.args.is_empty() && program.command == text)
            || (program.command == OPENER && program.args == [text])
    });
    if let Some(index) = listed {
        return choose::listed(index, &programs[index]);
    }
    if is_program(path) {
        return choose::program_file(path);
    }
    let (picture, colour) = look_of(text);
    let mut form = results::blank_form(Choice::Open);
    form.file = text.to_string();
    results::look(&mut form, &name_of(text), picture, colour);
    set_quiet(
        &mut form,
        !open::double_click_runs(path, cfg!(windows)) && seen(text).quiet_fits,
    );
    Ok((Choice::Open, Box::new(form)))
}

fn ending_of(file: &str) -> String {
    Path::new(file)
        .extension()
        .map(|ending| ending.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default()
}

fn is_program(path: &Path) -> bool {
    if matches!(
        ending_of(&path.to_string_lossy()).as_str(),
        "exe" | "appimage" | "desktop"
    ) {
        return true;
    }
    let mut head = [0; 4];
    std::fs::File::open(path)
        .and_then(|mut file| file.read_exact(&mut head))
        .is_ok()
        && head == *b"\x7fELF"
}

/// Turns "Run it quietly" on, with its first time limit, or off, which has none.
pub fn set_quiet(form: &mut MacroForm, quiet: bool) {
    form.quiet = quiet;
    form.timeout = if quiet { QUIET_SECS } else { 0 }.to_string();
}

/// The last part of a path, of either system.
pub fn file_name(file: &str) -> &str {
    file.trim_end_matches(['/', '\\'])
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(file)
}

/// The name a button of `file` gets: the file's name without its ending, `-` and `_` as
/// spaces, the first letter large.
pub fn name_of(file: &str) -> String {
    let name = file_name(file);
    let stem = Path::new(name)
        .file_stem()
        .map_or_else(|| name.into(), |stem| stem.to_string_lossy());
    let words = stem.replace(['-', '_'], " ");
    let words = words.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut chars = words.chars();
    match chars.next() {
        Some(first) => {
            super::choices::label_of(&first.to_uppercase().chain(chars).collect::<String>())
        }
        None => "File".to_string(),
    }
}

/// The picture and colour of a button of `file`.
pub fn look_of(file: &str) -> (&'static str, &'static str) {
    let [coral, _, green, _, _, violet, slate] = SWATCHES;
    match ending_of(file).as_str() {
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "svg" | "tif" | "tiff" | "heic"
        | "avif" => ("image", green),
        "mp3" | "wav" | "flac" | "ogg" | "m4a" | "aac" | "opus" | "wma" => ("music-notes", coral),
        "mp4" | "mkv" | "avi" | "mov" | "webm" | "wmv" | "m4v" => ("film-strip", coral),
        "lnk" | "url" => ("terminal-window", violet),
        // A script is what can run quietly, here or on the other system.
        _ if seen(file).quiet_fits || a_script_by_name(file) => ("terminal-window", violet),
        _ => ("article", slate),
    }
}

/// Whether the host runs a file of this ending quietly on any PC.
fn by_name(file: &str, windows: bool) -> bool {
    let kind = FileKind {
        folder: false,
        executable: true,
    };
    let how = open::how(Path::new(file), &[], kind, true, windows, &|_| true);
    matches!(how, How::Quiet(_))
}

fn a_script_by_name(file: &str) -> bool {
    by_name(file, true) || by_name(file, false)
}

/// What is known of the file of a button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Seen {
    /// The file is surely not there.
    pub gone: bool,
    /// "Run it quietly" can be asked for it.
    pub quiet_fits: bool,
}

/// `look_now`, kept for a moment: the window asks in every frame.
pub fn seen(file: &str) -> Seen {
    thread_local! {
        static LAST: RefCell<Option<(String, Instant, Seen)>> = const { RefCell::new(None) };
    }
    LAST.with_borrow_mut(|last| match last {
        Some((known, at, seen)) if known == file && at.elapsed() < SEEN_FOR => *seen,
        _ => {
            let seen = look_now(file);
            *last = Some((file.to_string(), Instant::now(), seen));
            seen
        }
    })
}

/// Looks at a file. One of the other system, or on another computer, is never looked at:
/// looking would tell that computer who asks, and a button can come from somebody else's file.
fn look_now(file: &str) -> Seen {
    let windows = cfg!(windows);
    if !open::absolute_here(file, windows) {
        return Seen {
            gone: true,
            quiet_fits: false,
        };
    }
    let path = Path::new(file);
    if file.replace('/', "\\").starts_with(r"\\") {
        return Seen {
            gone: false,
            quiet_fits: by_name(file, windows),
        };
    }
    Seen {
        gone: matches!(path.try_exists(), Ok(false)),
        quiet_fits: open::quiet_fits(path, windows),
    }
}

#[cfg(test)]
#[path = "open_file_tests.rs"]
mod tests;
