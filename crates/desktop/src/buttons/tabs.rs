//! The decks as tabs, like in a browser. A click opens a deck and chooses it, a
//! double click goes into its name, and a tab dragged to another place takes its
//! deck there when it is let go. New deck stands at the right end. Names that do
//! not all fit make the row scroll, with the button for all decks beside it. A
//! deck button dragged over a tab can be dropped on it (`deck.rs`).

use deck_host::macros::MacroStore;
use eframe::egui::{
    self, Align2, Color32, Id, Key, LayerId, Mesh, Order, Painter, Rect, Sense, Shape, Stroke,
    StrokeKind, Ui, UiBuilder, Vec2, pos2, vec2,
};

use super::model;
use super::{ButtonsView, Snapshot};
use crate::look::colors::{BLUE, SOFT, TAB_EDGE, TAB_FACE, TAB_SIDE, TEXT, TRAY};
use crate::look::fonts;
use crate::look::key::{self, Button, Width, corners};
use crate::look::motion::{self, EASE, Spring, Tween};
use crate::look::seg;

/// The row is 50 high: 4 inside the slot, tabs of 42, 4 inside.
pub const ROW_HEIGHT: f32 = 50.0;
const PAD: f32 = 4.0;
const TAB_HEIGHT: f32 = 42.0;
const TAB_GAP: f32 = 4.0;
const TAB_CORNER: f32 = 11.0;
const NAME_SIZE: f32 = 15.0;
/// Each name has 14 points on both sides of its words, and no tab is narrower
/// than 72 or, in a row that scrolls, wider than 160.
const NAME_PADDING: f32 = 14.0;
const NAME_MIN: f32 = 72.0;
const NAME_MAX: f32 = 160.0;
/// The gap between the slot and the buttons beside it.
const BUTTON_GAP: f32 = 8.0;
const SQUARE: f32 = 46.0;
/// From this width of the row New deck has its words; a narrower row shows a plus.
const WORDED_FROM: f32 = 440.0;
/// The white frame of the chosen tab stands 2 points outside it.
const RING_GAP: f32 = 2.0;
/// How far the pointer moves before a tab is lifted.
const DRAG_START: f32 = 8.0;
/// A lifted tab is this many times its size, as a lifted button is.
const LIFT: f32 = 1.04;
/// The others make room in 0.24 s; a dropped tab lands on a spring.
const SHIFT_SECS: f32 = 0.24;
const LAND_RESPONSE: f32 = 0.34;
/// Near the row's ends a drag scrolls it, by this much a frame.
const EDGE_ZONE: f32 = 36.0;
const SCROLL_STEP: f32 = 8.0;
/// The fade at each end that has more names behind it, and how much of the
/// neighbour stays in view beside the open deck.
const FADE: f32 = 28.0;
const PEEK: f32 = 44.0;

/// A tab being dragged: its deck, where the pointer was pressed and how far
/// into the tab, and, once lifted, where its left edge is among the names.
#[derive(Clone, Debug)]
pub struct TabDrag {
    name: String,
    press: f32,
    grab: f32,
    lifted: bool,
    left: f32,
    to: usize,
}

/// What the row keeps between frames.
#[derive(Default)]
pub struct Tabs {
    drag: Option<TabDrag>,
    /// The part of each tab that showed last, for a button dropped on it.
    rects: Vec<(String, Rect)>,
    slot: Option<Rect>,
    /// Where the scroll of a crowded row is heading, and the deck it last showed.
    scroll: f32,
    followed: Option<String>,
    /// The tab that was let go and is springing home.
    landing: Option<String>,
    /// The names do not all fit, so All decks stands beside the row.
    pub crowded: bool,
}

impl Tabs {
    /// A tab is lifted.
    pub fn dragging(&self) -> bool {
        self.drag.as_ref().is_some_and(|drag| drag.lifted)
    }

    /// The deck whose tab is under `at`.
    pub fn under(&self, at: egui::Pos2) -> Option<&str> {
        self.rects
            .iter()
            .find(|(_, rect)| rect.contains(at))
            .map(|(name, _)| name.as_str())
    }

    /// A held tab keeps its deck when the deck is renamed.
    pub fn renamed(&mut self, from: &str, to: &str) {
        if let Some(drag) = self.drag.as_mut().filter(|drag| drag.name == from) {
            drag.name = to.to_string();
        }
    }

