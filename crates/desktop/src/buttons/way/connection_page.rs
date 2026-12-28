//! The page of one connection (`Page::Connection`): "What should the tile show?" with
//! the connection's cards, as the approved mock-up draws them (`docs/mockups/step-36/`).
//! A card that makes its tile at once goes to "This is your button"; Release,
//! Workflow and Open a project lead to "Which project?". Back is the arrow beside
//! the title. On the left the tile is still empty, with its sentence.

use eframe::egui::{self, Color32, Id, Rect, Role, Sense, Stroke, Ui, WidgetInfo, pos2, vec2};

const HOVER_FACE: Color32 = Color32::from_rgb(0x34, 0x42, 0x60);

use super::Way;
use super::connection::{self, Card, Connection};
use super::info_hero;
use super::info_page::{self, Pick, Ready};
use super::parts::{self, Card as Kind, column_count, row, scrolled};
use super::project_pick::{self, For};
use super::sheet::Step;
use crate::buttons::choices::Choice;
use crate::look::colors::{SOFT, TEXT};
use crate::look::{fonts, key};
use deck_host::macros::info::Shows;

pub const QUESTION: &str = "What should the tile show?";
const TITLE_SIZE: f32 = 27.0;
const SUB_SIZE: f32 = 16.0;
const ARROW: f32 = 46.0;
const TITLE_SIDE: f32 = 60.0;
const SUB_TOP: f32 = 55.0;
const CARD_HEIGHT: f32 = 104.0;
const CARD_GAP: f32 = 14.0;
const CARD_MIN: f32 = 260.0;
const GROUP_GAP: f32 = 10.0;
const HEADING_HEIGHT: f32 = 22.0;
const HEADING_BELOW: f32 = 6.0;
const BACK_WORDS: &str = "Back";
const ROOM_TOP: f32 = 98.0;
const CORNER: f32 = 14.0;
/// The face of the arrow of Back: a key a shade lighter than the sheet.
const ARROW_FACE: Color32 = Color32::from_rgb(0x2A, 0x36, 0x50);
/// The tile of the left side: the size of a tile of the info page, dashed while it is empty.
const EMPTY_WORDS: &str = "Choose what it shows. It updates by itself.";
const EMPTY_APP_WORDS: &str = "Choose what a press does.";

/// What a press on the page means: the step of the card or the arrow, and whether the arrow was pressed.
pub struct Press {
    pub step: Step,
    pub back: bool,
}

/// The page, in `ask` (the whole right column). The arrow beside the title is Back.
pub fn show(ui: &mut Ui, ask: Rect, way: &mut Way, connection: Connection) -> Press {
    let title = connection.name();
    let arrow = Rect::from_min_size(ask.left_top(), vec2(ARROW, ARROW));
    let back = arrow_button(ui, arrow);
    let painter = ui.painter().clone();
    let galley = painter.layout(
        title.to_owned(),
        fonts::medium(TITLE_SIZE),
        TEXT,
        ask.width() - TITLE_SIDE,
    );
    let title_top = arrow.center().y - galley.size().y / 2.0;
    painter.galley(pos2(ask.left() + TITLE_SIDE, title_top), galley, TEXT);
    // A program's page makes buttons that do something.
    let question = if connection.does_things() {
        format!("What should it do in {title}?")
    } else {
        QUESTION.to_owned()
    };
    let sub = painter.layout(question, fonts::text(SUB_SIZE), SOFT, ask.width());
    painter.galley(pos2(ask.left(), ask.top() + SUB_TOP), sub, SOFT);
    let list = Rect::from_min_max(pos2(ask.left(), ask.top() + ROOM_TOP), ask.max);
    // A stored tile being changed has its kind marked "Now", the card that today's answer is.
    let marked = way
        .change
        .as_ref()
        .and_then(|change| change.form.info.as_ref())
        .map(|spec| connection::marked(spec.shows));
    let step = scrolled(ui, list, |ui| cards(ui, list, way, connection, marked));
    Press { step, back }
}

