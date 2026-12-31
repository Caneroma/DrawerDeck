//! "What should it open?": the second page of the way, for a program, a
//! website, a file, a folder or a script. One search over all; without a query, three tabs.
//! Programs: the ones open now, then all from A to Z, and "Not in the list?
//! Find it yourself". Websites: the ones used a lot. Files and scripts: the box
//! to drop or choose one, the person's folders, and "Write a script yourself".
//! Each tab scrolls. A program's tile is made into a result only when it is
//! pressed, so a long list stays quick.

use eframe::egui::text::LayoutJob;
use eframe::egui::{Align, Id, Key, Rect, Sense, Shape, Stroke, Ui, pos2, vec2};

use super::change::{self, Change};
use super::choose::{self, Taken};
use super::find::{Found, Scope};
use super::parts::{self, Card, Label, Pic, column_count, row, scrolled};
use super::results::{self, SITES, SLATE};
use super::sheet::{Find, Step};
use super::{Page, Tab, Way, nav, path, what};
use crate::buttons::choices::Choice;
use crate::buttons::deck::rounded_line;
use crate::buttons::edit_parts::place;
use crate::buttons::open_file;
use crate::buttons::programs::Programs;
use crate::look::colors::{AMBER, BLUE, SOFT, TEXT};
use crate::look::field;
use crate::look::fonts;
use crate::look::key::{self, Button, Width};

pub const TITLE: &str = "What should it open?";
const HINT: &str = "Search, or type an address like youtube.com";
/// The example the field shows over the websites.
const WEBSITE_HINT: &str = "https://www.youtube.com";
const TABS: [&str; 3] = ["Programs", "Websites", "Files and scripts"];
/// The words of the box. Where the window system tells nothing of dragged files, nothing
/// speaks of dropping.
pub const DROP_TITLE: &str = "Drop any file here";
pub const CHOOSE_TITLE: &str = "Choose any file";
const BOX_WORDS: &str =
    "A script, a shortcut, a document, a picture. What opens with a double click works here too.";