    /// The row brings the open deck into view again, after it was scrolled away.
    pub fn show_open(&mut self) {
        self.followed = None;
    }

    /// The slot the tabs stand in.
    pub fn slot(&self) -> Option<Rect> {
        self.slot
    }
}

pub fn tab_id(name: &str) -> Id {
    Id::NULL.with(("deck-tab", name))
}

pub fn new_deck_id() -> Id {
    Id::NULL.with("deck-new")
}

pub fn all_decks_id() -> Id {
    Id::NULL.with("deck-all")
}

/// The widths of the tabs in a slot `inner` wide, and whether they are crowded:
/// equal shares, where a longer name takes what it needs from the others, or,
/// when they do not all fit, each its own width in a row that scrolls.
pub fn widths(words: &[f32], inner: f32) -> (Vec<f32>, bool) {
    let gaps = TAB_GAP * words.len().saturating_sub(1) as f32;
    let needs: Vec<f32> = words
        .iter()
        .map(|w| (w + 2.0 * NAME_PADDING).clamp(NAME_MIN, NAME_MAX))
        .collect();
    match seg::shares(&needs, inner - gaps, 0.0) {
        Some(shared) => (shared, false),
        None => (needs, true),
    }
}

/// The left edge of each tab of the given widths.
fn lefts_of(widths: &[f32]) -> Vec<f32> {
    let mut at = 0.0;
    widths
        .iter()
        .map(|width| {
            let left = at;
            at += width + TAB_GAP;
            left
        })
        .collect()
}

/// The place a tab dragged by `dx` from `from` lands at. Going right, the
/// dragged tab's right edge decides: every later tab whose middle is left of it
/// makes room. Going left, its left edge decides. Past an end it lands there.
pub fn drop_index(lefts: &[f32], widths: &[f32], from: usize, dx: f32) -> usize {
    let middle = |index: usize| lefts[index] + widths[index] / 2.0;
    if dx >= 0.0 {
        let right_edge = lefts[from] + widths[from] + dx;
        let passed = (from + 1..lefts.len())
            .filter(|&index| middle(index) < right_edge)
            .count();
        from + passed
    } else {
        let left_edge = lefts[from] + dx;
        let passed = (0..from).filter(|&index| middle(index) > left_edge).count();
        from - passed
    }
}

/// The scroll that keeps the tab from `x` to `x + w` in view, with `PEEK` of its
/// neighbour on each side. When all three do not fit, the tab's start shows.
fn scrolled_to_show(offset: f32, x: f32, w: f32, viewport: f32, content: f32) -> f32 {
    let least = x + w + PEEK - viewport;
    let most = x - PEEK;
    offset
        .max(least)
        .min(most)
        .clamp(0.0, (content - viewport).max(0.0))
}

/// The open deck's tab, raised: its side under it and the light inside its top.
fn raised(painter: &Painter, rect: Rect) {
    painter.rect_filled(
        rect.translate(vec2(0.0, 3.0)),
        corners(TAB_CORNER),
        TAB_SIDE,
    );
    painter.rect_filled(rect, corners(TAB_CORNER), TAB_EDGE);
    let below = Rect::from_min_max(rect.min + vec2(0.0, 1.0), rect.max);
    painter.rect_filled(below, corners(TAB_CORNER), TAB_FACE);
}

/// The white frame of the chosen tab.
fn ring(painter: &Painter, rect: Rect) {
    painter.rect_stroke(
        rect.expand(RING_GAP),
        corners(TAB_CORNER + RING_GAP),
        Stroke::new(3.0, TEXT),
        StrokeKind::Outside,
    );
}

fn name_words(painter: &Painter, rect: Rect, name: &str, colour: Color32) {
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        name,
        fonts::medium(NAME_SIZE),
        colour,
    );
}

/// A strip from the slot's colour at the end to nothing, over `rect`.
fn fade(painter: &Painter, rect: Rect, at_left: bool) {
    let clear = Color32::from_rgba_unmultiplied(TRAY.r(), TRAY.g(), TRAY.b(), 0);
    let (near, far) = if at_left {
        (rect.left(), rect.right())
    } else {
        (rect.right(), rect.left())
    };
    let mut mesh = Mesh::default();
    mesh.colored_vertex(pos2(near, rect.top()), TRAY);
    mesh.colored_vertex(pos2(near, rect.bottom()), TRAY);
    mesh.colored_vertex(pos2(far, rect.top()), clear);
    mesh.colored_vertex(pos2(far, rect.bottom()), clear);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 3, 2);
    painter.add(Shape::mesh(mesh));
}

