//! A list that grows out of its button. It is 240px
//! wide, or as wide as its button if that is wider, with 6px padding and
//! 56px entries. All decks takes two columns, 440px wide. A list too long for the
//! window scrolls inside itself; it is at most the window's height less 28px. It
//! grows from 0.92 to 1 while it fades in (spring 0.25 s), sits below its button
//! with the right edges lined up, or above it when there is no room below. It
//! closes on Esc, Tab, a press beside it, or a pick.

use eframe::egui::{
    self, Area, Color32, Id, Key as KeyCode, LayerId, Order, Rect, Sense, Stroke, StrokeKind, Ui,
    emath::TSTransform, pos2, vec2,
};

use super::colors::{MARKER, PRESSED_ENTRY, SHEET, SOFT, TEXT};
use super::fonts;
use super::key::{self, corners, picture};
use super::motion;

/// The list is at least 240px wide.
pub const MIN_WIDTH: f32 = 240.0;
/// A list with two columns (All decks) is 440px wide.
pub const TWO_COLUMN_WIDTH: f32 = 440.0;
/// Each entry is 56px high.
pub const ENTRY_HEIGHT: f32 = 56.0;
/// The padding inside the list, and the gap between the button and the list.
const PADDING: f32 = 6.0;
const GAP: f32 = 6.0;
/// The gap between two columns.
const COLUMN_GAP: f32 = 6.0;
/// The room the list keeps from the window's edge.
const EDGE: f32 = 14.0;
/// A list is at most the window's height less this, and scrolls past it.
pub const WINDOW_MARGIN: f32 = 28.0;
/// How long the list takes to grow in.
const GROW_RESPONSE: f32 = 0.25;

/// One entry: a picture, a name, an optional note, and whether it is the
/// chosen one or can be chosen at all.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry<'a> {
    pub picture: Option<&'a str>,
    pub name: &'a str,
    pub note: Option<&'a str>,
    pub chosen: bool,
    pub enabled: bool,
}

/// What the list did this frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// An entry was picked. The caller closes the list.
    Picked(usize),
    /// The list closed itself: Esc, Tab or a press beside it.
    Closed,
}

/// How many entries share a row: one, or two for All decks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Columns {
    One,
    Two,
}

impl Columns {
    /// The number of columns.
    pub fn count(self) -> usize {
        match self {
            Columns::One => 1,
            Columns::Two => 2,
        }
    }

    /// The width of a list for a button `anchor_width` wide.
    pub fn width(self, anchor_width: f32) -> f32 {
        let base = match self {
            Columns::One => MIN_WIDTH,
            Columns::Two => TWO_COLUMN_WIDTH,
        };
        base.max(anchor_width)
    }
}

/// The rows needed for `count` entries in `columns`.
pub fn rows(count: usize, columns: Columns) -> usize {
    count.div_ceil(columns.count())
}

/// The height of all entries of a list, with its padding.
pub fn list_height(count: usize, columns: Columns) -> f32 {
    2.0 * PADDING + rows(count, columns) as f32 * ENTRY_HEIGHT
}

/// The height the list shows in a window `window_height` high: all of it, or the
/// window's height less `WINDOW_MARGIN` when it does not fit.
pub fn shown_height(count: usize, columns: Columns, window_height: f32) -> f32 {
    list_height(count, columns).min((window_height - WINDOW_MARGIN).max(0.0))
}

/// The largest scroll for `content` high entries seen through `viewport`.
pub fn max_scroll(content: f32, viewport: f32) -> f32 {
    (content - viewport).max(0.0)
}

/// The scroll after a wheel moved it by `delta`, kept inside the entries.
pub fn scrolled_by(offset: f32, delta: f32, content: f32, viewport: f32) -> f32 {
    (offset + delta).clamp(0.0, max_scroll(content, viewport))
}

/// The scroll that keeps the row from `top` to `bottom` (in the entries' own
/// coordinates) in view.
pub fn scrolled_to_row(offset: f32, top: f32, bottom: f32, viewport: f32) -> f32 {
    if top < offset {
        top
    } else if bottom > offset + viewport {
        bottom - viewport
    } else {
        offset
    }
}

