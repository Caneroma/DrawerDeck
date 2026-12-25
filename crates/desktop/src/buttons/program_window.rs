//! "Choose a program" over the whole window:
//! the programs open right now, then all of them from A to Z, found by typing,
//! and "Find a file" for one that is not listed.

use std::path::PathBuf;

use deck_host::programs::Program;
use eframe::egui::{self, Align2, Id, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};

use super::grid;
use super::overlay::{self, Search, TOP_GAP, TOP_HEIGHT};
use super::programs::{self, Programs};
use super::widgets;
use crate::look::colors::{LINE, PANEL, SOFT, TEXT, WARN_FILL};
use crate::look::field::{self, FIELD_HEIGHT};
use crate::look::fonts;
use crate::look::key::{self, Button, Width};

const CORNER: f32 = 20.0;
const PADDING: egui::Vec2 = vec2(24.0, 22.0);
const SEARCH_WIDTH: f32 = 300.0;
/// The room at the window's sides and at its top and bottom.
const WIDTH: f32 = 900.0;
const SIDE_MARGIN: (f32, f32) = (40.0, 150.0);
const TOP_MARGIN: f32 = 40.0;
/// A heading, the gaps under it and above the next one.
const HEADING: f32 = 17.3;
const ABOVE_HEADING: f32 = 2.0;
const GAP: f32 = 14.0;
const TILE_GAP: f32 = 10.0;
const TILE_HEIGHT: f32 = 58.0;
const BADGE: f32 = 34.0;
/// Four columns from this width on, else three.
const FOUR_FROM: f32 = 720.0;
/// The foot: a line, the room under it, and its row.
const FOOT: f32 = 63.0;

/// Where the window stands: 900 wide in the middle of a 1200 wide window.
pub fn window_rect(screen: Rect) -> Rect {
    let side = ((screen.width() - WIDTH) / 2.0).clamp(SIDE_MARGIN.0, SIDE_MARGIN.1);
    screen.shrink2(vec2(side, TOP_MARGIN))
}

/// What the window asks for this frame.
pub enum Answer {
    Stays,
    Closed,
    Chose(Box<Program>),
    /// The PC's file window.
    FindFile,
    StopWaiting,
    /// The path written where there is no file window.
    UseFile(PathBuf),
}

/// What stands at the foot besides the list.
pub struct Foot<'a> {
    pub file_window: bool,
    /// The file window is open and its answer is awaited.
    pub waiting: bool,
    /// The path written where there is no file window.
    pub path: &'a mut String,
    /// That field is to take the keyboard.
    pub focus_path: &'a mut bool,
    /// Why the chosen file cannot be used.
    pub note: Option<&'a str>,
    /// The program is chosen for a way of a switch: the ones that use the mic
    /// now are listed first.
    pub way: bool,
}

/// One entry the arrows reach: a program, by its place in the list, or the foot.
struct Entry {
    at: Rect,
    program: usize,
    /// The tile's own id: a program can stand twice, under both headings.
    id: Id,
}