/// What a press on the row asked for, done after it is drawn.
#[derive(Default)]
struct Asked {
    open: Option<String>,
    rename: Option<String>,
    pressed: Option<TabDrag>,
    new_deck: Option<Rect>,
    all_decks: Option<Rect>,
}

impl ButtonsView {
    /// The row in `area`: the tabs, All decks when they are crowded, and New deck.
    /// `ring` draws the white frame round the open deck's tab.
    pub(crate) fn tab_row(
        &mut self,
        ui: &mut Ui,
        area: Rect,
        snap: &Snapshot,
        store: &MacroStore,
        with_ring: bool,
    ) {
        let names = self.order.clone();
        let mut asked = Asked::default();

        // New deck first, from the right: the tabs take what is left.
        let worded = area.width() >= WORDED_FROM;
        let new_width = if worded {
            let words =
                ui.painter()
                    .layout_no_wrap("New deck".to_owned(), fonts::medium(NAME_SIZE), TEXT);
            16.0 + 20.0 + 8.0 + words.size().x + 16.0
        } else {
            SQUARE
        };
        let words: Vec<f32> = names
            .iter()
            .map(|name| {
                ui.painter()
                    .layout_no_wrap(name.clone(), fonts::medium(NAME_SIZE), TEXT)
                    .size()
                    .x
            })
            .collect();
        let mut slot_width = area.width() - new_width - BUTTON_GAP;
        let (mut tab_widths, mut crowded) = widths(&words, slot_width - 2.0 * PAD);
        if crowded {
            slot_width -= SQUARE + BUTTON_GAP;
            (tab_widths, crowded) = widths(&words, slot_width - 2.0 * PAD);
        }
        self.tabs.crowded = crowded;

        if names.is_empty() {
            self.tabs = Tabs::default();
            self.all_decks = None;
        } else {
            let slot = Rect::from_min_size(area.min, vec2(slot_width, ROW_HEIGHT));
            self.tabs.slot = Some(slot);
            self.draw_tabs(ui, slot, &names, &tab_widths, with_ring, &mut asked);
        }

        // The buttons stand a point lower than the slot, their faces in its middle.
        let new_at = Rect::from_min_size(
            pos2(area.right() - new_width, area.top() + 1.0),
            vec2(new_width, ROW_HEIGHT - 2.0),
        );
        let new_deck = Button {
            picture: Some("plus"),
            words: worded.then_some("New deck"),
            width: if worded { Width::Fit } else { Width::Square },
            ..Button::new(new_deck_id(), "New deck")
        };
        ui.scope_builder(UiBuilder::new().max_rect(new_at), |ui| {
            let hit = key::button(ui, &new_deck);
            key::keep_arrows(ui, &hit.response);
            if hit.acted {
                asked.new_deck = Some(hit.response.rect);
            }
        });
        if crowded {
            let at = Rect::from_min_size(
                pos2(new_at.left() - BUTTON_GAP - SQUARE, new_at.top()),
                vec2(SQUARE, new_at.height()),
            );
            let all = Button {
                picture: Some("squares-four"),
                width: Width::Square,
                words: None,
                ..Button::new(all_decks_id(), model::ALL_DECKS)
            };
            ui.scope_builder(UiBuilder::new().max_rect(at), |ui| {
                let hit = key::button(ui, &all);
                key::keep_arrows(ui, &hit.response);
                if hit.acted {
                    asked.all_decks = Some(hit.response.rect);
                }
            });
        }

        if let Some(name) = asked.open {
            self.open_page(name.clone());
            ui.ctx().memory_mut(|m| m.request_focus(tab_id(&name)));
        }
        if let Some(name) = asked.rename {
            self.open_page(name);
            self.keyboard.focus_name = true;
        }
        if let Some(drag) = asked.pressed {
            self.tabs.drag = Some(drag);
        }
        if let Some(anchor) = asked.new_deck {
            self.new_deck_menu = Some(anchor);
        }
        if let Some(anchor) = asked.all_decks {
            self.all_decks = Some(anchor);
        }
        self.drag_tab(ui, &names, &tab_widths, snap, store);
        self.all_decks_list(ui, snap);
        self.new_deck_choice(ui);
    }