const BOX_WORDS_WIDTH: f32 = 430.0;
const BOX_SIDE: f32 = 20.0;
const BOX_ICON: f32 = 34.0;
const BOX_BUTTON_GAP: f32 = 12.0;
const BOX_EDGE: eframe::egui::Color32 = eframe::egui::Color32::from_rgb(0x46, 0x55, 0x7A);
const WRITE_HEIGHT: f32 = 70.0;
/// The folders stand three in a row also in the narrow window.
const FOLDER_MIN: f32 = 140.0;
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
        Tab::Programs | Tab::Files => HINT,
    };
    let list = what::top(ui, ask, TITLE, way, hint, false);
    if !way.field.query.trim().is_empty() {
        return what::results(ui, list, way, programs, enter, Scope::Openable);
    }
    let chosen = match way.tab {
        Tab::Programs => 0,
        Tab::Websites => 1,
        Tab::Files => 2,
    };
    let tabs_at = Rect::from_min_size(list.left_top(), vec2(list.width(), TABS_HEIGHT));
    if let Some(index) = parts::tabs(ui, tabs_at, Id::NULL.with("way-tabs"), &TABS, chosen) {
        way.tab = [Tab::Programs, Tab::Websites, Tab::Files][index];
        way.note = None;
    }
    let body = Rect::from_min_max(pos2(list.left(), tabs_at.bottom() + 16.0), list.max);
    // What the button has now is marked "Now": a stored button's, or the step's being changed.
    let marked = way.marked();
    match way.tab {
        Tab::Programs => programs_tab(ui, body, programs, marked.as_ref()),
        Tab::Websites => websites_tab(ui, body, marked.as_ref()),
        Tab::Files => files_tab(ui, body, way),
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
            let path = programs.list()[*place].picture.clone();
            let icon = match (path, ui.is_rect_visible(cell)) {
                (Some(path), true) => programs.icon(ui.ctx(), &path),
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

/// The file the button has, the box, the person's folders and the row for a script.
fn files_tab(ui: &mut Ui, body: Rect, way: &mut Way) -> Step {
    let folders = way.results.folders().to_vec();
    let columns = column_count(body.width(), 3, FOLDER_MIN, TILE_GAP);
    let marked = way.marked();
    scrolled(ui, body, |ui| {
        let mut step = Step::Stay;
        if let Some(change) = marked
            .as_ref()
            .filter(|change| change.choice == Choice::Open)
        {
            let name = open_file::file_name(&change.form.file).to_string();
            let (picture, colour) = open_file::look_of(&change.form.file);
            let label = Label {
                title: &name,
                line: None,
                key: Some("Now"),
            };
            let cell = row(ui, 1, TILE_HEIGHT, TILE_GAP)[0];
            let id = Id::NULL.with("way-file-now");
            if parts::tile(ui, cell, id, &label, Pic::Symbol(picture), colour, None) {
                step = Step::Take(Choice::Open, Box::new(change.form.clone()));
            }
            ui.add_space(TILE_GAP);
        }
        drop_box(ui, way, &mut step);
        if !folders.is_empty() {
            ui.add_space(8.0);
            heading(ui, "Your folders");
        }
        for (line, group) in folders.chunks(columns).enumerate() {
            let cells = row(ui, columns, TILE_HEIGHT, TILE_GAP);
            for (column, (cell, folder)) in cells.into_iter().zip(group).enumerate() {
                let name = results::folder_name(&folder.path);
                let found = results::folder_found(folder, &name);
                let label = Label {
                    title: &name,
                    line: None,
                    key: change::now_of(&found, marked.as_ref()).then_some("Now"),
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
        ui.add_space(8.0);
        heading(ui, "For people who write their own");
        let at = row(ui, 1, WRITE_HEIGHT, TILE_GAP)[0];
        let words = Label {
            title: "Write a script yourself",
            line: Some("Type it here. DrawerDeck sees which kind it is."),
            key: None,
        };
        let id = Id::NULL.with("way-write-script");
        if parts::card(ui, at, id, "code", SLATE, &words, Card::Small) {
            step = Step::Forward(Page::Script);
        }
        ui.add_space(6.0);
        step
    })
}

/// The title of the box: dropping is only spoken of where it works.
pub fn box_title(no_drop: bool) -> &'static str {
    if no_drop { CHOOSE_TITLE } else { DROP_TITLE }
}

/// The dashed box: its picture, words and the two buttons, or, without a file window, the
/// field for a path. What could not be used is said under them.
fn drop_box(ui: &mut Ui, way: &mut Way, step: &mut Step) {
    let width = ui.available_width();
    let painter = ui.painter().clone();
    let centred = |words: &str, size: f32, colour, wrap: f32| {
        let mut job = LayoutJob::simple(words.to_owned(), fonts::text(size), colour, wrap);
        job.halign = Align::Center;
        painter.layout_job(job)
    };
    let title =
        painter.layout_no_wrap(box_title(way.no_drop).to_owned(), fonts::medium(18.0), TEXT);
    let words = centred(
        BOX_WORDS,
        15.0,
        SOFT,
        (width - 2.0 * BOX_SIDE).min(BOX_WORDS_WIDTH),
    );
    let note = way
        .note
        .as_deref()
        .map(|note| centred(note, 15.0, AMBER.bright, width - 2.0 * BOX_SIDE));
    let row_height = if way.no_window { 50.0 } else { 44.0 };
    let note_height = note.as_ref().map_or(0.0, |note| 10.0 + note.size().y);
    let height = 12.0
        + BOX_ICON
        + 6.0
        + title.size().y
        + 4.0
        + words.size().y
        + 14.0
        + row_height
        + note_height
        + 16.0;
    let (area, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    painter.extend(Shape::dashed_line(
        &rounded_line(area.shrink(1.0), 18.0),
        Stroke::new(2.0, BOX_EDGE),
        6.0,
        5.0,
    ));
    let x = area.center().x;
    let mut y = area.top() + 12.0;
    key::picture(
        &painter,
        pos2(x, y + BOX_ICON / 2.0),
        "upload-simple",
        BOX_ICON,
        SOFT,
    );
    y += BOX_ICON + 6.0;
    let title_at = pos2(x - title.size().x / 2.0, y);
    y += title.size().y + 4.0;
    painter.galley(title_at, title, TEXT);
    let words_height = words.size().y;
    painter.galley(pos2(x, y), words, SOFT);
    y += words_height + 14.0;
    if way.no_window {
        path_row(ui, area, y, way, step);
    } else {
        choose_row(ui, x, y, step);
    }
    if let Some(note) = note {
        painter.galley(pos2(x, y + row_height + 10.0), note, AMBER.bright);
    }
}

/// "Choose a file" and "Choose a folder", side by side in the middle.
fn choose_row(ui: &mut Ui, middle: f32, top: f32, step: &mut Step) {
    let buttons = [
        ("way-choose-file", "Choose a file", "file-code", Find::File),
        (
            "way-choose-folder",
            "Choose a folder",
            "folder-open",
            Find::Folder,
        ),
    ];
    let widths = buttons.map(|(_, words, ..)| {
        let text = ui
            .painter()
            .layout_no_wrap(words.to_owned(), fonts::medium(15.0), TEXT);
        2.0 * 16.0 + 20.0 + 8.0 + text.size().x
    });
    let mut left = middle - (widths[0] + widths[1] + BOX_BUTTON_GAP) / 2.0;
    for ((id, words, picture, find), width) in buttons.into_iter().zip(widths) {
        let at = Rect::from_min_size(pos2(left, top), vec2(width, 44.0));
        left = at.right() + BOX_BUTTON_GAP;
        let id = Id::NULL.with(id);
        nav::register(ui.ctx(), id, at);
        let first = find == Find::File;
        let button = Button {
            picture: Some(picture),
            lit: first,
            tint: if first {
                BLUE
            } else {
                crate::look::colors::SLATE
            },
            width: Width::Exact(width, 44.0),
            ..Button::new(id, words)
        };
        if key::button(&mut place(ui, at), &button).acted {
            *step = Step::Find(find);
        }
    }
}

/// Where there is no file window: the path is written here, as on "Write where it is".
fn path_row(ui: &mut Ui, area: Rect, top: f32, way: &mut Way, step: &mut Step) {
    let use_width = 90.0;
    let field_at = Rect::from_min_size(
        pos2(area.left() + BOX_SIDE, top),
        vec2(area.width() - 2.0 * BOX_SIDE - use_width - 10.0, 50.0),
    );
    let response = field::field(
        &mut place(ui, field_at),
        path::field_id(),
        &mut way.path,
        path::example(Find::File),
        path::label(Find::File),
        field_at.width(),
    );
    nav::register(ui.ctx(), path::field_id(), field_at);
    let at = Rect::from_min_size(pos2(field_at.right() + 10.0, top), vec2(use_width, 50.0));
    let id = Id::NULL.with("way-path-use");
    nav::register(ui.ctx(), id, at);
    let button = Button {
        width: Width::Exact(use_width, 50.0),
        ..Button::new(id, "Use it")
    };
    let pressed = key::button(&mut place(ui, at), &button).acted;
    let entered = response.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
    let typed = way.path.trim();
    if (pressed || entered) && !typed.is_empty() {
        if std::path::Path::new(typed).is_absolute() {
            *step = Step::Path(Find::File, typed.into());
        } else {
            way.note = Some(path::WHOLE_PATH.to_string());
        }
    }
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
        Taken::Files => Step::Files,
    }
}