/// The headings and tiles for `query`, from the top left of the list, and which
/// entry fits the query best.
fn layout(
    width: f32,
    list: &[Program],
    mic: &[usize],
    open_now: &[usize],
    query: &str,
) -> (Vec<(Rect, &'static str)>, Vec<Entry>, usize, f32) {
    let columns = if width >= FOUR_FROM { 4 } else { 3 };
    let tile = (width - (columns - 1) as f32 * TILE_GAP) / columns as f32;
    let (found, best) = programs::search(list, query);
    let searching = !query.trim().is_empty();
    let groups: Vec<(&str, Vec<usize>)> = if searching {
        vec![("Found", found)]
    } else {
        // While a way is chosen, the programs that use the mic now come first. A
        // program is listed once: the group it first stands in is the one it is in.
        let mut groups = Vec::new();
        if !mic.is_empty() {
            groups.push(("Uses the mic now", mic.to_vec()));
        }
        let open: Vec<usize> = open_now
            .iter()
            .copied()
            .filter(|program| !mic.contains(program))
            .collect();
        let rest: Vec<usize> = found
            .into_iter()
            .filter(|program| !mic.contains(program) && !open.contains(program))
            .collect();
        groups.push(("Open right now", open));
        groups.push(("All programs, A to Z", rest));
        groups
    };
    let mut headings = Vec::new();
    let mut entries = Vec::new();
    let mut top = 0.0;
    for (number, (heading, programs)) in groups.into_iter().enumerate() {
        if programs.is_empty() {
            continue;
        }
        top += ABOVE_HEADING;
        headings.push((
            Rect::from_min_size(pos2(0.0, top), vec2(width, HEADING)),
            heading,
        ));
        top += HEADING + GAP;
        for (index, program) in programs.iter().enumerate() {
            let (line, column) = (index / columns, index % columns);
            let spot = pos2(
                column as f32 * (tile + TILE_GAP),
                top + line as f32 * (TILE_HEIGHT + TILE_GAP),
            );
            entries.push(Entry {
                at: Rect::from_min_size(spot, vec2(tile, TILE_HEIGHT)),
                program: *program,
                id: Id::NULL.with(("program-tile", number, *program)),
            });
        }
        let lines = programs.len().div_ceil(columns) as f32;
        top += lines * (TILE_HEIGHT + TILE_GAP) - TILE_GAP + GAP;
    }
    let best = if searching { best.unwrap_or(0) } else { 0 };
    (headings, entries, best, (top - GAP).max(0.0))
}

/// Shows the window.
pub fn show(
    ctx: &egui::Context,
    search: &mut Search,
    programs: &mut Programs,
    foot: Foot,
) -> Answer {
    let field = Id::NULL.with("program-search");
    let fresh = search.fresh;
    let keys = search.keys(ctx, field);
    let mut answer = Answer::Stays;
    let close = overlay::dialog(
        ctx,
        Id::NULL.with("program-window"),
        window_rect(ctx.content_rect()),
        overlay::DIM,
        fresh,
        |ui, rect| {
            ui.painter().rect_filled(rect, key::corners(CORNER), PANEL);
            let inner = rect.shrink2(PADDING);
            let top = Rect::from_min_size(inner.min, vec2(inner.width(), TOP_HEIGHT));
            overlay::title(ui, top, "Choose a program");
            if overlay::close_button(ui, top, Id::NULL.with("program-close")) {
                answer = Answer::Closed;
            }
            let right = top.right() - 46.0 - TOP_GAP;
            let at = Rect::from_min_max(
                pos2(right - SEARCH_WIDTH, top.top()),
                pos2(right, top.bottom()),
            );
            let typed = search.field(ui, at, field, "Search");
            let foot_top = inner.bottom() - FOOT + 1.0;
            let body = Rect::from_min_max(
                pos2(inner.left(), top.bottom() + TOP_GAP),
                pos2(inner.right(), foot_top - GAP),
            );
            let asked = body_and_foot(ui, body, foot_top, search, programs, foot, typed, &keys);
            if !matches!(asked, Answer::Stays) {
                answer = asked;
            }
        },
    );
    match answer {
        Answer::Stays if close => Answer::Closed,
        answer => answer,
    }
}

#[allow(clippy::too_many_arguments)]
fn body_and_foot(
    ui: &mut Ui,
    body: Rect,
    foot_top: f32,
    search: &mut Search,
    programs: &mut Programs,
    foot: Foot,
    typed: bool,
    keys: &overlay::Keys,
) -> Answer {
    // Room round the list for the white frame of a tile at its edge.
    const ROOM: f32 = 6.0;
    let open_now = programs.open_now();
    let mic = if foot.way {
        programs.mic_places()
    } else {
        Vec::new()
    };
    let list = programs.list();
    let (headings, entries, best, height) =
        layout(body.width(), list, &mic, &open_now, &search.query);
    if typed || search.moved && keys.arrows.is_empty() && search.query.is_empty() {
        search.at = best;
    }
    let shared = programs::shared_names(list);
    // While another field of the window is typed in, no entry is chosen.
    let on_search = ui
        .ctx()
        .memory(|m| m.focused())
        .is_none_or(|id| id == Id::NULL.with("program-search"));
    let mut answer = Answer::Stays;

    // The foot comes after the list in the order of the arrows.
    ui.painter()
        .hline(body.x_range(), foot_top - 0.5, Stroke::new(1.0, LINE));
    let row = Rect::from_min_size(
        pos2(body.left(), foot_top + 14.0),
        vec2(body.width(), widgets::BUTTON_HEIGHT),
    );
    let chosen_place = on_search.then_some(search.at);
    let foot_button = foot_row(ui, row, chosen_place, entries.len(), foot, &mut answer);

    // The arrows go through the programs and on to the button at the foot.
    let mut rects: Vec<Rect> = entries
        .iter()
        .map(|entry| entry.at.translate(body.min.to_vec2()))
        .collect();
    rects.extend(foot_button);
    search.at = search.at.min(rects.len().saturating_sub(1));
    let before = search.at;
    for arrow in &keys.arrows {
        search.at = grid::neighbour(&rects, search.at, *arrow);
    }
    search.moved |= before != search.at;

    let area = body.expand(ROOM);
    let mut child = super::edit_parts::place(ui, area);
    child.set_clip_rect(area);
    let scroll_to = std::mem::take(&mut search.moved);
    let mut chosen: Option<usize> = None;
    egui::ScrollArea::vertical()
        .id_salt("program-list")
        .auto_shrink([false, false])
        .show(&mut child, |ui| {
            let size = vec2(body.width(), height + 2.0 * ROOM + 3.0);
            let (content, _) = ui.allocate_exact_size(size, Sense::hover());
            let origin = content.min + vec2(ROOM, ROOM);
            if entries.is_empty() {
                let words = if programs.loading() {
                    "Looking for your programs..."
                } else if search.query.trim().is_empty() {
                    "No programs found. Use Find a file."
                } else {
                    "No program of that name. Try fewer letters, or use Find a file."
                };
                ui.painter()
                    .text(origin, Align2::LEFT_TOP, words, fonts::text(15.0), SOFT);
            }
            for (at, words) in &headings {
                ui.painter().text(
                    origin + at.min.to_vec2(),
                    Align2::LEFT_TOP,
                    *words,
                    fonts::medium(15.0),
                    SOFT,
                );
            }
            for (index, entry) in entries.iter().enumerate() {
                let face = entry.at.translate(origin.to_vec2());
                let is_chosen = on_search && index == search.at;
                if is_chosen && scroll_to {
                    ui.scroll_to_rect(face.expand(ROOM), None);
                }
                // What is out of sight is not drawn, and its icon not loaded.
                if !ui.is_rect_visible(face) {
                    continue;
                }
                let program = &programs.list()[entry.program];
                let name = program.name.clone();
                let icon = program.icon.clone();
                let under = shared[entry.program].then(|| {
                    let file = program
                        .command
                        .rsplit(['/', '\\'])
                        .next()
                        .unwrap_or_default();
                    let target = program.args.last().filter(|_| cfg!(windows));
                    deck_host::programs::clean_name(target.map_or(file, String::as_str))
                });
                let texture = icon.and_then(|path| programs.icon(ui.ctx(), &path).cloned());
                if overlay::tile(ui, face, entry.id, &name, is_chosen, |painter, face| {
                    let badge = Rect::from_min_size(
                        pos2(face.left() + 12.0, face.center().y - BADGE / 2.0),
                        vec2(BADGE, BADGE),
                    );
                    widgets::badge(painter, badge, Some(&name), texture.as_ref());
                    let words = Rect::from_min_max(
                        pos2(badge.right() + 12.0, face.top()),
                        pos2(face.right() - 8.0, face.bottom()),
                    );
                    match &under {
                        Some(under) => widgets::two_lines(painter, words, &name, under),
                        None => {
                            widgets::one_line(painter, words, &name, fonts::text(15.0), TEXT);
                        }
                    }
                }) {
                    chosen = Some(entry.program);
                }
            }
        });
    if keys.enter {
        if let Some(entry) = entries.get(search.at) {
            chosen = Some(entry.program);
        } else if search.at == entries.len() && foot_button.is_some() {
            answer = Answer::FindFile;
        }
    }
    match chosen {
        Some(index) => Answer::Chose(Box::new(programs.list()[index].clone())),
        None => answer,
    }
}

/// The foot: "Find a file", or the waiting for it, or the field for a path.
/// Returns the place of the button the arrows reach, if one stands there.
fn foot_row(
    ui: &mut Ui,
    row: Rect,
    chosen: Option<usize>,
    place_in_order: usize,
    foot: Foot,
    answer: &mut Answer,
) -> Option<Rect> {
    let words = Rect::from_min_max(row.min, pos2(row.center().x + 120.0, row.max.y));
    let line = |ui: &Ui, text: &str, colour| {
        widgets::one_line(ui.painter(), words, text, fonts::text(15.0), colour);
    };
    if let Some(note) = foot.note {
        let room = Rect::from_min_max(row.min, pos2(row.right() - 170.0, row.max.y));
        widgets::wrapped(ui.painter(), room, note, WARN_FILL);
    }
    let at_right = |width: f32| {
        Rect::from_min_size(
            pos2(row.right() - width, row.top()),
            vec2(width, row.height()),
        )
    };
    if !foot.file_window {
        let button_at = at_right(90.0);
        let field_at = Rect::from_min_max(
            pos2(row.left() + 130.0, row.top()),
            pos2(button_at.left() - 10.0, row.top() + FIELD_HEIGHT),
        );
        if foot.note.is_none() {
            widgets::one_line(
                ui.painter(),
                Rect::from_min_max(row.min, pos2(field_at.left(), row.max.y)),
                "Or write its path:",
                fonts::text(15.0),
                SOFT,
            );
        }
        let response = field::field(
            &mut super::edit_parts::place(ui, field_at),
            Id::NULL.with("program-path"),
            foot.path,
            if cfg!(windows) {
                r"C:\Tools\program.exe"
            } else {
                "/home/you/program"
            },
            "Path of the program",
            field_at.width(),
        );
        if std::mem::take(foot.focus_path) {
            widgets::take_keyboard(ui, &response, foot.focus_path);
        }
        let button = Button {
            width: Width::Exact(button_at.width(), 44.0),
            ..Button::new(Id::NULL.with("program-use"), "Use it")
        };
        let pressed = key::button(&mut super::edit_parts::place(ui, button_at), &button).acted;
        let entered = response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if (pressed || entered) && !foot.path.trim().is_empty() {
            *answer = Answer::UseFile(PathBuf::from(foot.path.trim()));
        }
        return None;
    }
    if foot.waiting {
        if foot.note.is_none() {
            line(ui, "Choose it in the window that opened.", SOFT);
        }
        let button = Button {
            width: Width::Exact(100.0, 44.0),
            ..Button::new(Id::NULL.with("program-stop"), "Cancel")
        };
        if key::button(&mut super::edit_parts::place(ui, at_right(100.0)), &button).acted {
            *answer = Answer::StopWaiting;
        }
        return None;
    }
    if foot.note.is_none() {
        line(ui, "Not in the list?", SOFT);
    }
    let button = Button {
        picture: Some("folder-open"),
        words: Some("Find a file"),
        ..Button::new(Id::NULL.with("program-find"), "Find a file")
    };
    let width = 130.0;
    let at = at_right(width);
    let button = Button {
        width: Width::Exact(width, 44.0),
        ..button
    };
    let hit = key::button(&mut super::edit_parts::place(ui, at), &button);
    if hit.acted {
        *answer = Answer::FindFile;
    }
    if chosen == Some(place_in_order) {
        ui.painter().rect_stroke(
            at.expand(3.0),
            key::corners(14.0),
            Stroke::new(3.0, TEXT),
            StrokeKind::Outside,
        );
    }
    Some(at)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn programs(count: usize) -> Vec<Program> {
        (0..count)
            .map(|n| Program {
                name: format!("Program {n:03}"),
                ..Program::default()
            })
            .collect()
    }

    #[test]
    fn the_window_is_900_wide_in_the_middle_and_wider_than_the_smallest_window_allows_less() {
        let at = |w, h| window_rect(Rect::from_min_size(pos2(0.0, 0.0), vec2(w, h)));
        assert_eq!(
            at(1200.0, 760.0),
            Rect::from_min_size(pos2(150.0, 40.0), vec2(900.0, 680.0))
        );
        assert_eq!(
            at(1000.0, 640.0),
            Rect::from_min_size(pos2(50.0, 40.0), vec2(900.0, 560.0))
        );
        assert_eq!(at(1600.0, 900.0).left(), 150.0);
    }

    #[test]
    fn the_ones_that_use_the_mic_now_stand_first_when_a_way_is_chosen() {
        let list = programs(12);
        let (headings, entries, _, _) = layout(852.0, &list, &[7, 9], &[3, 9], "");
        let words: Vec<&str> = headings.iter().map(|(_, w)| *w).collect();
        assert_eq!(
            words,
            ["Uses the mic now", "Open right now", "All programs, A to Z"]
        );
        assert_eq!((entries[0].program, entries[1].program), (7, 9));
        assert_eq!(
            entries[2].program, 3,
            "9 uses the mic, so it is not listed twice"
        );
        // Searching shows one list, as before.
        let (headings, _, _, _) = layout(852.0, &list, &[7], &[3], "011");
        assert_eq!(headings.len(), 1);
    }

    #[test]
    fn a_program_is_listed_once_and_those_open_now_stand_over_the_rest() {
        let list = programs(12);
        let (headings, entries, best, _) = layout(852.0, &list, &[], &[3, 7], "");
        let words: Vec<&str> = headings.iter().map(|(_, w)| *w).collect();
        assert_eq!(words, ["Open right now", "All programs, A to Z"]);
        let order: Vec<usize> = entries.iter().map(|entry| entry.program).collect();
        assert_eq!(order, [3, 7, 0, 1, 2, 4, 5, 6, 8, 9, 10, 11]);
        assert_eq!((entries.len(), entries[0].program, best), (12, 3, 0));
        assert_eq!(entries[0].at.min, pos2(0.0, 33.3));
        assert_eq!(entries[0].at.width(), 205.5);
        assert!((entries[2].at.top() - 138.6).abs() < 0.1);
        let ids: std::collections::HashSet<_> = entries.iter().map(|entry| entry.id).collect();
        assert_eq!(ids.len(), entries.len(), "no program stands twice");

        let (headings, entries, best, _) = layout(852.0, &list, &[], &[3, 7], "011");
        assert_eq!(headings.len(), 1);
        assert_eq!((entries.len(), entries[0].program, best), (1, 11, 0));
        // A narrow window has three columns.
        let (_, entries, _, _) = layout(640.0, &list, &[], &[], "");
        assert!(entries[3].at.top() > entries[0].at.top());
    }
}