    fn draw_tabs(
        &mut self,
        ui: &mut Ui,
        slot: Rect,
        names: &[String],
        tab_widths: &[f32],
        with_ring: bool,
        asked: &mut Asked,
    ) {
        let painter = ui.painter().clone();
        painter.rect_filled(slot, corners(14.0), TRAY);
        let inner = slot.shrink(PAD);
        let lefts = lefts_of(tab_widths);
        let content = lefts.last().copied().unwrap_or(0.0) + tab_widths.last().unwrap_or(&0.0);
        let open = self
            .open
            .as_ref()
            .and_then(|open| names.iter().position(|name| name == open))
            .unwrap_or(0);

        // The wheel moves a crowded row, and opening a deck that is out of view brings it in.
        let scroll_id = Id::NULL.with("deck-tabs-scroll");
        let offset = if self.tabs.crowded {
            if ui.rect_contains_pointer(slot) {
                let wheel = ui.input(|i| i.smooth_scroll_delta);
                self.tabs.scroll -= wheel.x + wheel.y;
            }
            if self.tabs.followed.as_deref() != Some(names[open].as_str()) {
                self.tabs.scroll = scrolled_to_show(
                    self.tabs.scroll,
                    lefts[open],
                    tab_widths[open],
                    inner.width(),
                    content,
                );
                self.tabs.followed = Some(names[open].clone());
            }
            self.tabs.scroll = self
                .tabs
                .scroll
                .clamp(0.0, (content - inner.width()).max(0.0));
            motion::spring(ui, scroll_id, self.tabs.scroll, 1.0, LAND_RESPONSE)
        } else {
            self.tabs.scroll = 0.0;
            0.0
        };

        // Where each tab is drawn: while one is lifted the others stand as they will.
        let dragged = self.tabs.drag.as_ref().filter(|drag| drag.lifted);
        let from = dragged.and_then(|drag| names.iter().position(|n| *n == drag.name));
        let order = match (dragged, from) {
            (Some(drag), Some(from)) => model::moved(
                &(0..names.len()).collect::<Vec<_>>(),
                from,
                drag.to.min(names.len() - 1),
            ),
            _ => (0..names.len()).collect(),
        };
        let mut places = vec![0.0; names.len()];
        let mut at = 0.0;
        for index in order {
            places[index] = at;
            at += tab_widths[index] + TAB_GAP;
        }
        let xs: Vec<f32> = (0..names.len())
            .map(|index| {
                let name = &names[index];
                let shift_id = Id::NULL.with(("deck-tab-x", name));
                if Some(index) == from {
                    let left = dragged.map_or(places[index], |drag| drag.left);
                    motion::tween(ui, shift_id, left, |_| (0.0, EASE))
                } else if self.tabs.landing.as_ref() == Some(name) {
                    let land = Id::NULL.with(("deck-tab-land", name));
                    let x = motion::spring(ui, land, places[index], 1.0, LAND_RESPONSE);
                    ui.ctx().data_mut(|d| d.insert_temp(shift_id, Tween::at(x)));
                    let rest = ui
                        .ctx()
                        .data(|d| d.get_temp::<Spring>(land))
                        .is_some_and(|spring| spring.at_rest(places[index]));
                    if rest {
                        self.tabs.landing = None;
                    }
                    x
                } else {
                    motion::tween(ui, shift_id, places[index], |_| (SHIFT_SECS, EASE))
                }
            })
            .collect();
        let rect_of = |index: usize| {
            Rect::from_min_size(
                pos2(inner.left() + xs[index] - offset, inner.top()),
                vec2(tab_widths[index], TAB_HEIGHT),
            )
        };

        let clipped = ui.painter_at(slot);
        // The frame reaches just outside the slot, so it is clipped a little wider.
        let ringed = ui.painter_at(slot.expand(RING_GAP + 4.0));
        if from != Some(open) {
            raised(&clipped, rect_of(open));
        }
        let target = self.drag.as_ref().and_then(|drag| drag.target.as_deref());
        let enabled = names.len() > 1;
        self.tabs.rects.clear();
        for (index, name) in names.iter().enumerate() {
            let rect = rect_of(index);
            let shown = rect.intersect(inner);
            if Some(index) != from {
                if target == Some(name.as_str()) {
                    clipped.rect(
                        rect,
                        corners(TAB_CORNER),
                        TAB_FACE,
                        Stroke::new(2.0, BLUE.bright),
                        StrokeKind::Inside,
                    );
                }
                let colour = if index == open { TEXT } else { SOFT };
                name_words(&clipped, rect, name, colour);
                if index == open && with_ring && shown.width() > 0.0 {
                    ring(&ringed, rect);
                }
            }
            if shown.width() <= 0.0 {
                continue;
            }
            self.tabs.rects.push((name.clone(), shown));
            // Only the open deck's tab is a stop for the Tab key: going along the
            // tabs with it would open every deck on the way.
            let sense = if index == open {
                Sense::click_and_drag()
            } else {
                Sense::CLICK | Sense::DRAG
            };
            let response = ui.interact(shown, tab_id(name), sense);
            key::keep_arrows(ui, &response);
            let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
            let label = name.clone();
            response.widget_info(|| {
                egui::WidgetInfo::selected(
                    egui::Role::RadioButton,
                    true,
                    index == open,
                    label.clone(),
                )
            });
            if response.clicked() {
                asked.open = Some(name.clone());
            }
            if response.double_clicked() {
                asked.rename = Some(name.clone());
            }
            if enabled
                && self.tabs.drag.is_none()
                && response.is_pointer_button_down_on()
                && ui.input(|i| i.pointer.primary_pressed())
                && let Some(press) = ui.input(|i| i.pointer.press_origin())
            {
                asked.pressed = Some(TabDrag {
                    name: name.clone(),
                    press: press.x,
                    grab: press.x - rect.left(),
                    lifted: false,
                    left: lefts[index],
                    to: index,
                });
            }
        }
        // Ends that have more names behind them fade into the slot.
        if self.tabs.crowded {
            if offset > 0.5 {
                let left = Rect::from_min_size(inner.min, vec2(FADE, inner.height()));
                fade(&clipped, left, true);
            }
            if offset < content - inner.width() - 0.5 {
                let right = Rect::from_min_size(
                    pos2(inner.right() - FADE, inner.top()),
                    vec2(FADE, inner.height()),
                );
                fade(&clipped, right, false);
            }
        }
        // The lifted tab lies over everything, 4% larger on its shadow.
        if let Some(index) = from {
            let rect = rect_of(index);
            let over = ui.ctx().layer_painter(LayerId::new(
                Order::Foreground,
                Id::NULL.with("deck-tab-lifted"),
            ));
            let large = Rect::from_center_size(rect.center(), rect.size() * LIFT);
            over.rect_filled(
                large.translate(Vec2::new(0.0, 6.0)),
                corners(16.0),
                Color32::from_black_alpha(110),
            );
            raised(&over, large);
            name_words(&over, large, &names[index], TEXT);
            ring(&over, large);
        }
    }

