//! "What should your button do?": the first page of the way. A search field
//! over everything, and while it is empty four answers and, under them,
//! several steps.
//! Typing shows what `find` finds; nothing found offers "Is it a website?" and
//! "Is it a file on this PC?". The answers that are not built yet go the old
//! way (`Step::Old`). The list scrolls. Under 900 wide the answers are compact,
//! and a narrow list stands in fewer columns.

use eframe::egui::{Color32, Id, Rect, Role, Sense, Stroke, Ui, WidgetInfo, pos2, vec2};

use super::change;
use super::choose::{self, Taken};
use super::connection::{self, Connection};
use super::find::{Found, Picture, Scope};
use super::nav;
use super::parts::{self, Card, Label, Pic, column_count, row, scrolled};
use super::results::{self, AMBER, BLUE, CYAN, GREEN};
use super::sheet::Step;
use super::steps;
use super::{Page, Tab, Way};
use crate::buttons::choices::Choice;
use crate::buttons::programs::Programs;
use crate::look::colors::{SOFT, TEXT, TRAY};
use crate::look::fonts;
use crate::look::key;
use crate::look::logos;
use crate::sections::Section;

pub const TITLE: &str = "What should your button do?";
const TITLE_SIZE: f32 = 27.0;
/// The room the X takes at the right of the title.
const TITLE_SIDE: f32 = 60.0;
/// From the title to the search field, and from the field to the list.
const TITLE_GAP: f32 = 16.0;
/// The note under the title of a program's page: 15px.
const NOTE_SIZE: f32 = 15.0;
pub const LIST_GAP: f32 = 20.0;
pub const FIELD_HEIGHT: f32 = 50.0;
const HINT: &str = "Just type it: YouTube, mute, copy ...";
const TILE_HEIGHT: f32 = 60.0;
const TILE_GAP: f32 = 11.0;
const TILE_MIN: f32 = 260.0;
const CARD_HEIGHT: f32 = 104.0;
const COMPACT_HEIGHT: f32 = 84.0;
const CARD_GAP: f32 = 14.0;
const CARD_MIN: f32 = 260.0;
/// The narrower minimum of the compact cards: two of them still fit.
const COMPACT_MIN: f32 = 220.0;
/// The answer under them.
const SMALL_HEIGHT: f32 = 72.0;
/// The line "From your connections", its key, and the chips of the connections that are on.
const CONNECTIONS_WORDS: &str = "From your connections";
const ADD_WORDS: &str = "Add a connection";
const CONNECTIONS_KEY: &str = "Connections";
const NONE_WORDS: &str =
    "Connect GitHub, your calendar or your AI chats, and their buttons appear here.";
const HEAD_HEIGHT: f32 = 36.0;
const HEAD_GAP: f32 = 10.0;
const KEY_HEIGHT: f32 = 36.0;
const ADD_WIDTH: f32 = 182.0;
const KEY_WIDTH: f32 = 150.0;
const KEY_CORNER: f32 = 14.0;
const KEY_FACE: Color32 = Color32::from_rgb(0x2A, 0x36, 0x50);
const KEY_HOVER: Color32 = Color32::from_rgb(0x34, 0x42, 0x60);
const NONE_HEIGHT: f32 = 56.0;
const CHIP_HEIGHT: f32 = 70.0;
const COMPACT_CHIP_HEIGHT: f32 = 56.0;
const CHIP_GAP: f32 = 10.0;
const CHIP_CORNER: f32 = 14.0;
const CHIP_PAD: f32 = 10.0;
/// The side of a chip: 3px under its face, a shade darker.
const CHIP_SIDE_DEPTH: f32 = 3.0;
const CHIP_FACE: Color32 = Color32::from_rgb(0x1B, 0x27, 0x40);
const CHIP_HOVER: Color32 = Color32::from_rgb(0x24, 0x32, 0x50);
const CHIP_SIDE: Color32 = Color32::from_rgb(0x12, 0x1A, 0x2C);

/// Where an answer of the first page leads: a page of the way, or the old way
/// until its page is built.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Go {
    Open,
    Sound,
    Keys,
    Pc,
    Steps,
}

