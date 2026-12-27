//! "In which program?": the program that a mic or a keys button is for. Without
//! words typed it shows three lists: the programs that use the mic now (for a
//! volume, the ones that play now), then the ones open now, then all the others
//! from A to Z. With words typed it shows the
//! programs they fit, as the search of "Which program?" does. A press on a tile is
//! the program: the one a made or stored button's option "Only in one program" is
//! for, the one keys go to, or the one of a volume.

use eframe::egui::{Id, Rect, Ui};

use super::choose;
use super::level::stands_for;
use super::parts::{self, Label, Pic, column_count, row, scrolled};
use super::results::{self, BLUE};
use super::sheet::Step;
use super::what;
use super::{Page, Way};
use crate::buttons::choices;
use crate::buttons::programs::Programs;
use deck_host::macros::KeysTo;
use deck_host::programs::Program;

/// A program that a button works in, as the page names it: its name, and the
/// command the host finds it by.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Only {
    pub name: String,
    pub to: KeysTo,
}

impl Only {
    /// The program of a stored button, which is named where it is shown.
    pub fn of(to: &KeysTo) -> Self {
        let name = to.command.rsplit(['/', '\\']).next().unwrap_or(&to.command);
        Self {
            name: name.to_string(),
            to: to.clone(),
        }
    }
}

/// Which option of a button a program is chosen for: its keys, or its mic.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OneOf {
    Keys,
    Mic,
    /// The mic of a hold-to-talk tile.
    Talk,
}

pub const TITLE: &str = "In which program?";
/// The title of the page that asks for the program of a volume of one program.
pub const VOLUME_TITLE: &str = "Which program?";
const HINT: &str = "Search a program";
const USING: &str = "Using your mic right now";
const PLAYING: &str = "Playing now";
const OPEN: &str = "Open right now";
const ALL: &str = "All programs";
const TILE_HEIGHT: f32 = 60.0;
const TILE_GAP: f32 = 11.0;
/// Three tiles to a line.
const TILE_MIN: f32 = 180.0;
const TILE_COLUMNS: usize = 3;
const HEADING_HEIGHT: f32 = 26.0;

/// The programs "In which program?" finds, as places in `list`. With nothing
/// typed they are all, from A to Z without capitals. With words typed, the ones
/// that fit them, the names that begin with them first. Pure.
pub fn programs_for(list: &[Program], query: &str) -> Vec<usize> {
    let mut found: Vec<(u8, String, usize)> = list
        .iter()
        .enumerate()
        .filter_map(|(at, program)| {
            let fit = choices::fit(query, &program.name, &program.also)?;
            Some((fit, program.name.to_lowercase(), at))
        })
        .collect();
    found.sort();
    found.into_iter().map(|(_, _, at)| at).collect()
}

/// The three lists of the page, as places in `list`: the programs that use a mic
/// now, the ones open now, and all the others from A to Z. A program is listed
/// once, in the first list it fits. Pure.
pub fn sections(
    list: &[Program],
    mic: &[usize],
    open: &[usize],
) -> (Vec<usize>, Vec<usize>, Vec<usize>) {
    let mut taken: Vec<usize> = Vec::new();
    for at in mic.iter().chain(open) {
        if *at < list.len() && !taken.contains(at) {
            taken.push(*at);
        }
    }
    let mic_now: Vec<usize> = taken
        .iter()
        .copied()
        .filter(|at| mic.contains(at))
        .collect();
    let open_now: Vec<usize> = taken
        .iter()
        .copied()
        .filter(|at| !mic_now.contains(at))
        .collect();
    let (_, all) = choose::open_lists(list, &taken);
    (mic_now, open_now, all)
}

/// What a press on a program's tile means: the program of the made or stored
/// button's option, or of a volume of one program, which goes on to how it is used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Only(OneOf),
    Volume,
}

/// The mode of a page of programs; None for any other page.
fn mode_of(page: &Page) -> Option<Mode> {
    match page {
        Page::ProgramOf(kind) => Some(Mode::Only(*kind)),
        Page::VolumeOf => Some(Mode::Volume),
        _ => None,
    }
}

/// What a press on `program` of `list` means in `mode`. A volume or a mic of a
/// web app is its browser's: `way` keeps that to say it on the last page.
fn picked(mode: Mode, program: &Program, list: &[Program], way: &mut Way) -> Step {
    match mode {
        // Keys go to a window, which a web app has of its own.
        Mode::Only(OneOf::Keys) => only_in(OneOf::Keys, program),
        Mode::Only(kind) => {
            let (target, inside) = stands_for(program, list);
            way.inside = inside;
            only_in(kind, &target)
        }
        Mode::Volume => {
            let (target, inside) = stands_for(program, list);
            way.inside = inside;
            Step::Forward(Page::Use(super::level::program_pick(&target)))
        }
    }
}

fn only_in(kind: OneOf, program: &Program) -> Step {
    Step::OnlyIn(
        kind,
        Only {
            name: program.name.clone(),
            to: results::to_of(program),
        },
    )
}