    /// Lifts a pressed tab from 8 points on, takes it along, and writes the new
    /// order once when it is let go. Esc puts it back.
    fn drag_tab(
        &mut self,
        ui: &mut Ui,
        names: &[String],
        tab_widths: &[f32],
        snap: &Snapshot,
        store: &MacroStore,
    ) {
        let Some(slot) = self.tabs.slot else {
            return;
        };
        let inner = slot.shrink(PAD);
        let (pointer, down, escape) = ui.input(|i| {
            (
                i.pointer.latest_pos(),
                i.pointer.primary_down(),
                i.key_pressed(Key::Escape),
            )
        });
        // A button held over the row scrolls it at its ends, so that it can reach every deck.
        let held_over = self.drag.as_ref().is_some_and(|drag| drag.lifted)
            && pointer.is_some_and(|p| slot.contains(p));
        if let Some(p) = pointer
            && self.tabs.crowded
            && (held_over || self.tabs.dragging())
        {
            if p.x < inner.left() + EDGE_ZONE {
                self.tabs.scroll -= SCROLL_STEP;
                ui.ctx().request_repaint();
            } else if p.x > inner.right() - EDGE_ZONE {
                self.tabs.scroll += SCROLL_STEP;
                ui.ctx().request_repaint();
            }
        }
        let Some(mut drag) = self.tabs.drag.take() else {
            return;
        };
        // The deck it came from may be gone or have moved by a change made elsewhere.
        let Some(from) = names.iter().position(|name| *name == drag.name) else {
            return;
        };
        if down && !escape {
            if let Some(p) = pointer {
                if !drag.lifted && (p.x - drag.press).abs() >= DRAG_START {
                    drag.lifted = true;
                    self.open_page(drag.name.clone());
                    ui.ctx().memory_mut(|m| m.request_focus(tab_id(&drag.name)));
                }
                if drag.lifted {
                    let lefts = lefts_of(tab_widths);
                    let content = lefts[lefts.len() - 1] + tab_widths[tab_widths.len() - 1];
                    let free = p.x - drag.grab - inner.left() + self.tabs.scroll;
                    // Past an end of the names it gives a third of the way.
                    let most = content - tab_widths[from];
                    drag.left = if free < 0.0 {
                        free / 3.0
                    } else if free > most {
                        most + (free - most) / 3.0
                    } else {
                        free
                    };
                    drag.to = drop_index(&lefts, tab_widths, from, free - lefts[from]);
                    ui.ctx().request_repaint();
                }
            }
            self.tabs.drag = Some(drag);
            return;
        }
        if !drag.lifted {
            return;
        }
        let to = if escape { from } else { drag.to };
        if to != from {
            self.move_page(store, snap, from, to);
        }
        let now = ui.input(|i| i.time);
        let land = Id::NULL.with(("deck-tab-land", &drag.name));
        ui.ctx()
            .data_mut(|d| d.insert_temp(land, Spring::resting(drag.left, now)));
        self.tabs.landing = Some(drag.name);
        ui.ctx().request_repaint();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tabs_share_the_row_equally_while_every_name_fits_its_share() {
        let (widths, crowded) = widths(&[60.0, 45.0, 25.0], 402.9);
        assert!(!crowded);
        for width in widths {
            assert!((width - (402.9 - 8.0) / 3.0).abs() < 0.001);
        }
    }

    #[test]
    fn a_name_longer_than_an_equal_share_takes_more_while_all_of_them_still_fit() {
        // Three tabs at 1000 x 640: an equal share is 92.7 and the first name needs 95.
        let (widths, crowded) = widths(&[67.0, 53.0, 28.0], 286.0);
        assert!(!crowded);
        assert_eq!(widths, vec![95.0, 91.5, 91.5]);
    }

    #[test]
    fn names_that_do_not_all_fit_take_their_own_widths_between_72_and_160() {
        let (widths, crowded) = widths(&[10.0, 60.0, 400.0], 200.0);
        assert!(crowded);
        assert_eq!(widths, vec![72.0, 88.0, 160.0]);
    }

    #[test]
    fn a_tab_dragged_past_the_middle_of_its_neighbour_lands_after_it() {
        let lefts = [0.0, 100.0, 200.0];
        let widths = [100.0; 3];
        assert_eq!(drop_index(&lefts, &widths, 0, 120.0), 1);
        assert_eq!(drop_index(&lefts, &widths, 0, 40.0), 0);
        assert_eq!(drop_index(&lefts, &widths, 2, -60.0), 1);
        assert_eq!(drop_index(&lefts, &widths, 2, -40.0), 2);
        assert_eq!(drop_index(&lefts, &widths, 0, 900.0), 2);
        assert_eq!(drop_index(&lefts, &widths, 2, -900.0), 0);
    }

    #[test]
    fn a_wide_tab_passes_a_neighbour_once_its_edge_has_passed_the_middle() {
        let lefts = [0.0, 700.0];
        let widths = [700.0, 700.0];
        assert_eq!(drop_index(&lefts, &widths, 0, 400.0), 1);
        assert_eq!(drop_index(&lefts, &widths, 0, 300.0), 0);
        assert_eq!(drop_index(&lefts, &widths, 1, -400.0), 0);
        assert_eq!(drop_index(&lefts, &widths, 1, -300.0), 1);
    }

    #[test]
    fn the_open_deck_is_kept_in_view_with_a_piece_of_its_neighbour() {
        assert_eq!(scrolled_to_show(0.0, 100.0, 100.0, 150.0, 600.0), 56.0);
        assert_eq!(scrolled_to_show(50.0, 100.0, 100.0, 300.0, 600.0), 50.0);
        assert_eq!(scrolled_to_show(500.0, 0.0, 100.0, 150.0, 600.0), 0.0);
        assert_eq!(scrolled_to_show(0.0, 590.0, 10.0, 150.0, 600.0), 450.0);
    }
}