impl Go {
    fn step(self) -> Step {
        match self {
            Go::Open => Step::Forward(Page::Open),
            Go::Sound => Step::Forward(Page::Sound),
            Go::Keys => Step::Forward(Page::Keys {
                only: None,
                then: None,
            }),
            Go::Pc => Step::Forward(Page::Pc),
            Go::Steps => Step::Take(Choice::Steps, Box::new(steps::fresh_form())),
        }
    }
}

/// The answers of the first page: picture, colour, title, the line under it,
/// and the page a press goes to.
const ANSWERS: [(&str, &str, &str, &str, Go); 4] = [
    (
        "rocket-launch",
        CYAN,
        "Open something",
        "A program, website, file or script",
        Go::Open,
    ),
    (
        "speaker-high",
        GREEN,
        "Sound and mic",
        "Mute, volume, music, speakers",
        Go::Sound,
    ),
    (
        "keyboard",
        BLUE,
        "Press keys for me",
        "Any shortcut, like Ctrl + C",
        Go::Keys,
    ),
    (
        "desktop",
        AMBER,
        "Control this PC",
        "Lock, sleep, AI limits, timer",
        Go::Pc,
    ),
];
/// The answer under the four, over both columns.
const STEPS: (&str, &str, &str, &str, Go) = (
    "list-numbers",
    BLUE,
    "Several steps",
    "One press, one thing after another",
    Go::Steps,
);

/// Draws the title of a page and its search field, and returns the list under
/// them. The title wraps before the X. With `one_program`, the note that a program
/// may not work in every program stands under the title. `enter` is whether Enter
/// was pressed in the field this frame.
pub fn top(
    ui: &mut Ui,
    ask: Rect,
    title: &str,
    way: &mut Way,
    hint: &str,
    one_program: bool,
) -> Rect {
    let painter = ui.painter().clone();
    let galley = painter.layout(
        title.to_owned(),
        fonts::medium(TITLE_SIZE),
        TEXT,
        ask.width() - TITLE_SIDE,
    );
    let title_height = galley.size().y;
    painter.galley(ask.left_top(), galley, TEXT);
    let mut field_top = ask.top() + title_height + TITLE_GAP;
    if one_program {
        let note = parts::experimental_galley(&painter, ask.width(), NOTE_SIZE);
        let note_top = field_top;
        field_top += note.size().y + TITLE_GAP;
        painter.galley(pos2(ask.left(), note_top), note, SOFT);
    }
    let field_id = Id::NULL.with("way-search");
    let field_at =
        Rect::from_min_size(pos2(ask.left(), field_top), vec2(ask.width(), FIELD_HEIGHT));
    if parts::search(ui, field_at, &mut way.field, field_id, hint) {
        way.field.at = 0;
    }
    // A change of a website opens with its address selected, so that the first typing replaces it.
    if std::mem::take(&mut way.select_field) {
        select_all(ui.ctx(), field_id, way.field.query.chars().count());
    }
    Rect::from_min_max(pos2(ask.left(), field_at.bottom() + LIST_GAP), ask.max)
}

/// Selects the whole text of the field `id`, when the field has been drawn.
fn select_all(ctx: &eframe::egui::Context, id: Id, chars: usize) {
    use eframe::egui::TextEdit;
    use eframe::egui::text::{CCursor, CCursorRange};
    if let Some(mut state) = TextEdit::load_state(ctx, id) {
        state.cursor.set_char_range(Some(CCursorRange::two(
            CCursor::new(0),
            CCursor::new(chars),
        )));
        state.store(ctx, id);
    }
}

/// Shows the page in `ask`, the right of the sheet inside its padding. Returns
/// what a press on it means. `compact` is the narrow window's size of cards.
pub fn show(
    ui: &mut Ui,
    ask: Rect,
    way: &mut Way,
    programs: &mut Programs,
    compact: bool,
    enter: bool,
) -> Step {
    let list = top(ui, ask, TITLE, way, HINT, false);
    if way.field.query.trim().is_empty() {
        cards(ui, list, compact)
    } else {
        results(ui, list, way, programs, enter, Scope::Everything)
    }
}

