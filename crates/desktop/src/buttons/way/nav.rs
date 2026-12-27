//! Keyboard steering of the way's pages. Every card, tile, tab, button and the
//! search field is a stop; a frame registers the stops it draws, and the next
//! frame steers by them. Arrows go to the stop that lies that way (the rule is: along the arrow first, then the nearest one off to the side), Tab goes
//! through the stops in the order they are drawn, and typing while a stop has
//! the keyboard goes to the search field. Pure, but for the registry in the
//! context's memory.

use eframe::egui::{Context, Event, EventFilter, Id, Key, Rect};

/// Something the keyboard can stop on, with where it is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stop {
    pub id: Id,
    pub rect: Rect,
}

/// The way an arrow goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    Up,
    Down,
    Left,
    Right,
}

impl Dir {
    fn vector(self) -> (f32, f32) {
        match self {
            Dir::Up => (0.0, -1.0),
            Dir::Down => (0.0, 1.0),
            Dir::Left => (-1.0, 0.0),
            Dir::Right => (1.0, 0.0),
        }
    }
}

/// The stops drawn this frame, and the ones of the frame before (the ones that
/// are steered by).
#[derive(Clone, Default)]
struct Registry {
    now: Vec<Stop>,
    last: Vec<Stop>,
    /// The stop the keyboard goes to on the next frame.
    pending: Option<Id>,
    /// While a list has the keyboard, the only stops that are registered: what is drawn behind it is not reached.
    only: Option<Vec<Id>>,
}

fn registry_id() -> Id {
    Id::NULL.with("way-stops")
}

/// Takes the first press of `key` with no modifier held from `events`. A press
/// with a modifier is left where it is: it is a chord for the page that listens.
/// egui's own `consume_key` with no modifiers takes a chord as well.
pub fn take_plain_key(events: &mut Vec<Event>, key: Key) -> bool {
    let at = events.iter().position(|event| {
        matches!(
            event,
            Event::Key {
                key: pressed,
                pressed: true,
                modifiers,
                ..
            } if *pressed == key && modifiers.is_none()
        )
    });
    at.map(|at| events.remove(at)).is_some()
}

/// `take_plain_key` on the events of this frame.
pub fn plain_key(ctx: &Context, key: Key) -> bool {
    ctx.input_mut(|input| take_plain_key(&mut input.events, key))
}

/// Starts a frame: what was drawn last frame is what the keys steer by.
pub fn begin_frame(ctx: &Context) {
    // The keyboard mode is read before the steering takes the keys of this frame.
    crate::look::key::note_input(ctx);
    ctx.data_mut(|data| {
        let mut registry = data.get_temp::<Registry>(registry_id()).unwrap_or_default();
        registry.last = std::mem::take(&mut registry.now);
        registry.only = None;
        data.insert_temp(registry_id(), registry);
    });
}

/// Registers a stop drawn this frame, in the order it is drawn. A stop that has
/// the keyboard keeps the arrows and Tab for the way: egui's own focus moves
/// stay out of it, so that the way's steering alone decides where they go.
pub fn register(ctx: &Context, id: Id, rect: Rect) {
    let allowed = ctx
        .data(|data| data.get_temp::<Registry>(registry_id()))
        .and_then(|registry| registry.only)
        .is_none_or(|only| only.contains(&id));
    if !allowed {
        return;
    }
    if ctx.memory(|memory| memory.has_focus(id)) {
        ctx.memory_mut(|memory| {
            memory.set_focus_lock_filter(
                id,
                EventFilter {
                    tab: true,
                    horizontal_arrows: true,
                    vertical_arrows: true,
                    ..EventFilter::default()
                },
            );
        });
    }
    // Borrowed in place: the page of the pictures registers every picture of the library each frame.
    ctx.data_mut(|data| {
        data.get_temp_mut_or_default::<Registry>(registry_id())
            .now
            .push(Stop { id, rect });
    });
}

/// Only the stops `ids` are registered from now until the next frame: a list drawn over the page
/// takes the arrows and Tab for itself.
pub fn only(ctx: &Context, ids: Vec<Id>) {
    ctx.data_mut(|data| {
        data.get_temp_mut_or_default::<Registry>(registry_id()).only = Some(ids);
    });
}

/// Keeps `id` for the next frame, where the keyboard goes to it. egui moves the
/// focus itself on an arrow key in the frame the key is pressed, after the page
/// has been drawn, so the way moves the focus in the frame after.
pub fn set_pending(ctx: &Context, id: Id) {
    ctx.data_mut(|data| {
        data.get_temp_mut_or_default::<Registry>(registry_id())
            .pending = Some(id);
    });
}

/// Takes the stop kept for this frame, if there is one.
pub fn take_pending(ctx: &Context) -> Option<Id> {
    ctx.data_mut(|data| {
        data.get_temp_mut_or_default::<Registry>(registry_id())
            .pending
            .take()
    })
}

/// The stops of the last frame, in the order they were drawn.
pub fn last(ctx: &Context) -> Vec<Stop> {
    ctx.data(|data| data.get_temp::<Registry>(registry_id()))
        .map(|registry| registry.last)
        .unwrap_or_default()
}

/// The stop `from` leaves in direction `dir`, among `stops` other than `from`:
/// the nearest one that lies along the arrow, where a stop off to the side costs
/// 2.6 times its distance to the side. None when nothing lies that way.
pub fn nearest(stops: &[Stop], from: Id, dir: Dir) -> Option<Id> {
    let here = stops.iter().find(|stop| stop.id == from)?.rect;
    let (cx, cy) = (here.center().x, here.center().y);
    let (ux, uy) = dir.vector();
    let mut best: Option<(f32, Id)> = None;
    for stop in stops.iter().filter(|stop| stop.id != from) {
        let c = stop.rect.center();
        let (dx, dy) = (c.x - cx, c.y - cy);
        let along = dx * ux + dy * uy;
        if along < 6.0 {
            continue;
        }
        // Off to the side: the difference across the arrow, or for a vertical
        // arrow how far the stop lies outside the column of `here`.
        let off = if ux != 0.0 {
            dy.abs()
        } else {
            (stop.rect.left() - cx).max(cx - stop.rect.right()).max(0.0)
        };
        let score = along + off * 2.6;
        if best.is_none_or(|(d, _)| score < d) {
            best = Some((score, stop.id));
        }
    }
    best.map(|(_, id)| id)
}

/// The stop Tab goes to from `from` (None: before the first), forward or back,
/// in the order of `stops`. The order wraps at both ends.
pub fn tab_to(stops: &[Stop], from: Option<Id>, back: bool) -> Option<Id> {
    if stops.is_empty() {
        return None;
    }
    let at = from.and_then(|id| stops.iter().position(|stop| stop.id == id));
    let next = match (at, back) {
        (None, false) => 0,
        (None, true) => stops.len() - 1,
        (Some(index), false) => (index + 1) % stops.len(),
        (Some(index), true) => (index + stops.len() - 1) % stops.len(),
    };
    Some(stops[next].id)
}

#[cfg(test)]
#[path = "nav_tests.rs"]
mod tests;