/// Shows the page in `ask`. Returns what a press on it means.
pub fn show(ui: &mut Ui, ask: Rect, way: &mut Way, programs: &mut Programs, enter: bool) -> Step {
    let Some(mode) = mode_of(way.page()) else {
        return Step::Stay;
    };
    // Which programs use the mic is read when the page opens, not when the app starts.
    if std::mem::take(&mut way.mic_wanted) {
        match mode {
            Mode::Volume => programs.refresh_playing(ui.ctx()),
            Mode::Only(_) => programs.refresh_mic(ui.ctx()),
        }
    }
    let title = match mode {
        Mode::Only(_) => TITLE,
        Mode::Volume => VOLUME_TITLE,
    };
    let list = what::top(ui, ask, title, way, HINT, true);
    let query = way.field.query.clone();
    if !query.trim().is_empty() {
        let shown = programs_for(programs.list(), &query);
        return by_words(ui, list, way, mode, programs, &shown, &query, enter);
    }
    let playing = match mode {
        Mode::Volume => programs.playing(),
        Mode::Only(_) => Vec::new(),
    };
    let (mic, heading_of_first) = match mode {
        Mode::Volume => (places_of(programs.list(), &playing), PLAYING),
        Mode::Only(_) => (programs.mic_places(), USING),
    };
    let open = programs.open_now();
    let (mut mic_now, open_now, all) = sections(programs.list(), &mic, &open);
    // What plays is shown as it was read, which also holds programs of no list.
    if mode == Mode::Volume {
        mic_now.clear();
    }
    if playing.is_empty() && mic_now.is_empty() && open_now.is_empty() && all.is_empty() {
        let painter = ui.painter().clone();
        parts::quiet(
            &painter,
            list.left_top(),
            "No program is found on this PC.",
            list.width(),
        );
        return Step::Stay;
    }
    let columns = column_count(list.width(), TILE_COLUMNS, TILE_MIN, TILE_GAP);
    let mut chosen = None;
    scrolled(ui, list, |ui| {
        if !playing.is_empty() {
            heading(ui, heading_of_first);
            if let Some(at) = grid(ui, &playing, columns, programs, None, "way-playing") {
                chosen = Some(playing[at].clone());
            }
        }
        for (words, shown) in [(USING, &mic_now), (OPEN, &open_now), (ALL, &all)] {
            if shown.is_empty() {
                continue;
            }
            heading(ui, words);
            if let Some(at) = tiles(ui, shown, columns, programs, None, "way-mic-program") {
                chosen = Some(programs.list()[at].clone());
            }
        }
        Step::Stay
    });
    match chosen {
        Some(program) => picked(mode, &program, programs.list(), way),
        None => Step::Stay,
    }
}

/// The places in `list` of the entries that are in `shown`.
fn places_of(list: &[Program], shown: &[Program]) -> Vec<usize> {
    shown
        .iter()
        .filter_map(|program| list.iter().position(|listed| listed == program))
        .collect()
}

/// The programs that fit what is typed, in tiles. The first one is the one Enter takes.
#[allow(clippy::too_many_arguments)]
fn by_words(
    ui: &mut Ui,
    list: Rect,
    way: &mut Way,
    mode: Mode,
    programs: &mut Programs,
    shown: &[usize],
    query: &str,
    enter: bool,
) -> Step {
    if shown.is_empty() {
        let text = format!("No program is called \"{}\".", query.trim());
        let painter = ui.painter().clone();
        parts::quiet(&painter, list.left_top(), &text, list.width());
        return Step::Stay;
    }
    let columns = column_count(list.width(), TILE_COLUMNS, TILE_MIN, TILE_GAP);
    let first = shown[0];
    let mut pressed = None;
    scrolled(ui, list, |ui| {
        pressed = tiles(ui, shown, columns, programs, Some(first), "way-mic-program");
        Step::Stay
    });
    match pressed.or(enter.then_some(first)) {
        Some(at) => picked(mode, &programs.list()[at].clone(), programs.list(), way),
        None => Step::Stay,
    }
}

/// A heading of a list on the page, as the other pages head theirs.
fn heading(ui: &mut Ui, words: &str) {
    let (at, _) = ui.allocate_exact_size(
        eframe::egui::vec2(ui.available_width(), HEADING_HEIGHT),
        eframe::egui::Sense::hover(),
    );
    parts::heading(ui.painter(), at.left_top(), words);
}

/// The tiles of programs `shown` (places in `programs`), in lines of `columns`.
/// Returns the place of the program pressed. `first` is the program Enter takes:
/// it has the Enter mark. `salt` keeps the tiles' ids apart on each page.
pub(super) fn tiles(
    ui: &mut Ui,
    shown: &[usize],
    columns: usize,
    programs: &mut Programs,
    first: Option<usize>,
    salt: &'static str,
) -> Option<usize> {
    let list: Vec<Program> = shown
        .iter()
        .map(|at| programs.list()[*at].clone())
        .collect();
    let first = first.and_then(|first| shown.iter().position(|at| *at == first));
    grid(ui, &list, columns, programs, first, salt).map(|at| shown[at])
}

/// Tiles of the programs of `list`; returns which of them was pressed.
fn grid(
    ui: &mut Ui,
    list: &[Program],
    columns: usize,
    programs: &mut Programs,
    first: Option<usize>,
    salt: &'static str,
) -> Option<usize> {
    let mut pressed = None;
    for (line_at, line) in list.chunks(columns).enumerate() {
        let cells = row(ui, columns, TILE_HEIGHT, TILE_GAP);
        for (column, (cell, program)) in cells.into_iter().zip(line).enumerate() {
            let at = line_at * columns + column;
            let is_first = first == Some(at);
            let label = Label {
                title: &program.name,
                line: None,
                key: is_first.then_some("Enter"),
            };
            let icon = match (program.icon.clone(), ui.is_rect_visible(cell)) {
                (Some(path), true) => programs.icon(ui.ctx(), &path).cloned(),
                _ => None,
            };
            let pic = Pic::Program {
                name: program.name.clone(),
                icon,
            };
            let ring = is_first.then_some(parts::ENTER_RING);
            let id = Id::NULL.with((salt, &program.command, &program.name));
            if parts::tile(ui, cell, id, &label, pic, BLUE, ring) {
                pressed = Some(at);
            }
        }
        ui.add_space(TILE_GAP);
    }
    pressed
}

#[cfg(test)]
#[path = "program_pick_tests.rs"]
mod tests;
