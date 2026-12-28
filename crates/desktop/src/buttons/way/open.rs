//! "What should it open?": the second page of the way, for a program, a
//! website or a folder. One search over all three; without a query, three tabs.
//! Programs: the ones open now, then all from A to Z, and "Not in the list?
//! Find it yourself". Websites: the ones used a lot. Folders: the person's
//! folders, and "Another folder or a file". Each tab scrolls. A program's tile
//! is made into a result only when it is pressed, so a long list stays quick.

use eframe::egui::{Id, Rect, Sense, Ui, pos2, vec2};

use super::change::{self, Change};
use super::choose::{self, Taken};
use super::find::{Found, Scope};
use super::parts::{self, Label, Pic, column_count, row, scrolled};
use super::results::{self, SITES};
use super::sheet::{Find, Step};
use super::what;
use super::{Tab, Way};
use crate::buttons::programs::Programs;
use crate::look::colors::SOFT;
use crate::look::fonts;

pub const TITLE: &str = "What should it open?";
const HINT: &str = "Search, or type an address like youtube.com";
/// The example the field shows over the websites.
const WEBSITE_HINT: &str = "https://www.youtube.com";
const TABS: [&str; 3] = ["Programs", "Websites", "Folders"];
const TABS_HEIGHT: f32 = 44.0;
const TILE_HEIGHT: f32 = 60.0;
const TILE_GAP: f32 = 11.0;
const TILE_MIN: f32 = 180.0;
const HEADING_HEIGHT: f32 = 26.0;
const BUTTON_HEIGHT: f32 = 60.0;

/// Shows the page in `ask`. Returns what a press on it means.
pub fn show(ui: &mut Ui, ask: Rect, way: &mut Way, programs: &mut Programs, enter: bool) -> Step {
    let hint = match way.tab {
        Tab::Websites => WEBSITE_HINT,
        Tab::Programs | Tab::Folders => HINT,
    };
    let list = what::top(ui, ask, TITLE, way, hint, false);
    if !way.field.query.trim().is_empty() {
        return what::results(ui, list, way, programs, enter, Scope::Openable);
    }
    let chosen = match way.tab {
        Tab::Programs => 0,
        Tab::Websites => 1,
        Tab::Folders => 2,
    };
    let tabs_at = Rect::from_min_size(list.left_top(), vec2(list.width(), TABS_HEIGHT));
    if let Some(index) = parts::tabs(ui, tabs_at, Id::NULL.with("way-tabs"), &TABS, chosen) {
        way.tab = [Tab::Programs, Tab::Websites, Tab::Folders][index];
    }
    let body = Rect::from_min_max(pos2(list.left(), tabs_at.bottom() + 16.0), list.max);
    // What the button has now is marked "Now": a stored button's, or the step's being changed.
    let marked = way.marked();
    match way.tab {
        Tab::Programs => programs_tab(ui, body, programs, marked.as_ref()),
        Tab::Websites => websites_tab(ui, body, marked.as_ref()),
        Tab::Folders => folders_tab(ui, body, way),
    }
}

/// The programs: the ones open now, then all the others, then the button that
/// finds one by hand.
fn programs_tab(ui: &mut Ui, body: Rect, programs: &mut Programs, change: Option<&Change>) -> Step {
    let open = programs.open_now();
    let (now, all) = choose::open_lists(programs.list(), &open);
    let columns = column_count(body.width(), 3, TILE_MIN, TILE_GAP);
    scrolled(ui, body, |ui| {
        let mut step = Step::Stay;
        if !now.is_empty() {
            heading(ui, "Open right now");
            tile_rows(ui, &now, columns, programs, change, &mut step);
        }
        heading(ui, "All programs");
        tile_rows(ui, &all, columns, programs, change, &mut step);
        if button_row(
            ui,
            "Not in the list? Find it yourself",
            "folder",
            "way-find-program",
        ) {
            step = Step::Find(Find::Program);
        }
        step
    })
}