/// The four answers, and under them several steps.
fn cards(ui: &mut Ui, list: Rect, compact: bool) -> Step {
    let min = if compact { COMPACT_MIN } else { CARD_MIN };
    let columns = column_count(list.width(), 2, min, CARD_GAP);
    let (height, kind) = if compact {
        (COMPACT_HEIGHT, Card::Compact)
    } else {
        (CARD_HEIGHT, Card::Big)
    };
    scrolled(ui, list, |ui| {
        let mut step = Step::Stay;
        for (line, answers) in ANSWERS.chunks(columns).enumerate() {
            let cells = row(ui, columns, height, CARD_GAP);
            for (index, (cell, answer)) in cells.into_iter().zip(answers).enumerate() {
                let id = Id::NULL.with(("way-card", line * columns + index));
                if card(ui, cell, id, answer, kind) {
                    step = answer.4.step();
                }
            }
            ui.add_space(CARD_GAP);
        }
        let cells = row(ui, 1, SMALL_HEIGHT, CARD_GAP);
        let id = Id::NULL.with(("way-card", ANSWERS.len()));
        if card(ui, cells[0], id, &STEPS, Card::Small) {
            step = STEPS.4.step();
        }
        ui.add_space(CARD_GAP);
        let joined = connections(ui, compact);
        if step == Step::Stay { joined } else { step }
    })
}

/// The word as far as `fits`: whole, or cut with "…" at the last letter that fits.
fn cut_word(word: &str, fits: &dyn Fn(&str) -> bool) -> String {
    if fits(word) {
        return word.to_string();
    }
    let mut kept: Vec<char> = word.chars().collect();
    while !kept.is_empty() {
        kept.pop();
        let trial: String = kept.iter().collect::<String>() + "…";
        if fits(&trial) {
            return trial;
        }
    }
    "…".to_string()
}

/// A flat key of the first page: its words, and a picture before them when it has one. True when pressed.
pub(super) fn flat_key(
    ui: &mut Ui,
    at: Rect,
    id: Id,
    words: &'static str,
    picture: Option<&'static str>,
) -> bool {
    let response = ui
        .interact(at, id, Sense::click())
        .on_hover_cursor(eframe::egui::CursorIcon::PointingHand);
    nav::register(ui.ctx(), id, at);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, words));
    let painter = ui.painter();
    let face = if response.hovered() {
        KEY_HOVER
    } else {
        KEY_FACE
    };
    painter.rect_filled(at, key::corners(KEY_CORNER), face);
    if response.has_focus() {
        key::outline(painter, at, KEY_CORNER);
    }
    let font = fonts::medium(15.0);
    let galley = painter.layout_no_wrap(words.to_string(), font, TEXT);
    let icon = picture.map_or(0.0, |_| 22.0);
    let left = at.center().x - (icon + galley.size().x) / 2.0;
    if let Some(picture) = picture {
        key::picture(
            painter,
            pos2(left + 8.0, at.center().y),
            picture,
            16.0,
            TEXT,
        );
    }
    painter.galley(
        pos2(left + icon, at.center().y - galley.size().y / 2.0),
        galley,
        TEXT,
    );
    response.clicked()
}