/// The rectangle of each entry in a list at `list`, scrolled up by `offset`.
pub fn entry_rects(list: Rect, count: usize, columns: Columns, offset: f32) -> Vec<Rect> {
    let per_row = columns.count();
    let width = (list.width() - 2.0 * PADDING - COLUMN_GAP * (per_row - 1) as f32) / per_row as f32;
    (0..count)
        .map(|index| {
            let (column, row) = (index % per_row, index / per_row);
            let left = list.left() + PADDING + column as f32 * (width + COLUMN_GAP);
            let top = list.top() + PADDING + row as f32 * ENTRY_HEIGHT - offset;
            Rect::from_min_size(pos2(left, top), vec2(width, ENTRY_HEIGHT))
        })
        .collect()
}

/// The index an arrow key, Home or End moves the focus to from `current`. Entries
/// that cannot be chosen are passed over. None for other keys.
pub fn moved(current: usize, key: KeyCode, enabled: &[bool], columns: Columns) -> Option<usize> {
    let per_row = columns.count() as isize;
    let next = match key {
        KeyCode::ArrowRight => step(current, 1, enabled),
        KeyCode::ArrowLeft => step(current, -1, enabled),
        KeyCode::ArrowDown => step(current, per_row, enabled),
        KeyCode::ArrowUp => step(current, -per_row, enabled),
        KeyCode::Home => enabled.iter().position(|e| *e),
        KeyCode::End => enabled.iter().rposition(|e| *e),
        _ => return None,
    };
    Some(next.unwrap_or(current))
}

/// The first entry from `current` in `delta` steps that can be chosen, if any.
fn step(current: usize, delta: isize, enabled: &[bool]) -> Option<usize> {
    let mut index = current as isize + delta;
    while index >= 0 && (index as usize) < enabled.len() {
        if enabled[index as usize] {
            return Some(index as usize);
        }
        index += delta;
    }
    None
}

/// Where the list stands for a button at `anchor`, in a window of `screen`,
/// `height` high and `width` wide. Below the button, lined up on its right
/// edge; above it when there is no room below and more room above. A list too
/// long for its side is as high as the side, and scrolls.
pub fn place(anchor: Rect, screen: Rect, width: f32, height: f32) -> Rect {
    let below = anchor.bottom() + GAP;
    let room_below = screen.bottom() - below - EDGE;
    let room_above = anchor.top() - screen.top() - EDGE;
    let up = height > room_below && room_above > room_below;
    let height = height.min(if up { room_above } else { room_below }.max(ENTRY_HEIGHT));
    let top = if up {
        anchor.top() - GAP - height
    } else {
        below
    };
    // Lined up on the button's right edge, but never past the window's edges.
    let most_left = screen.left() + EDGE;
    let most_right = (screen.right() - EDGE - width).max(most_left);
    let left = (anchor.right() - width).clamp(most_left, most_right);
    Rect::from_min_size(pos2(left, top), vec2(width, height))
}

/// The scroll of a list, kept between frames, and the entry it last followed.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Scroll {
    offset: f32,
    followed: Option<usize>,
}

/// Shows the list for a button at `anchor` while `open`, and fades it out after
/// it closes. Returns what the user did; the caller sets `open` from it.
pub fn list(
    ui: &mut Ui,
    id: Id,
    anchor: Rect,
    entries: &[Entry],
    open: bool,
    columns: Columns,
) -> Option<Event> {
    let grow = motion::spring(ui, id.with("grow"), f32::from(open), 1.0, GROW_RESPONSE);
    if !open && grow <= 0.001 {
        return None;
    }
    let screen = ui.ctx().content_rect();
    let width = columns.width(anchor.width());
    let height = shown_height(entries.len(), columns, screen.height());
    let rect = place(anchor, screen, width, height);
    let interactive = open;

    // A layer under the list takes a press beside it, which only closes the list.
    let mut closed_beside = false;
    if interactive {
        // egui keeps the order two layers had when they were last pressed, so the list is
        // tied above the catching layer, or a list opened again would lie under it.
        ui.ctx().set_sublayer(
            LayerId::new(Order::Foreground, id.with("catch")),
            LayerId::new(Order::Foreground, id),
        );
        Area::new(id.with("catch"))
            .order(Order::Foreground)
            .fixed_pos(screen.min)
            .show(ui.ctx(), |ui| {
                let response = ui.allocate_rect(screen, Sense::click());
                closed_beside = response.clicked_by(egui::PointerButton::Primary);
            });
    }

    let scale = 0.92 + 0.08 * grow;
    let origin = pos2(
        anchor.center().x,
        if up(rect, anchor) {
            rect.bottom()
        } else {
            rect.top()
        },
    );
    let transform = TSTransform::new(origin.to_vec2() * (1.0 - scale), scale);
    let picked = Area::new(id)
        .order(Order::Foreground)
        .fixed_pos(rect.min)
        .show(ui.ctx(), |ui| {
            ui.set_max_size(rect.size());
            ui.with_visual_transform(transform, |ui| {
                paint_list(ui, id, rect, entries, grow, interactive, columns)
            })
            .inner
        })
        .inner;
    if picked.is_some() {
        return picked;
    }
    if closed_beside || (interactive && closes_by_key(ui)) {
        return Some(Event::Closed);
    }
    None
}