/// Lines of program tiles. Each tile is a stop of the keyboard, drawn or not;
/// its result is only made when it is pressed.
fn tile_rows(
    ui: &mut Ui,
    places: &[usize],
    columns: usize,
    programs: &mut Programs,
    change: Option<&Change>,
    step: &mut Step,
) {
    let painter = ui.painter().clone();
    let width = (ui.available_width() - TILE_GAP * (columns as f32 - 1.0)) / columns as f32;
    for line in places.chunks(columns) {
        let names: Vec<String> = line
            .iter()
            .map(|place| programs.list()[*place].name.clone())
            .collect();
        let heights: Vec<f32> = names
            .iter()
            .map(|name| {
                parts::tile_height(
                    &painter,
                    &Label {
                        title: name,
                        line: None,
                        key: None,
                    },
                    width,
                )
            })
            .collect();
        let line_height = heights.into_iter().fold(TILE_HEIGHT, f32::max);
        let cells = row(ui, columns, line_height, TILE_GAP);
        for ((place, name), cell) in line.iter().zip(&names).zip(cells) {
            let path = programs.list()[*place].icon.clone();
            let icon = match (path, ui.is_rect_visible(cell)) {
                (Some(path), true) => programs.icon(ui.ctx(), &path).cloned(),
                _ => None,
            };
            // The tile is made only while a change is open: "Now" is looked for then.
            let label = Label {
                title: name,
                line: None,
                key: change.and_then(|change| {
                    let found = results::program_found(*place, &programs.list()[*place]);
                    change::now_of(&found, Some(change)).then_some("Now")
                }),
            };
            let pic = Pic::Program {
                name: name.clone(),
                icon,
            };
            let id = Id::NULL.with(("way-program", *place));
            if parts::tile(ui, cell, id, &label, pic, "", None) {
                *step = take(results::program_found(*place, &programs.list()[*place]));
            }
        }
        ui.add_space(TILE_GAP);
    }
}

/// The websites used a lot, and the line that says any other can be typed.
fn websites_tab(ui: &mut Ui, body: Rect, change: Option<&Change>) -> Step {
    let columns = column_count(body.width(), 3, TILE_MIN, TILE_GAP);
    scrolled(ui, body, |ui| {
        let mut step = Step::Stay;
        heading(ui, "Used a lot");
        for (line, sites) in SITES.chunks(columns).enumerate() {
            let cells = row(ui, columns, TILE_HEIGHT, TILE_GAP);
            for (column, (cell, site)) in cells.into_iter().zip(sites).enumerate() {
                let label = Label {
                    title: site.name,
                    line: Some(site.address),
                    key: change.and_then(|change| {
                        change::now_of(&results::site_found(site), Some(change)).then_some("Now")
                    }),
                };
                let id = Id::NULL.with(("way-site", line * columns + column));
                if parts::tile(
                    ui,
                    cell,
                    id,
                    &label,
                    Pic::Symbol(site.picture),
                    site.colour,
                    None,
                ) {
                    step = take(results::site_found(site));
                }
            }
            ui.add_space(TILE_GAP);
        }
        ui.add_space(8.0);
        let (at, _) = ui.allocate_exact_size(vec2(ui.available_width(), 20.0), Sense::hover());
        ui.painter().text(
            at.left_top(),
            eframe::egui::Align2::LEFT_TOP,
            "Any other: type its address in the field above.",
            fonts::text(15.0),
            SOFT,
        );
        step
    })
}

/// The person's folders, in lines, and "Another folder or a file".
fn folders_tab(ui: &mut Ui, body: Rect, way: &mut Way) -> Step {
    let folders = way.results.folders().to_vec();
    let columns = column_count(body.width(), 3, TILE_MIN, TILE_GAP);
    scrolled(ui, body, |ui| {
        let mut step = Step::Stay;
        for (line, group) in folders.chunks(columns).enumerate() {
            let cells = row(ui, columns, TILE_HEIGHT, TILE_GAP);
            for (column, (cell, folder)) in cells.into_iter().zip(group).enumerate() {
                let name = results::folder_name(&folder.path);
                let label = Label {
                    title: &name,
                    line: None,
                    key: None,
                };
                let id = Id::NULL.with(("way-folder", line * columns + column));
                if parts::tile(
                    ui,
                    cell,
                    id,
                    &label,
                    Pic::Symbol(folder.icon),
                    folder.colour,
                    None,
                ) {
                    step = take(results::folder_found(folder, &name));
                }
            }
            ui.add_space(TILE_GAP);
        }
        if button_row(ui, "Another folder or a file", "folder", "way-find-folder") {
            step = Step::Find(Find::Folder);
        }
        step
    })
}

/// A heading of a list, with room under it.
fn heading(ui: &mut Ui, words: &str) {
    let (at, _) =
        ui.allocate_exact_size(vec2(ui.available_width(), HEADING_HEIGHT), Sense::hover());
    parts::heading(ui.painter(), at.left_top() + vec2(0.0, 4.0), words);
}

/// A line with an ordinary button in it, at its start.
fn button_row(ui: &mut Ui, words: &str, picture: &'static str, id: &str) -> bool {
    ui.add_space(12.0);
    let (at, _) = ui.allocate_exact_size(
        vec2(ui.available_width().min(340.0), BUTTON_HEIGHT),
        Sense::hover(),
    );
    parts::button(ui, at, Id::NULL.with(id), words, Some(picture))
}

/// The step of a result taken here: a button the way makes, or a page of the way.
fn take(found: Found) -> Step {
    match choose::took(found) {
        Taken::Here(choice, form) => Step::Take(choice, form),
        Taken::Page(page) => Step::Forward(page),
        Taken::Connections => Step::Section(crate::sections::Section::Connections),
    }
}