/// One connection on the first page: its icon in a square of its colour, and its name, broken
/// between its words over up to two lines (a word too long is cut with "…"). It has a side 3px
/// under its face. True when it is pressed.
fn chip(ui: &mut Ui, at: Rect, id: Id, connection: Connection, compact: bool) -> bool {
    let response = ui
        .interact(at, id, Sense::click())
        .on_hover_cursor(eframe::egui::CursorIcon::PointingHand);
    nav::register(ui.ctx(), id, at);
    let name = connection.name();
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, name));
    let (_, picture, tint) = connection.look();
    let painter = ui.painter();
    painter.rect_filled(
        at.translate(vec2(0.0, CHIP_SIDE_DEPTH)),
        key::corners(CHIP_CORNER),
        CHIP_SIDE,
    );
    let face = if response.hovered() {
        CHIP_HOVER
    } else {
        CHIP_FACE
    };
    painter.rect_filled(at, key::corners(CHIP_CORNER), face);
    if response.has_focus() {
        key::outline(painter, at, CHIP_CORNER);
    }
    let (square_side, font_size, icon) = if compact {
        (36.0, 15.0, 18.0)
    } else {
        (42.0, 16.0, 20.0)
    };
    let square = Rect::from_min_size(
        pos2(at.left() + CHIP_PAD, at.center().y - square_side / 2.0),
        vec2(square_side, square_side),
    );
    painter.rect_filled(square, key::corners(10.0), tint.deep);
    let mark = Rect::from_center_size(square.center(), vec2(icon, icon) * 1.3);
    if !logos::draw(painter, mark, connection.id(), false) {
        key::picture(painter, square.center(), picture, icon, tint.bright);
    }
    let room = at.right() - CHIP_PAD - square.right() - CHIP_PAD;
    let font = fonts::medium(font_size);
    let fits = |text: &str| {
        painter
            .layout_no_wrap(text.to_owned(), font.clone(), TEXT)
            .size()
            .x
            <= room
    };
    // The name breaks between its words; a word too long for the chip is cut with "…".
    let text: Vec<String> = name.split(' ').map(|word| cut_word(word, &fits)).collect();
    let galley = painter.layout(text.join(" "), font, TEXT, room);
    let top = at.center().y - galley.size().y / 2.0;
    painter.galley(pos2(square.right() + CHIP_PAD, top), galley, TEXT);
    response.clicked()
}

/// The line "From your connections" with its key, then the connections that are on:
/// two in a row while there are up to three, three in a row otherwise or in the
/// compact window. With none on, one row says so and leads to Connections.
fn connections(ui: &mut Ui, compact: bool) -> Step {
    let width = ui.available_width();
    let active = connection::active_now();
    let mut step = Step::Stay;
    let head = ui
        .allocate_exact_size(vec2(width, HEAD_HEIGHT), Sense::hover())
        .0;
    let painter = ui.painter().clone();
    let heading = painter.layout_no_wrap(CONNECTIONS_WORDS.to_owned(), fonts::medium(14.0), SOFT);
    let heading_at = pos2(head.left(), head.center().y - heading.size().y / 2.0);
    let heading_end = heading_at.x + heading.size().x;
    painter.galley(heading_at, heading, SOFT);
    // The key is flat and as high as the words, centred on the line.
    let key_width = if active.is_empty() {
        KEY_WIDTH
    } else {
        ADD_WIDTH
    };
    let key = Rect::from_min_size(
        pos2(head.right() - key_width, head.center().y - KEY_HEIGHT / 2.0),
        vec2(key_width, KEY_HEIGHT),
    );
    let line_end = if active.is_empty() {
        head.right() - KEY_WIDTH - 12.0
    } else {
        key.left() - 12.0
    };
    painter.hline(
        heading_end + 12.0..=line_end.max(heading_end + 12.0),
        head.center().y,
        Stroke::new(1.0, TRAY),
    );
    if active.is_empty() {
        let row = ui
            .allocate_exact_size(vec2(width, NONE_HEIGHT), Sense::hover())
            .0;
        painter.rect_filled(row, key::corners(14.0), TRAY);
        let words = Rect::from_min_max(
            row.left_top() + vec2(16.0, 0.0),
            pos2(row.right() - KEY_WIDTH - 28.0, row.bottom()),
        );
        parts::quiet(
            &painter,
            pos2(words.left(), row.center().y - 20.0),
            NONE_WORDS,
            words.width(),
        );
        let at = Rect::from_min_size(
            pos2(
                row.right() - KEY_WIDTH - 12.0,
                row.center().y - KEY_HEIGHT / 2.0,
            ),
            vec2(KEY_WIDTH, KEY_HEIGHT),
        );
        if flat_key(
            ui,
            at,
            Id::NULL.with("way-connections-open"),
            CONNECTIONS_KEY,
            None,
        ) {
            step = Step::Section(Section::Connections);
        }
        return step;
    }
    if flat_key(
        ui,
        key,
        Id::NULL.with("way-connections-add"),
        ADD_WORDS,
        Some("plus"),
    ) {
        step = Step::Section(Section::Connections);
    }
    ui.add_space(HEAD_GAP);
    let columns = if active.len() <= 3 && !compact { 2 } else { 3 };
    let height = if compact {
        COMPACT_CHIP_HEIGHT
    } else {
        CHIP_HEIGHT
    };
    for (line, chunk) in active.chunks(columns).enumerate() {
        let cells = parts::row(ui, columns, height, CHIP_GAP);
        for (index, (cell, connection)) in cells.into_iter().zip(chunk).enumerate() {
            let id = Id::NULL.with(("way-connection", line * columns + index));
            if chip(ui, cell, id, *connection, compact) {
                step = Step::Forward(match connection {
                    // Docker's two kinds are on one list: there is no page of cards before it.
                    Connection::Docker => Page::App(deck_host::apps::Does::Project),
                    other => Page::Connection(*other),
                });
            }
        }
        ui.add_space(CHIP_GAP);
    }
    step
}