fn up(rect: Rect, anchor: Rect) -> bool {
    rect.top() < anchor.top()
}

/// Esc and Tab close the list from anywhere in it.
fn closes_by_key(ui: &Ui) -> bool {
    ui.input(|i| i.key_pressed(KeyCode::Escape) || i.key_pressed(KeyCode::Tab))
}

/// Draws the panel and its entries, scrolls them, and runs their presses and
/// arrow keys.
fn paint_list(
    ui: &mut Ui,
    id: Id,
    rect: Rect,
    entries: &[Entry],
    grow: f32,
    interactive: bool,
    columns: Columns,
) -> Option<Event> {
    let painter = ui.painter().clone();
    let alpha = grow.clamp(0.0, 1.0);
    painter.rect_filled(rect, corners(16.0), with_alpha(SHEET, alpha));
    let viewport = rect.shrink(PADDING);
    let content = rows(entries.len(), columns) as f32 * ENTRY_HEIGHT;
    let scroll_id = id.with("scroll");
    let mut scroll: Scroll = ui.ctx().data(|d| d.get_temp(scroll_id)).unwrap_or_default();
    let enabled: Vec<bool> = entries.iter().map(|e| e.enabled).collect();

    // The focus starts on the chosen entry, or the first one that can be chosen.
    let ids: Vec<Id> = (0..entries.len()).map(|i| id.with(("entry", i))).collect();
    let start = entries
        .iter()
        .position(|e| e.chosen)
        .or_else(|| entries.iter().position(|e| e.enabled));
    let focused = ids
        .iter()
        .position(|id| ui.ctx().memory(|m| m.has_focus(*id)));
    // While it is open and no entry has the focus, the chosen one (or the first) gets it.
    if interactive
        && focused.is_none()
        && let Some(index) = start
    {
        ui.ctx().memory_mut(|m| m.request_focus(ids[index]));
    }
    if interactive && let Some(current) = focused {
        let next = ui.input(|i| {
            i.events.iter().find_map(|e| match e {
                egui::Event::Key {
                    key, pressed: true, ..
                } => moved(current, *key, &enabled, columns),
                _ => None,
            })
        });
        if let Some(next) = next.filter(|n| *n != current) {
            ui.ctx().memory_mut(|m| m.request_focus(ids[next]));
        }
    }

    // The wheel scrolls the list while the pointer is over it.
    if interactive && ui.rect_contains_pointer(rect) {
        let wheel = ui.input(|i| i.smooth_scroll_delta.y);
        scroll.offset = scrolled_by(scroll.offset, -wheel, content, viewport.height());
    }
    // The entry with the focus is brought into view when the focus moves to it.
    let shown = focused.or(start);
    if let Some(index) = shown.filter(|index| Some(*index) != scroll.followed) {
        let top = (index / columns.count()) as f32 * ENTRY_HEIGHT;
        scroll.offset = scrolled_to_row(scroll.offset, top, top + ENTRY_HEIGHT, viewport.height());
        scroll.followed = Some(index);
    }
    scroll.offset = scroll
        .offset
        .clamp(0.0, max_scroll(content, viewport.height()));
    ui.ctx().data_mut(|d| d.insert_temp(scroll_id, scroll));

    let rows = entry_rects(rect, entries.len(), columns, scroll.offset);
    let clipped = painter.with_clip_rect(viewport);
    let mut picked = None;
    for (index, (entry, row)) in entries.iter().zip(rows.iter()).enumerate() {
        // An entry scrolled out of view still takes the focus, but no pointer.
        let hit = if row.intersects(viewport) {
            row.intersect(viewport)
        } else {
            Rect::from_min_size(viewport.min, vec2(row.width(), 0.0))
        };
        let sense = if interactive && entry.enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let response = ui.interact(hit, ids[index], sense);
        key::keep_arrows(ui, &response);
        let response = if interactive && entry.enabled {
            response.on_hover_cursor(egui::CursorIcon::PointingHand)
        } else {
            response
        };
        let (acted, down) = key::press(ui, ids[index], interactive && entry.enabled, &response);
        if down {
            clipped.rect_filled(*row, corners(11.0), PRESSED_ENTRY);
        } else if entry.chosen {
            clipped.rect_filled(*row, corners(11.0), MARKER);
        }
        let ink = if entry.enabled { TEXT } else { SOFT };
        let mut x = row.left() + 10.0;
        if let Some(name) = entry.picture {
            picture(&clipped, pos2(x + 11.0, row.center().y), name, 22.0, ink);
            x += 22.0 + 10.0;
        }
        let name_font = fonts::medium(15.0);
        let name_galley = clipped.layout_no_wrap(entry.name.to_owned(), name_font, ink);
        let name_height = name_galley.size().y;
        let note = entry.note;
        let note_galley =
            note.map(|n| clipped.layout_no_wrap(n.to_owned(), fonts::text(13.0), SOFT));
        let block = name_height + note_galley.as_ref().map_or(0.0, |g| g.size().y);
        let top = row.center().y - block / 2.0;
        clipped.galley(pos2(x, top), name_galley, ink);
        if let Some(g) = note_galley {
            clipped.galley(pos2(x, top + name_height), g, SOFT);
        }
        // The entry the keyboard is on wears the frame, inside the list's edge.
        if interactive && response.has_focus() && key::keyboard_in_use(ui) {
            clipped.rect_stroke(
                *row,
                corners(11.0),
                Stroke::new(3.0, TEXT),
                StrokeKind::Inside,
            );
        }
        if entry.chosen {
            picture(
                &clipped,
                pos2(row.right() - 22.0, row.center().y),
                "check",
                22.0,
                TEXT,
            );
        }
        let name = entry.name.to_owned();
        let (enabled, chosen) = (entry.enabled, entry.chosen);
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::Role::ListBoxOption, enabled, chosen, name.clone())
        });
        if acted && interactive && entry.enabled {
            picked = Some(Event::Picked(index));
        }
    }
    picked
}