/// The cards of the connection, two to a row where the window has the room; a group with a
/// heading starts on its own row.
fn cards(
    ui: &mut Ui,
    list: Rect,
    way: &mut Way,
    connection: Connection,
    marked: Option<Shows>,
) -> Step {
    let columns = column_count(list.width(), 2, CARD_MIN, CARD_GAP);
    let mut step = Step::Stay;
    let mut number = 0;
    for (index, (heading, group)) in connection.groups().into_iter().enumerate() {
        if index > 0 {
            ui.add_space(GROUP_GAP);
        }
        if !heading.is_empty() {
            let (at, _) =
                ui.allocate_exact_size(vec2(ui.available_width(), HEADING_HEIGHT), Sense::hover());
            parts::heading(ui.painter(), at.left_top(), heading);
            ui.add_space(HEADING_BELOW);
        }
        for chunk in group.chunks(columns) {
            let cells = row(ui, columns, CARD_HEIGHT, CARD_GAP);
            for (cell, card) in cells.into_iter().zip(chunk) {
                let id = Id::NULL.with(("way-connection-card", number));
                number += 1;
                let (picture, colour, title, words, shows) = match card {
                    Card::Tile(ready) => (
                        ready.picture,
                        ready.colour,
                        ready.title,
                        ready.line,
                        Some(ready.shows),
                    ),
                    Card::Open => (
                        "folder-open",
                        super::results::SLATE,
                        "Open a project",
                        "Opens it in your browser",
                        None,
                    ),
                    Card::App(_) | Card::Camera => {
                        let Some(look) = super::app_pick::look_of_card(card) else {
                            continue;
                        };
                        (look.picture, look.colour, look.title, look.line, None)
                    }
                };
                let label = parts::Label {
                    title,
                    line: Some(words),
                    key: (shows.is_some() && shows == marked).then_some("Now"),
                };
                if parts::card(ui, cell, id, picture, colour, &label, Kind::Big) {
                    step = take(way, connection, card);
                }
            }
            ui.add_space(CARD_GAP);
        }
    }
    step
}

/// What a card does when it is pressed. A tile with nothing to ask is made at once
/// (its page is "This is your button"); the project cards lead to their pages.
pub fn take(way: &mut Way, connection: Connection, card: &Card) -> Step {
    let ready = match card {
        Card::Open => return project_pick::start(way, For::Open),
        Card::App(does) => return super::app_pick::take(way, *does),
        Card::Camera => return super::app_pick::take_camera(way),
        Card::Tile(ready) => ready,
    };
    match ready.shows {
        Shows::Release => return project_pick::start(way, For::Release),
        Shows::Workflow => return project_pick::start(way, For::Workflow),
        _ => {}
    }
    way.info = pick_of(ready, connection);
    match info_page::form(&way.info, "") {
        Ok(form) => Step::Take(Choice::Info, Box::new(form)),
        Err(_) => Step::Stay,
    }
}

/// The answers of a card's tile: its kind, and the provider of an AI program's page.
fn pick_of(ready: &Ready, connection: Connection) -> Pick {
    Pick {
        shows: Some(ready.shows),
        provider: connection.provider().unwrap_or(0),
        ..Pick::default()
    }
}

/// The left side of the connection's page: the tile, empty and dashed, with its name
/// and the sentence under it, as the info tile's place stands.
pub fn paint_hero(ui: &mut Ui, hero: Rect, connection: Connection) {
    let tile = Rect::from_min_size(
        pos2(
            hero.center().x - info_hero::TILE_WIDTH / 2.0,
            hero.top() + info_hero::TILE_TOP,
        ),
        vec2(info_hero::TILE_WIDTH, info_hero::TILE_HEIGHT),
    );
    let painter = ui.painter().clone();
    let mut points = super::sheet::rounded_points(tile.shrink(1.0), CORNER);
    points.push(points[0]);
    painter.extend(egui::Shape::dashed_line(
        &points,
        Stroke::new(2.0, SOFT),
        8.0,
        6.0,
    ));
    let (name, picture, _) = connection.look();
    key::picture(&painter, tile.min + vec2(30.0, 28.0), picture, 28.0, TEXT);
    painter.text(
        pos2(tile.left() + 16.0, tile.bottom() - 14.0),
        egui::Align2::LEFT_BOTTOM,
        name,
        fonts::medium(15.0),
        SOFT,
    );
    let words = if connection.does_things() {
        EMPTY_APP_WORDS
    } else {
        EMPTY_WORDS
    };
    info_hero::draw_sentence_pieces(ui, hero, &[(false, words.to_string())]);
}

/// The round arrow of Back beside the title: a key of the panel, named "Back" for a screen reader.
fn arrow_button(ui: &mut Ui, at: Rect) -> bool {
    let id = Id::NULL.with("way-connection-back");
    let response = ui
        .interact(at, id, Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    super::nav::register(ui.ctx(), id, at);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, BACK_WORDS));
    let painter = ui.painter();
    let face = if response.hovered() {
        HOVER_FACE
    } else {
        ARROW_FACE
    };
    painter.rect_filled(at, key::corners(CORNER), face);
    if response.has_focus() {
        key::outline(painter, at, CORNER);
    }
    key::picture(painter, at.center(), "arrow-left", 24.0, TEXT);
    response.clicked()
}