/// One answer of the first page as a card. True when it is pressed.
fn card(
    ui: &mut Ui,
    at: Rect,
    id: Id,
    answer: &(&'static str, &str, &str, &str, Go),
    kind: Card,
) -> bool {
    let (picture, colour, title, line, _) = answer;
    let words = Label {
        title,
        line: Some(line),
        key: None,
    };
    parts::card(ui, at, id, picture, colour, &words, kind)
}

/// The id of result `index` of a search, as its tile is drawn.
pub(super) fn result_id(index: usize) -> Id {
    Id::NULL.with(("way-found", index))
}

/// What the search found, as tiles. The one Enter takes has the blue frame and
/// "Enter": the first, or the one the keyboard is on. Nothing found offers two
/// more tiles.
pub(super) fn results(
    ui: &mut Ui,
    list: Rect,
    way: &mut Way,
    programs: &mut Programs,
    enter: bool,
    scope: Scope,
) -> Step {
    let query = way.field.query.clone();
    let shown: Vec<Found> = way
        .results
        .found(
            &query,
            programs.list(),
            programs.version(),
            scope,
            super::reach::now(),
        )
        .to_vec();
    if shown.is_empty() {
        return nothing_found(ui, list, way);
    }
    let count = shown.len();
    let columns = column_count(list.width(), 2, TILE_MIN, TILE_GAP);
    let focused = (0..count).find(|index| {
        ui.ctx()
            .memory(|memory| memory.has_focus(result_id(*index)))
    });
    if let Some(index) = focused {
        way.field.at = index;
    }
    let at = way.field.at.min(count - 1);
    let mut step = Step::Stay;
    let here = way.here.clone();
    if enter {
        way.inside.clone_from(&shown[at].inside);
        step = take_at(&shown[at], here.as_deref());
    }
    let mut inside = None;
    let painter = ui.painter().clone();
    let width = (list.width() - TILE_GAP * (columns as f32 - 1.0)) / columns as f32;
    let now = way.change.as_ref();
    let labels: Vec<Label> = shown
        .iter()
        .enumerate()
        .map(|(index, found)| Label {
            title: &found.title,
            line: Some(line_of(found, here.as_deref())),
            // What a stored button does already says so, also where Enter would take it.
            key: if now.is_some_and(|change| change::now_of(found, Some(change))) {
                Some("Now")
            } else {
                (index == at).then_some("Enter")
            },
        })
        .collect();
    let picked = scrolled(ui, list, |ui| {
        let mut step = Step::Stay;
        for (line, found_line) in shown.chunks(columns).enumerate() {
            let line_height = labels[line * columns..]
                .iter()
                .take(columns)
                .map(|label| parts::tile_height(&painter, label, width))
                .fold(TILE_HEIGHT, f32::max);
            let cells = row(ui, columns, line_height, TILE_GAP);
            for (column, (cell, found)) in cells.into_iter().zip(found_line).enumerate() {
                let index = line * columns + column;
                let pic = match found.picture {
                    Picture::Symbol(name) => Pic::Symbol(name),
                    Picture::Program(program) => {
                        let name = programs.list()[program].name.clone();
                        let path = programs.list()[program].picture.clone();
                        let icon = match (path, ui.is_rect_visible(cell)) {
                            (Some(path), true) => programs.icon(ui.ctx(), &path),
                            _ => None,
                        };
                        Pic::Program { name, icon }
                    }
                };
                let ring = (index == at).then_some(parts::ENTER_RING);
                if parts::tile(
                    ui,
                    cell,
                    result_id(index),
                    &labels[index],
                    pic,
                    found.colour,
                    ring,
                ) {
                    inside = Some(found.inside.clone());
                    step = take_at(found, here.as_deref());
                }
            }
            ui.add_space(TILE_GAP);
        }
        step
    });
    if let Some(inside) = inside {
        way.inside = inside;
    }
    if picked != Step::Stay {
        step = picked;
    }
    step
}

/// The step of taking a result: a button the way makes, or a page of the way.
pub(super) fn take(found: &Found) -> Step {
    match choose::took(found.clone()) {
        Taken::Here(choice, form) => Step::Take(choice, form),
        Taken::Page(page) => Step::Forward(page),
        Taken::Connections => Step::Section(Section::Connections),
        Taken::Files => Step::Files,
    }
}

/// The step of taking a result while the open deck has the Music tile `here`:
/// "Music on your deck" then leads to that tile instead of making another.
pub(super) fn take_at(found: &Found, here: Option<&str>) -> Step {
    match here {
        Some(id) if found.title == results::MUSIC_TITLE => Step::Show(id.to_string()),
        _ => take(found),
    }
}

/// The line a result shows: "Already on this deck" for the Music tile when the open
/// deck has one.
fn line_of<'a>(found: &'a Found, here: Option<&str>) -> &'a str {
    match here {
        Some(_) if found.title == results::MUSIC_TITLE => results::ALREADY_LINE,
        _ => &found.line,
    }
}