fn with_alpha(colour: Color32, alpha: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(
        colour.r(),
        colour.g(),
        colour.b(),
        (255.0 * alpha).round() as u8,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Pos2;
    use std::cell::Cell;

    #[test]
    fn it_sits_below_its_button_lined_up_on_the_right() {
        let anchor = Rect::from_min_size(pos2(340.0, 20.0), vec2(100.0, 40.0));
        let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(600.0, 400.0));
        let rect = place(anchor, screen, 240.0, 100.0);
        assert_eq!(rect.top(), anchor.bottom() + GAP);
        assert_eq!(rect.right(), anchor.right());
        assert_eq!(rect.width(), 240.0);
    }

    #[test]
    fn it_stays_inside_the_window_when_its_button_is_at_the_edge() {
        let anchor = Rect::from_min_size(pos2(20.0, 20.0), vec2(100.0, 40.0));
        let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(600.0, 400.0));
        let rect = place(anchor, screen, 240.0, 100.0);
        assert_eq!(rect.left(), EDGE);
        assert!(screen.contains_rect(rect));
    }

    #[test]
    fn it_goes_above_its_button_when_there_is_no_room_below() {
        let anchor = Rect::from_min_size(pos2(340.0, 300.0), vec2(100.0, 40.0));
        let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(600.0, 400.0));
        let rect = place(anchor, screen, 240.0, 200.0);
        assert!(rect.bottom() <= anchor.top(), "{rect:?}");
    }

    #[test]
    fn a_list_too_long_for_either_side_takes_the_larger_one_and_scrolls_in_it() {
        let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(600.0, 400.0));
        let low = Rect::from_min_size(pos2(340.0, 250.0), vec2(100.0, 40.0));
        let rect = place(low, screen, 240.0, 372.0);
        assert_eq!(rect.top(), screen.top() + EDGE - GAP);
        assert_eq!(rect.bottom(), low.top() - GAP);
        let high = Rect::from_min_size(pos2(340.0, 60.0), vec2(100.0, 40.0));
        let rect = place(high, screen, 240.0, 372.0);
        assert_eq!(rect.top(), high.bottom() + GAP);
        assert_eq!(rect.bottom(), screen.bottom() - EDGE);
    }

    #[test]
    fn one_column_is_240_wide_and_two_columns_are_440_unless_the_button_is_wider() {
        assert_eq!(Columns::One.width(100.0), 240.0);
        assert_eq!(Columns::Two.width(100.0), 440.0);
        assert_eq!(Columns::One.width(300.0), 300.0);
        assert_eq!(Columns::Two.width(500.0), 500.0);
    }

    #[test]
    fn two_columns_take_half_the_entries_each_row() {
        assert_eq!(rows(3, Columns::One), 3);
        assert_eq!(rows(3, Columns::Two), 2);
        assert_eq!(rows(4, Columns::Two), 2);
        assert_eq!(list_height(3, Columns::One), 12.0 + 3.0 * 56.0);
        assert_eq!(list_height(3, Columns::Two), 12.0 + 2.0 * 56.0);
    }

    #[test]
    fn a_long_list_is_at_most_the_window_less_28_pixels() {
        // Twenty pages in one column are 1132 px; a 760 px window shows 732 px of them.
        assert_eq!(shown_height(20, Columns::One, 760.0), 732.0);
        // Twenty pages in two columns are ten rows, 572 px, which fit; forty do not.
        assert_eq!(shown_height(20, Columns::Two, 760.0), 572.0);
        assert_eq!(shown_height(40, Columns::Two, 760.0), 732.0);
        // A short list shows all of its height.
        assert_eq!(
            shown_height(2, Columns::One, 760.0),
            list_height(2, Columns::One)
        );
    }

    #[test]
    fn scrolling_stays_inside_the_entries() {
        // 20 entries in one column are 1120 px; 720 px show, so 400 px can be scrolled.
        assert_eq!(max_scroll(1120.0, 720.0), 400.0);
        assert_eq!(max_scroll(100.0, 300.0), 0.0);
        assert_eq!(scrolled_by(0.0, -50.0, 1120.0, 720.0), 0.0);
        assert_eq!(scrolled_by(0.0, 50.0, 1120.0, 720.0), 50.0);
        assert_eq!(scrolled_by(380.0, 50.0, 1120.0, 720.0), 400.0);
    }

    #[test]
    fn the_chosen_entry_is_brought_into_view_from_above_or_below() {
        // Below the view: its bottom is the new bottom of the view.
        assert_eq!(scrolled_to_row(0.0, 560.0, 616.0, 300.0), 316.0);
        // Above the view: its top is the new top.
        assert_eq!(scrolled_to_row(400.0, 0.0, 56.0, 300.0), 0.0);
        // Already in view: nothing moves.
        assert_eq!(scrolled_to_row(100.0, 200.0, 256.0, 300.0), 100.0);
    }

    #[test]
    fn scrolled_entries_move_up_by_the_scroll() {
        let list = Rect::from_min_size(pos2(0.0, 0.0), vec2(240.0, 300.0));
        let rows = entry_rects(list, 20, Columns::One, 100.0);
        assert_eq!(rows[0].top(), 6.0 - 100.0);
        assert_eq!(rows[1].top(), 6.0 + 56.0 - 100.0);
    }

    #[test]
    fn two_columns_fill_each_row_from_the_left() {
        let list = Rect::from_min_size(pos2(0.0, 0.0), vec2(440.0, list_height(3, Columns::Two)));
        let rows = entry_rects(list, 3, Columns::Two, 0.0);
        assert_eq!(rows[0].left(), 6.0);
        assert_eq!(rows[0].width(), 211.0);
        assert_eq!(rows[1].left(), 6.0 + 211.0 + 6.0);
        assert_eq!(rows[1].right(), 440.0 - 6.0);
        assert_eq!(rows[2].left(), 6.0);
        assert_eq!(rows[2].top(), 6.0 + 56.0);
        assert!(list.contains_rect(rows[2]));
    }

    #[test]
    fn entries_are_fifty_six_pixels_and_sit_inside_the_padding() {
        let list = Rect::from_min_size(pos2(0.0, 0.0), vec2(240.0, list_height(3, Columns::One)));
        let rows = entry_rects(list, 3, Columns::One, 0.0);
        assert_eq!(rows.len(), 3);
        assert!(rows.iter().all(|r| r.height() == 56.0));
        assert_eq!(rows[0].top(), 6.0);
        assert_eq!(rows[2].bottom(), 6.0 + 3.0 * 56.0);
        assert!(list.contains_rect(rows[2]));
    }

    #[test]
    fn arrows_move_the_focus_and_stop_at_the_ends() {
        let all = [true, true, true];
        assert_eq!(moved(0, KeyCode::ArrowDown, &all, Columns::One), Some(1));
        assert_eq!(moved(2, KeyCode::ArrowDown, &all, Columns::One), Some(2));
        assert_eq!(moved(1, KeyCode::ArrowUp, &all, Columns::One), Some(0));
        assert_eq!(moved(0, KeyCode::End, &all, Columns::One), Some(2));
        assert_eq!(moved(2, KeyCode::Enter, &all, Columns::One), None);
    }

    #[test]
    fn arrows_pass_over_entries_that_cannot_be_chosen() {
        let enabled = [true, false, true, false];
        assert_eq!(
            moved(0, KeyCode::ArrowDown, &enabled, Columns::One),
            Some(2)
        );
        assert_eq!(moved(2, KeyCode::ArrowUp, &enabled, Columns::One), Some(0));
        assert_eq!(moved(0, KeyCode::ArrowUp, &enabled, Columns::One), Some(0));
        assert_eq!(moved(0, KeyCode::End, &enabled, Columns::One), Some(2));
        assert_eq!(moved(3, KeyCode::Home, &enabled, Columns::One), Some(0));
    }

    #[test]
    fn with_two_columns_up_and_down_move_a_row_and_left_and_right_one_entry() {
        let all = [true; 5];
        assert_eq!(moved(0, KeyCode::ArrowDown, &all, Columns::Two), Some(2));
        assert_eq!(moved(3, KeyCode::ArrowUp, &all, Columns::Two), Some(1));
        assert_eq!(moved(0, KeyCode::ArrowRight, &all, Columns::Two), Some(1));
        assert_eq!(moved(1, KeyCode::ArrowLeft, &all, Columns::Two), Some(0));
        // No row below the last entry: the focus stays.
        assert_eq!(moved(4, KeyCode::ArrowDown, &all, Columns::Two), Some(4));
    }

    /// A frame with a list under a button at (340, 20), in a 600 x 400 window.
    struct Screen {
        ctx: egui::Context,
        time: f64,
        events: Vec<egui::Event>,
    }

    fn anchor() -> Rect {
        Rect::from_min_size(pos2(340.0, 20.0), vec2(100.0, 40.0))
    }

    fn entries() -> Vec<Entry<'static>> {
        ["Everyday", "Stream", "Dev"]
            .iter()
            .enumerate()
            .map(|(i, name)| Entry {
                picture: None,
                name,
                note: None,
                chosen: i == 0,
                enabled: true,
            })
            .collect()
    }

    impl Screen {
        fn new() -> Self {
            let ctx = egui::Context::default();
            let mut fonts = egui::FontDefinitions::default();
            super::super::fonts::add_to(&mut fonts);
            ctx.set_fonts(fonts);
            let mut screen = Self {
                ctx,
                time: 0.0,
                events: Vec::new(),
            };
            // An area is placed from its second frame on, so the first frame is spent here.
            screen.frame(true);
            screen
        }

        /// One frame with the events queued by `send`, and the list open or not.
        fn frame(&mut self, open: bool) -> Option<Event> {
            self.time += 1.0 / 60.0;
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(600.0, 400.0))),
                time: Some(self.time),
                events: std::mem::take(&mut self.events),
                ..Default::default()
            };
            let result = Cell::new(None);
            let mut output = self.ctx.run_ui(input, |ui| {
                result.set(list(
                    ui,
                    Id::unique("list"),
                    anchor(),
                    &entries(),
                    open,
                    Columns::One,
                ));
            });
            output.textures_delta.clear();
            result.get()
        }

        fn send(&mut self, event: egui::Event) {
            self.events.push(event);
        }
    }

    fn press_at(pos: Pos2, pressed: bool) -> egui::Event {
        egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        }
    }

    fn key_press(key: KeyCode) -> egui::Event {
        egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }
    }

    /// The middle of entry `index` in the list under the test button.
    fn entry_centre(index: usize) -> Pos2 {
        let list = place(
            anchor(),
            Rect::from_min_size(pos2(0.0, 0.0), vec2(600.0, 400.0)),
            240.0,
            list_height(3, Columns::One),
        );
        entry_rects(list, 3, Columns::One, 0.0)[index].center()
    }

    #[test]
    fn a_press_on_an_entry_picks_it() {
        let mut s = Screen::new();
        s.frame(true);
        let at = entry_centre(1);
        s.send(egui::Event::PointerMoved(at));
        s.frame(true);
        s.send(press_at(at, true));
        s.frame(true);
        s.send(press_at(at, false));
        assert_eq!(s.frame(true), Some(Event::Picked(1)));
    }

    /// Presses and releases at `at`, and says what the list did.
    fn click(s: &mut Screen, at: Pos2) -> Option<Event> {
        s.send(egui::Event::PointerMoved(at));
        s.frame(true);
        s.send(press_at(at, true));
        s.frame(true);
        s.send(press_at(at, false));
        s.frame(true)
    }

    #[test]
    fn a_list_opened_again_still_takes_the_press_on_an_entry() {
        // Closed by a press beside it and by a pick, then opened again each time.
        for close_at in [pos2(20.0, 350.0), entry_centre(1)] {
            let mut s = Screen::new();
            s.frame(true);
            assert!(click(&mut s, close_at).is_some());
            for _ in 0..120 {
                s.frame(false);
            }
            s.frame(true);
            s.frame(true);
            assert_eq!(click(&mut s, entry_centre(2)), Some(Event::Picked(2)));
        }
    }

    #[test]
    fn a_press_beside_the_list_closes_it() {
        let mut s = Screen::new();
        s.frame(true);
        let beside = pos2(20.0, 350.0);
        s.send(egui::Event::PointerMoved(beside));
        s.frame(true);
        s.send(press_at(beside, true));
        s.frame(true);
        s.send(press_at(beside, false));
        assert_eq!(s.frame(true), Some(Event::Closed));
    }

    #[test]
    fn escape_and_tab_close_it() {
        for key in [KeyCode::Escape, KeyCode::Tab] {
            let mut s = Screen::new();
            s.frame(true);
            s.send(key_press(key));
            assert_eq!(s.frame(true), Some(Event::Closed), "{key:?}");
        }
    }

    #[test]
    fn arrow_keys_move_the_focus_and_enter_picks_it() {
        let mut s = Screen::new();
        s.frame(true);
        // The first frame open takes the focus to the chosen entry (the first one).
        s.frame(true);
        s.send(key_press(KeyCode::ArrowDown));
        s.frame(true);
        s.send(key_press(KeyCode::ArrowDown));
        s.frame(true);
        s.send(key_press(KeyCode::Enter));
        assert_eq!(s.frame(true), None);
        s.send(egui::Event::Key {
            key: KeyCode::Enter,
            physical_key: None,
            pressed: false,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        });
        assert_eq!(s.frame(true), Some(Event::Picked(2)));
    }

    #[test]
    fn a_closed_list_draws_nothing_once_it_has_faded_out() {
        let mut s = Screen::new();
        s.frame(true);
        for _ in 0..120 {
            s.frame(false);
        }
        assert_eq!(s.frame(false), None);
    }
}