/// Nothing is called the query: two ways that are not in the search. "Is it a
/// website?" takes the query as an address; "Is it a file on this PC?" leads to
/// the folders of "What should it open?", or shows them when that page is shown.
fn nothing_found(ui: &mut Ui, list: Rect, way: &mut Way) -> Step {
    let query = way.field.query.trim().to_string();
    let shown = format!("Nothing here is called \"{query}\".");
    let painter = ui.painter().clone();
    let height = parts::quiet(&painter, list.left_top(), &shown, list.width());
    let top = list.top() + height + 16.0;
    let list = Rect::from_min_max(pos2(list.left(), top), list.max);
    let columns = column_count(list.width(), 2, TILE_MIN, TILE_GAP);
    let guess = choose::guess_address(&query);
    let website = Label {
        title: "Is it a website?",
        line: Some(&format!("Type the whole address, like {guess}")),
        key: None,
    };
    let file = Label {
        title: "Is it a file on this PC?",
        line: Some("Find it yourself"),
        key: None,
    };
    let width = (list.width() - TILE_GAP * (columns as f32 - 1.0)) / columns as f32;
    let mut step = Step::Stay;
    scrolled(ui, list, |ui| {
        let tiles = [
            (&website, "globe", BLUE, "way-website"),
            (&file, "folder", AMBER, "way-file"),
        ];
        for tile_line in tiles.chunks(columns) {
            let line_height = tile_line
                .iter()
                .map(|(label, ..)| parts::tile_height(&painter, label, width))
                .fold(TILE_HEIGHT, f32::max);
            let cells = row(ui, columns, line_height, TILE_GAP);
            for ((label, picture, colour, id), cell) in tile_line.iter().zip(cells) {
                if parts::tile(
                    ui,
                    cell,
                    Id::NULL.with(*id),
                    label,
                    Pic::Symbol(picture),
                    colour,
                    None,
                ) {
                    if *id == "way-website" {
                        way.field.query = guess.clone();
                        way.field.at = 0;
                    } else {
                        way.tab = Tab::Files;
                        way.field.query.clear();
                        way.field.at = 0;
                        if way.page() != &Page::Open {
                            step = Step::Forward(Page::Open);
                        }
                    }
                }
            }
            ui.add_space(TILE_GAP);
        }
        Step::Stay
    });
    step
}
