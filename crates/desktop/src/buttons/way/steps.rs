//! The steps of a button of several steps, as the window makes them. "What happens when
//! you press it?" is the list: a row per step with its grip (drag to move), its picture,
//! its name and a second line for its kind, and a square X that takes it out ("Undo" puts
//! it back until the next change). Alt and an arrow move the row that has the keyboard.
//! "Add a step" offers the five kinds: a program, a website, a folder, keys, a volume and a
//! wait are made on their own pages or in their row, and a script on its page. A row that
//! is clicked (or Enter) opens its page with its answer marked "Now", or its controls. "If a
//! step fails" says whether the steps after a failed one still run. Nothing here runs a
//! step: only "Try it" on the last page does.

use deck_host::macros::steps::{self as host, Action, OnFail, Step as Taken};
use deck_host::programs::OPENER;
use deck_protocol::{MacroRun, RunStepState};
use eframe::egui::{
    self, Area, Color32, Context, Event, Id, Key, LayerId, Modifiers, Order, Rect, Role, Sense, Ui,
    UiBuilder, WidgetInfo, pos2, vec2,
};

use super::change::Change;
use super::parts::{self, CARD_FACE, CARD_HOVER, CARD_SIDE};
use super::program_pick::Only;
use super::recorder::Recorder;
use super::sheet::Step;
use super::{Made, Page, Tab, Way, nav, step_form};
use crate::buttons::choices::{self, Choice};
use crate::buttons::edit_parts::place;
use crate::buttons::model::Item;
use crate::look::colors::{BLUE, DONE, RUNNING, SOFT, TEXT, TRAY};
use crate::look::fonts;
use crate::look::key::{self, Button, Width};
use crate::look::motion;
use crate::macros::model::MacroForm;

pub const TITLE: &str = "What happens when you press it?";
const LEAD: &str = "Each step waits for the one above it to finish.";
const HEADING: &str = "Steps, one after another";
const ADD: &str = "Add a step";
const UNDO: &str = "Undo";
const FAIL_HEADING: &str = "If a step fails";
pub const FAIL: [&str; 2] = ["Stop", "Go on"];
pub const FAIL_LINES: [&str; 2] = [
    "Stop: the steps after it do not run.",
    "Go on: the steps after it still run.",
];
const NONE_YET: &str = "No steps yet.";
const MOST: &str = "12 steps are the most.";
const FIRST: &str = "Add a step first.";
const NEXT: &str = "Next";
const DONE_WORDS: &str = "Done";
const LESS: &str = "Less";
const MORE: &str = "More";

const ROW_HEIGHT: f32 = 64.0;
/// The controls of an open row: a slider, or the buttons of a wait.
const OPEN_HEIGHT: f32 = 52.0;
const ROW_GAP: f32 = 8.0;
const ROW_SIDE: f32 = 0.0;
/// The grip sits this far from the row's left edge.
const GRIP_INSET: f32 = 12.0;
const GRIP_WIDTH: f32 = 30.0;
const PICTURE_SIZE: f32 = 20.0;
const NAME_SIZE: f32 = 16.0;
const LINE_SIZE: f32 = 14.0;
const SQUARE: f32 = 44.0;
const HEADING_HEIGHT: f32 = 20.0;
const HEADING_BELOW: f32 = 9.0;
const SWITCH_HEIGHT: f32 = 44.0;
const NOTE_HEIGHT: f32 = 22.0;
const GROUP_GAP: f32 = 18.0;
const LEAD_GAP: f32 = 6.0;
const ADD_WIDTH: f32 = 160.0;
const ADD_HEIGHT: f32 = 44.0;
/// The band under the rows, where "Add a step" stands: its height and the gap above it.
const ADD_BAND: f32 = ADD_HEIGHT + 10.0 + 8.0;
const ADD_GAP: f32 = 6.0;
/// The room "No steps yet." takes in the rows.
const NONE_YET_HEIGHT: f32 = 40.0;
const FOOT_BUTTON_WIDTH: f32 = 120.0;
const SLIDER_HEIGHT: f32 = 22.0;
const SLIDER_VALUE_WIDTH: f32 = 56.0;

/// The height of "If a step fails" from its heading to its line.
const FAIL_BLOCK: f32 = HEADING_HEIGHT + HEADING_BELOW + SWITCH_HEIGHT + 8.0 + NOTE_HEIGHT;
/// A window shorter than this (a 1000 by 640 one) keeps its rows: the lead sentence goes, and the note of
/// "If a step fails" stands on the heading's line.
const SHORT_WINDOW: f32 = 700.0;
const FAIL_BLOCK_SHORT: f32 = HEADING_HEIGHT + HEADING_BELOW + SWITCH_HEIGHT + 8.0;

/// A volume starts at half, and the arrows move it by this.
pub const VOLUME_START: u8 = 50;
pub const VOLUME_STEP: u8 = 2;
/// A wait starts at three seconds, and the buttons move it by one.
pub const WAIT_START: u64 = 3;

/// The kinds of step "Add a step" offers, with their pictures and the words of their lines.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Open,
    Keys,
    Volume,
    Wait,
    Script,
}

const KINDS: [(Kind, &str, &str, &str); 5] = [
    (
        Kind::Open,
        "app-window",
        "Open something",
        "A program, a website or a folder",
    ),
    (
        Kind::Keys,
        "keyboard",
        "Press keys",
        "Keys for a program or the PC",
    ),
    (Kind::Volume, "speaker-high", "Set the volume", "Of this PC"),
    (Kind::Wait, "timer", "Wait", "A pause, in seconds"),
    (
        Kind::Script,
        "file-code",
        "Run a script",
        "A script on this PC",
    ),
];

/// What a press on the list asks the way to do once the list is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Act {
    Nothing,
    /// The row at this place is clicked: its page opens, or its controls.
    Open(usize),
    /// A kind is picked from "Add a step".
    Kind(Kind),
}

/// The step being made or changed by the page the way shows over the list.
#[derive(Clone, Debug, PartialEq)]
pub struct Stepping {
    /// The row being changed; `None` for a step that is made, at the end of the list.
    pub at: Option<usize>,
    /// The answer the page starts with, which it marks "Now".
    pub marked: Option<(Choice, MacroForm)>,
}

/// The row whose controls are open: a volume's slider, or a wait's buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Open {
    id: u64,
    volume: bool,
}

/// What the list keeps between frames that the steps themselves do not hold: the
/// identity of each row, the step taken out last, a row being dragged, the open
/// controls of a row, and where "Add a step" hangs its list from.
#[derive(Debug, Default)]
pub struct Pick {
    /// The identity of each row, in the order of the steps. A row keeps its identity
    /// when another row moves, so that its focus and its drag stay with it.
    ids: Vec<u64>,
    next: u64,
    /// The step taken out last, with its identity and its place; "Undo" puts it back.
    undo: Option<(usize, u64, Taken)>,
    /// The row being dragged, and how far its grip has moved, in points.
    drag: Option<(usize, f32)>,
    /// Where the held row's place was last frame, to follow a scrolled list.
    held_base: Option<f32>,
    /// How far the list is scrolled down, in points.
    scroll: f32,
    /// A step was just added with its controls open: the list shows that row in the next frame.
    reveal: bool,
    /// How many steps the list holds, as of this frame: "Add a step" is dimmed at the most.
    count: usize,
    /// "Add a step" is open: its list hangs from this place.
    pub menu: Option<Rect>,
    /// The list of kinds is to take the keyboard when it opens.
    menu_focus: bool,
    open: Option<Open>,
}

impl Pick {
    /// Makes the identities match the steps: a new step gets a new one, a step taken
    /// away loses its own.
    fn sync(&mut self, count: usize) {
        while self.ids.len() < count {
            self.next += 1;
            self.ids.push(self.next);
        }
        self.ids.truncate(count);
        self.count = count;
    }

    /// The identity of row `index`.
    fn id_of(&self, index: usize) -> u64 {
        self.ids.get(index).copied().unwrap_or_default()
    }

    /// Whether "Undo" is offered: a step was taken out, and nothing has changed since.
    pub fn can_undo(&self) -> bool {
        self.undo.is_some()
    }

    /// Any change of the steps ends "Undo": only a removal can be undone.
    fn changed(&mut self) {
        self.undo = None;
    }

    /// Takes row `index` out of `steps`, and keeps it for "Undo".
    fn remove(&mut self, steps: &mut Vec<Taken>, index: usize) {
        self.sync(steps.len());
        let step = steps.remove(index);
        let id = self.ids.remove(index);
        self.open = self.open.filter(|open| open.id != id);
        self.undo = Some((index, id, step));
        self.count = steps.len();
    }

    /// Puts back the step taken out last, at its place.
    fn undo(&mut self, steps: &mut Vec<Taken>) {
        if let Some((index, id, step)) = self.undo.take() {
            let at = index.min(steps.len());
            steps.insert(at, step);
            self.ids.insert(at, id);
            self.count = steps.len();
        }
    }

    /// Moves row `from` to `to`; the rows between them make room.
    fn moved(&mut self, steps: &mut Vec<Taken>, from: usize, to: usize) {
        self.sync(steps.len());
        if from == to || from >= steps.len() || to >= steps.len() {
            return;
        }
        self.changed();
        let step = steps.remove(from);
        steps.insert(to, step);
        let id = self.ids.remove(from);
        self.ids.insert(to, id);
    }

    /// Adds a step at the end, with an identity of its own; returns its row.
    fn push(&mut self, steps: &mut Vec<Taken>, step: Taken) -> usize {
        self.sync(steps.len());
        self.changed();
        steps.push(step);
        self.sync(steps.len());
        steps.len() - 1
    }

    /// Opens the controls of row `index`, or closes them when they are open already.
    fn toggle_open(&mut self, steps: &[Taken], index: usize) {
        let id = self.id_of(index);
        let volume = matches!(
            steps.get(index).map(|step| &step.action),
            Some(Action::Volume { .. })
        );
        self.open = match self.open {
            Some(open) if open.id == id => None,
            _ => Some(Open { id, volume }),
        };
    }

    /// The slider of an open volume row, when it is open: the keyboard it takes.
    pub fn slider_focus(&self) -> Option<Id> {
        self.open
            .filter(|open| open.volume)
            .map(|open| slider_id(open.id))
    }

    /// The row of an open control, if that row is in `steps`.
    fn open_index(&self, steps: &[Taken]) -> Option<usize> {
        let open = self.open?;
        (0..steps.len()).find(|index| self.id_of(*index) == open.id)
    }
}

/// A stop of the keyboard in the list. While "Add a step" is open its kinds are the only stops:
/// the rows behind it are not reached by the arrows.
fn register_stop(ui: &Ui, pick: &Pick, id: Id, rect: Rect) {
    if pick.menu.is_none() {
        nav::register(ui.ctx(), id, rect);
    }
}

/// A widget of the list that has the keyboard is scrolled into view, so that a Tab, an arrow or a
/// row moved out of view brings it back.
fn keep_in_view(ui: &Ui, id: Id, rect: Rect) {
    if ui.ctx().memory(|memory| memory.has_focus(id)) {
        // The room round the list is outside its edge: the widget is kept clear of it.
        ui.scroll_to_rect(rect.expand(parts::ROOM), None);
        // The list moves on the frame after it is asked to: the next frame draws the new place.
        ui.ctx().request_repaint();
    }
}

/// The list of the steps: a scroll area at `offset`, drawn as `parts::scrolled` draws a list. The
/// offset it has after the frame is returned, so that it is kept, and a held row can move it.
fn scrolled_at(ui: &mut Ui, list: Rect, offset: f32, content: impl FnOnce(&mut Ui)) -> f32 {
    let mut child = place(ui, list.expand(parts::ROOM));
    let output = egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .vertical_scroll_offset(offset)
        .show(&mut child, |ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            ui.add_space(parts::ROOM);
            ui.horizontal(|ui| {
                ui.add_space(parts::ROOM);
                ui.vertical(|ui| {
                    ui.set_width(list.width());
                    content(ui);
                });
            });
            ui.add_space(parts::ROOM);
        });
    output.state.clamped_offset().y
}

/// The identity of row `index` of the list as the window has it: the row that has the
/// keyboard is found by it.
pub fn row_id(pick: &Pick, index: usize) -> Id {
    Id::NULL.with(("way-step", pick.id_of(index)))
}

fn slider_id(id: u64) -> Id {
    Id::NULL.with(("way-step-slider", id))
}

fn grip_id(pick: &Pick, index: usize) -> Id {
    Id::NULL.with(("way-step-grip", pick.id_of(index)))
}

fn remove_id(pick: &Pick, index: usize) -> Id {
    Id::NULL.with(("way-step-remove", pick.id_of(index)))
}

fn less_id(pick: &Pick, index: usize) -> Id {
    Id::NULL.with(("way-step-less", pick.id_of(index)))
}

fn more_id(pick: &Pick, index: usize) -> Id {
    Id::NULL.with(("way-step-more", pick.id_of(index)))
}

/// The identity of "Add a step", which the keyboard can reach.
pub fn add_id() -> Id {
    Id::NULL.with("way-step-add")
}

fn undo_id() -> Id {
    Id::NULL.with("way-step-undo")
}

pub fn fail_id() -> Id {
    Id::NULL.with("way-step-fail")
}

/// The identity of Next, which the keyboard can reach.
pub fn next_id() -> Id {
    Id::NULL.with("way-step-next")
}

/// A fresh "Several steps" form: the kind, the look of the choice, and no steps yet.
pub fn fresh_form() -> MacroForm {
    let mut form = MacroForm::default();
    let from = choices::Filled {
        name: String::new(),
        picture: "",
        colour: "",
    };
    choices::change(&mut form, &from, Choice::Steps);
    // The button is made in the colour of its card, as every other choice is.
    form.colour = choices::info(Choice::Steps).colour.to_string();
    form
}

/// The second line of a step: what kind of step it is, in the words of the list.
pub fn kind_line(step: &Taken) -> String {
    match &step.action {
        Action::Open { command, .. } if command == OPENER => "A folder".to_string(),
        Action::Open { .. } => "A program".to_string(),
        Action::Url { .. } => "A website".to_string(),
        Action::Keys { to: None, .. } => "Keys".to_string(),
        Action::Keys { to: Some(to), .. } => {
            format!("Keys for {}", host::keys_program_label(step, to))
        }
        Action::Volume { .. } => "The sound of this PC".to_string(),
        Action::Wait { .. } => "A pause".to_string(),
        Action::Script { interpreter, .. } => {
            crate::buttons::edit_model::interpreter_name(*interpreter).to_string()
        }
    }
}

/// The picture of a step's kind.
pub fn picture_of(step: &Taken) -> &'static str {
    match &step.action {
        Action::Open { command, .. } if command == OPENER => "folder",
        Action::Open { .. } => "app-window",
        Action::Url { .. } => "globe",
        Action::Keys { .. } => "keyboard",
        Action::Volume { .. } => "speaker-high",
        Action::Wait { .. } => "timer",
        Action::Script { .. } => "file-code",
    }
}

/// The name a button of several steps starts with, when its first step opens a
/// program: "Start OBS". Nothing otherwise, and the person names it.
pub fn default_name(steps: &[Taken]) -> Option<String> {
    match steps.first() {
        Some(Taken {
            program,
            action: Action::Open { .. },
            ..
        }) if !program.is_empty() => Some(format!("Start {program}")),
        _ => None,
    }
}

/// Whether Alt with an arrow is pressed this frame: the list moves a row for it, and
/// the sheet does not steer by it.
pub fn alt_arrow_pressed(ctx: &Context) -> bool {
    ctx.input(|input| {
        input.events.iter().any(|event| {
            matches!(
                event,
                Event::Key { key: Key::ArrowUp | Key::ArrowDown, pressed: true, modifiers, .. }
                    if modifiers.alt
            )
        })
    })
}

/// Shows the list in `ask`, with the question, the fail row above `foot`, and Next at
/// the right of `foot`. Returns the step of a press: Next, or nothing.
pub fn show(ui: &mut Ui, ask: Rect, foot: Rect, way: &mut Way) -> Step {
    let painter = ui.painter().clone();
    // While the list of kinds is open, only its kinds are stops of the keyboard: what is drawn behind
    // it (the fail row, the buttons of the foot) is not reached by the arrows or Tab.
    if way.steps.menu.is_some() {
        nav::only(ui.ctx(), (0..KINDS.len()).map(kind_id).collect());
    }
    let Some(made) = way.made.as_mut() else {
        return Step::Stay;
    };
    let changing = way.change.is_some();
    let pick = &mut way.steps;
    pick.sync(made.form.steps.len());
    let title = parts::title(ui, ask, TITLE);
    let short = ui.ctx().content_rect().height() < SHORT_WINDOW;
    let heading_top = if short {
        ask.top() + title + GROUP_GAP
    } else {
        let lead = painter.layout(LEAD.to_owned(), fonts::text(16.0), SOFT, ask.width());
        let lead_height = lead.size().y;
        painter.galley(pos2(ask.left(), ask.top() + title + LEAD_GAP), lead, SOFT);
        ask.top() + title + LEAD_GAP + lead_height + GROUP_GAP
    };
    let fail_block = if short { FAIL_BLOCK_SHORT } else { FAIL_BLOCK };
    let fail_top = foot.top() - 8.0 - parts::ROOM - fail_block;
    let list = Rect::from_min_max(
        pos2(ask.left(), heading_top + HEADING_HEIGHT + HEADING_BELOW),
        pos2(ask.right(), fail_top - GROUP_GAP),
    );
    parts::heading(&painter, pos2(ask.left(), heading_top), HEADING);
    let mut act = Act::Nothing;
    list_rows(ui, list, pick, made, &mut act);
    menu(ui, pick, &mut act);
    fail_row(ui, ask, fail_top, made, short);
    let mut step = Step::Stay;
    if next_button(ui, foot, made, changing) {
        if way.change.is_some() {
            // A stored button's list is stored when it is left, as Back stores it.
            step = Step::Take(Choice::Steps, Box::new(made.form.clone()));
        } else {
            // The button is named for its first step while the person has not named it.
            if made.form.label == choices::info(Choice::Steps).button {
                made.form.label = default_name(&made.form.steps).unwrap_or_default();
            }
            made.nameless = made.form.label.is_empty();
            way.name_focus = made.nameless;
            step = Step::Forward(Page::Last);
        }
    }
    match act {
        Act::Nothing => {}
        Act::Open(index) => way.open_step(index),
        Act::Kind(kind) => way.add_kind(kind),
    }
    step
}

/// The rows, and the word for no step, inside the list that scrolls. "Add a step" and "Undo" stand in
/// the band under it (`add_row`).
fn list_rows(ui: &mut Ui, area: Rect, pick: &mut Pick, made: &mut Made, act: &mut Act) {
    // "Add a step" and "Undo" stand in a band under the rows, which scroll above it, so they are in view.
    // The band follows the rows while they are few, and stays at the foot of the area once they fill it.
    let open_height = if pick.open_index(&made.form.steps).is_some() {
        OPEN_HEIGHT
    } else {
        0.0
    };
    let rows_height = if made.form.steps.is_empty() {
        NONE_YET_HEIGHT
    } else {
        made.form.steps.len() as f32 * (ROW_HEIGHT + ROW_GAP) + open_height
    };
    let band_top = (area.top() + rows_height + ADD_GAP).min(area.bottom() - ADD_BAND);
    let band = Rect::from_min_max(
        pos2(area.left(), band_top),
        pos2(area.right(), band_top + ADD_BAND),
    );
    let list = Rect::from_min_max(area.min, pos2(area.right(), band.top() - ADD_GAP));
    let steps = &mut made.form.steps;
    handle_keys(ui.ctx(), pick, steps);
    let mut removed = None;
    let mut dragged = None;
    let mut controls = None;
    let count = steps.len();
    let pitch = ROW_HEIGHT + ROW_GAP;
    let last = count.max(1) - 1;
    // A held row asks the list to move by a step; the offset is set for the next frame.
    let mut scroll_by = 0.0;
    let shown = scrolled_at(ui, list, pick.scroll, |ui| {
        if steps.is_empty() {
            let (at, _) = ui.allocate_exact_size(vec2(list.width(), 40.0), Sense::hover());
            ui.painter().text(
                at.left_center(),
                egui::Align2::LEFT_CENTER,
                NONE_YET,
                fonts::text(16.0),
                SOFT,
            );
        }
        // The row being dragged follows the grip; the rows it passes make room for it.
        let target = pick.drag.map(|(from, dy)| {
            (from as f32 + (dy / pitch).round()).clamp(0.0, last as f32) as usize
        });
        let open = pick.open_index(steps);
        for (index, step) in steps.iter().enumerate() {
            let height = ROW_HEIGHT
                + if open == Some(index) {
                    OPEN_HEIGHT
                } else {
                    0.0
                };
            let (base, _) = ui.allocate_exact_size(vec2(list.width(), height), Sense::hover());
            let held = matches!(pick.drag, Some((from, _)) if from == index);
            // The held row stays under the grip while the list moves under it: the offset follows
            // the distance the row's place has moved, however the list was scrolled.
            if held {
                if let (Some(before), Some((_, dy))) = (pick.held_base, pick.drag.as_mut()) {
                    *dy += before - base.top();
                }
                pick.held_base = Some(base.top());
            }
            let shift = match (pick.drag, target) {
                (Some((from, dy)), _) if from == index => dy,
                (Some((from, _)), Some(to)) if from < index && index <= to => -pitch,
                (Some((from, _)), Some(to)) if to <= index && index < from => pitch,
                _ => 0.0,
            };
            // The rows that make room slide there in the time of the design; the row held follows
            // the grip as it is.
            let shift = if held {
                shift
            } else {
                motion::tween(
                    ui,
                    Id::NULL.with(("way-step-shift", pick.id_of(index))),
                    shift,
                    |_| (NEIGHBOUR_SECS, motion::Curve([0.2, 0.8, 0.2, 1.0])),
                )
            };
            let at = base.translate(vec2(0.0, shift));
            // The held row is drawn over the others, and scrolls the list while it is held at the
            // foot or the top of it, moving towards that edge.
            let event = if held {
                let moving = pick.drag.map_or(0.0, |(_, dy)| dy);
                if at.bottom() > list.bottom() - EDGE && moving > 0.0 {
                    scroll_by += SCROLL_STEP;
                    ui.ctx().request_repaint();
                } else if at.top() < list.top() + EDGE && moving < 0.0 {
                    scroll_by -= SCROLL_STEP;
                    ui.ctx().request_repaint();
                }
                let mut lifted = ui.new_child(
                    UiBuilder::new()
                        .max_rect(at)
                        .layer_id(LayerId::new(Order::Tooltip, Id::NULL.with("way-step-held"))),
                );
                row(&mut lifted, at, pick, index, step, open == Some(index))
            } else {
                row(ui, at, pick, index, step, open == Some(index))
            };
            match event {
                RowEvent::None => {}
                RowEvent::Remove => removed = Some(index),
                RowEvent::Open => *act = Act::Open(index),
                RowEvent::Drag(event) => dragged = Some((index, event)),
                RowEvent::Percent(percent) => controls = Some((index, Set::Percent(percent))),
                RowEvent::Seconds(seconds) => controls = Some((index, Set::Seconds(seconds))),
            }
            ui.add_space(ROW_GAP);
        }
    });
    pick.reveal = false;
    pick.scroll = (shown + scroll_by).max(0.0);
    // A list with rows above or below its window shows a soft edge there, and none where it is at its end.
    let content = steps.len() as f32 * pitch
        + if pick.open_index(steps).is_some() {
            OPEN_HEIGHT
        } else {
            0.0
        };
    let (above, below) = more_edges(content, list.height(), shown);
    if above {
        fade_edge(ui.painter(), list, false);
    }
    if below {
        fade_edge(ui.painter(), list, true);
    }
    let undo = add_row(&mut place(ui, band), band.width(), pick);
    if undo {
        pick.undo(steps);
    }
    if let Some((index, set)) = controls {
        pick.changed();
        match (set, steps.get_mut(index).map(|step| &mut step.action)) {
            (Set::Percent(percent), Some(Action::Volume { percent: value })) => *value = percent,
            (Set::Seconds(seconds), Some(Action::Wait { seconds: value })) => *value = seconds,
            _ => {}
        }
    }
    if let Some(index) = removed {
        pick.remove(steps, index);
        let focus = if steps.is_empty() {
            add_id()
        } else {
            row_id(pick, index.min(steps.len() - 1))
        };
        ui.ctx().memory_mut(|memory| memory.request_focus(focus));
    }
    if let Some((index, event)) = dragged {
        match event {
            DragEvent::Started => {
                // The controls of an open row are not moved about: they close as the drag starts.
                pick.open = None;
                pick.drag = Some((index, 0.0));
            }
            DragEvent::Moved(dy) => {
                if let Some((_, moved)) = pick.drag.as_mut() {
                    *moved += dy;
                }
            }
            DragEvent::Stopped => {
                pick.held_base = None;
                if let Some((from, dy)) = pick.drag.take() {
                    let to = (from as f32 + (dy / pitch).round()).clamp(0.0, last as f32) as usize;
                    pick.moved(steps, from, to);
                }
            }
        }
    }
}

/// A value set by a row's controls this frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Set {
    Percent(u8),
    Seconds(u64),
}

/// The height of a kind of step in "Add a step"'s list, and the room round them.
const MENU_ROW: f32 = 56.0;
const MENU_GAP: f32 = 6.0;
const MENU_WIDTH: f32 = 340.0;

/// The identity of kind `index` in "Add a step"'s list.
fn kind_id(index: usize) -> Id {
    Id::NULL.with(("way-step-kind", index))
}

/// "Add a step" opened: its five kinds, one card each, hung under it. Each card is a stop of
/// the keyboard; a click or Enter picks it, and a press beside the list closes it.
fn menu(ui: &mut Ui, pick: &mut Pick, act: &mut Act) {
    let Some(anchor) = pick.menu else {
        return;
    };
    let width = anchor.width().max(MENU_WIDTH);
    let height = KINDS.len() as f32 * (MENU_ROW + MENU_GAP) + MENU_GAP;
    // Under "Add a step" when the window has the room, else above it; always inside the window.
    let window = ui.ctx().content_rect();
    let below = anchor.bottom() + MENU_GAP;
    let above = anchor.top() - MENU_GAP - height;
    let top = if below + height <= window.bottom() || above < window.top() {
        below
    } else {
        above
    };
    let left = anchor.left().min(window.right() - width).max(window.left());
    let top = top.min(window.bottom() - height).max(window.top());
    let rect = Rect::from_min_size(pos2(left, top), vec2(width, height));
    // The first kind takes the keyboard once it is drawn, as the list opens.
    let focus_first = std::mem::take(&mut pick.menu_focus);
    let mut picked = None;
    // The page is clicked on its own layer, which comes to the front of the foreground on a press:
    // the list is brought back over the page each time it is drawn, so that it is never hidden under it.
    let kinds = Id::NULL.with("way-step-kinds");
    ui.ctx().move_to_top(LayerId::new(Order::Foreground, kinds));

    Area::new(kinds)
        .order(Order::Foreground)
        .fixed_pos(rect.min)
        .show(ui.ctx(), |ui| {
            let panel = Rect::from_min_size(rect.min, vec2(width, height));
            ui.painter()
                .rect_filled(panel, egui::CornerRadius::same(16), TRAY);
            for (index, (kind, picture, name, note)) in KINDS.iter().enumerate() {
                let row = Rect::from_min_size(
                    panel.min + vec2(MENU_GAP, MENU_GAP + index as f32 * (MENU_ROW + MENU_GAP)),
                    vec2(width - 2.0 * MENU_GAP, MENU_ROW),
                );
                let id = kind_id(index);
                let response = ui.interact(row, id, Sense::click());
                response.widget_info(|| WidgetInfo::labeled(Role::Button, true, *name));
                nav::register(ui.ctx(), id, row);
                let face = if response.has_focus() || response.hovered() {
                    CARD_HOVER
                } else {
                    CARD_FACE
                };
                let painter = ui.painter();
                painter.rect_filled(row, egui::CornerRadius::same(14), face);
                key::picture(
                    painter,
                    pos2(row.left() + 30.0, row.center().y),
                    picture,
                    PICTURE_SIZE,
                    TEXT,
                );
                painter.text(
                    pos2(row.left() + 58.0, row.top() + 19.0),
                    egui::Align2::LEFT_CENTER,
                    *name,
                    fonts::medium(NAME_SIZE),
                    TEXT,
                );
                painter.text(
                    pos2(row.left() + 58.0, row.top() + 39.0),
                    egui::Align2::LEFT_CENTER,
                    *note,
                    fonts::text(LINE_SIZE),
                    SOFT,
                );
                if response.clicked() {
                    picked = Some(*kind);
                }
            }
        });
    if focus_first {
        ui.ctx()
            .memory_mut(|memory| memory.request_focus(kind_id(0)));
    }
    if let Some(kind) = picked {
        pick.menu = None;
        *act = Act::Kind(kind);
        return;
    }
    // A press beside the list, other than on "Add a step" itself, closes it.
    let pressed_beside = ui.ctx().input(|input| {
        input.pointer.primary_pressed()
            && input
                .pointer
                .interact_pos()
                .is_some_and(|at| !rect.contains(at) && !anchor.contains(at))
    });
    if pressed_beside {
        pick.menu = None;
    }
}

/// How long the rows that make room take to move (the design's time for neighbours), and the
/// distance from the edge of the list at which a held row scrolls it.
const NEIGHBOUR_SECS: f32 = 0.24;
const EDGE: f32 = 80.0;
const SCROLL_STEP: f32 = 12.0;

/// Alt and an arrow move the row that has the keyboard, and it keeps the keyboard.
fn handle_keys(ctx: &Context, pick: &mut Pick, steps: &mut Vec<Taken>) {
    let count = steps.len();
    let focused = ctx.memory(|memory| memory.focused());
    let Some(index) = (0..count).find(|index| Some(row_id(pick, *index)) == focused) else {
        return;
    };
    let up = ctx.input_mut(|input| input.consume_key(Modifiers::ALT, Key::ArrowUp));
    let down = ctx.input_mut(|input| input.consume_key(Modifiers::ALT, Key::ArrowDown));
    let to = match (up, down) {
        (true, _) if index > 0 => index - 1,
        (_, true) if index + 1 < count => index + 1,
        _ => return,
    };
    pick.moved(steps, index, to);
    ctx.memory_mut(|memory| memory.request_focus(row_id(pick, to)));
    ctx.request_repaint();
}

/// What a row did this frame.
enum RowEvent {
    None,
    Remove,
    /// The row is clicked, or Enter is pressed on it.
    Open,
    Drag(DragEvent),
    Percent(u8),
    Seconds(u64),
}

/// The grip's drag, as it moves.
enum DragEvent {
    Started,
    Moved(f32),
    Stopped,
}

/// One row: the grip, the picture, the name, its kind, and the X; when it is open, its
/// controls under them. The row is one stop of the keyboard; the X, the slider and the
/// buttons of a wait are others.
fn row(ui: &mut Ui, at: Rect, pick: &Pick, index: usize, step: &Taken, open: bool) -> RowEvent {
    let name = host::name_of(step);
    let painter = ui.painter().clone();
    let card = at.shrink2(vec2(0.0, ROW_SIDE));
    painter.rect_filled(
        card.translate(vec2(0.0, 4.0)),
        egui::CornerRadius::same(14),
        CARD_SIDE,
    );
    painter.rect_filled(card, egui::CornerRadius::same(14), CARD_FACE);
    // The head of a row is its upper row height, open or not: the controls of an open row come under it.
    let top = Rect::from_min_size(card.left_top(), vec2(card.width(), ROW_HEIGHT));
    let row_stop = row_id(pick, index);
    keep_in_view(ui, row_stop, card);
    // A step just added with its controls open is brought into view with them.
    if pick.reveal && open {
        ui.scroll_to_rect(card.expand(parts::ROOM), None);
        ui.ctx().request_repaint();
    }
    let row_response = ui.interact(card, row_stop, Sense::click());
    row_response.widget_info(|| WidgetInfo::labeled(Role::ListItem, true, name.clone()));
    register_stop(ui, pick, row_stop, card);

    let grip = Rect::from_min_size(top.left_top(), vec2(GRIP_WIDTH, top.height()));
    let grip_response = ui.interact(grip, grip_id(pick, index), Sense::drag());
    grip_response.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("Move {name}")));
    let grip_at = pos2(top.left() + GRIP_INSET + 9.0, top.center().y);
    key::picture(&painter, grip_at, "dots-six-vertical", 18.0, SOFT);
    let picture_at = pos2(
        top.left() + GRIP_INSET + 18.0 + 8.0 + PICTURE_SIZE / 2.0,
        top.center().y,
    );
    key::picture(&painter, picture_at, picture_of(step), PICTURE_SIZE, TEXT);

    let square = Rect::from_min_size(
        pos2(top.right() - SQUARE - 7.0, top.center().y - SQUARE / 2.0),
        vec2(SQUARE, SQUARE),
    );
    // The name and the line under it are one block, centred in the row; a name too long is cut with "…".
    let text_left = picture_at.x + PICTURE_SIZE / 2.0 + 12.0;
    let text_width = square.left() - 10.0 - text_left;
    let name_galley = key::cut_galley(&painter, &name, fonts::medium(NAME_SIZE), TEXT, text_width);
    let line_galley = key::cut_galley(
        &painter,
        &kind_line(step),
        fonts::text(LINE_SIZE),
        SOFT,
        text_width,
    );
    let block = name_galley.size().y + line_galley.size().y;
    let block_top = top.center().y - block / 2.0;
    let name_height = name_galley.size().y;
    painter.galley(pos2(text_left, block_top), name_galley, TEXT);
    painter.galley(pos2(text_left, block_top + name_height), line_galley, SOFT);

    let remove = remove_id(pick, index);
    keep_in_view(ui, remove, square);
    register_stop(ui, pick, remove, square);
    let remove_name = format!("Remove {name}");
    let button = Button {
        picture: Some("x"),
        words: None,
        width: Width::Square,
        ..Button::new(remove, &remove_name)
    };
    if key::button(&mut place(ui, square), &button).acted {
        return RowEvent::Remove;
    }
    if grip_response.drag_started() {
        return RowEvent::Drag(DragEvent::Started);
    }
    if grip_response.dragged() {
        return RowEvent::Drag(DragEvent::Moved(grip_response.drag_delta().y));
    }
    if grip_response.drag_stopped() {
        return RowEvent::Drag(DragEvent::Stopped);
    }
    if open && let Some(event) = controls_of(ui, pick, index, step, controls_rect(card, top)) {
        return event;
    }
    // A press on the controls of an open row is theirs, not a press on the row.
    let on_controls = open
        && row_response
            .interact_pointer_pos()
            .is_some_and(|at| controls_rect(card, top).contains(at));
    if row_response.clicked() && !on_controls {
        return RowEvent::Open;
    }
    RowEvent::None
}

/// The place of the controls of an open row: under its name, inside the card.
fn controls_rect(card: Rect, top: Rect) -> Rect {
    Rect::from_min_max(
        pos2(card.left() + 16.0, top.bottom() + 4.0),
        pos2(card.right() - 16.0, card.bottom() - 4.0),
    )
}

/// The controls of an open row under its name: a slider for a volume, minus, the time
/// and plus for a wait.
fn controls_of(ui: &mut Ui, pick: &Pick, index: usize, step: &Taken, at: Rect) -> Option<RowEvent> {
    match step.action {
        Action::Volume { percent } => volume_slider(ui, pick, index, percent, at),
        Action::Wait { seconds } => wait_buttons(ui, pick, index, seconds, at),
        _ => None,
    }
}

/// A volume's slider with its number: a click or a drag sets it, and with the keyboard
/// on it the arrows move it by two.
fn volume_slider(
    ui: &mut Ui,
    pick: &Pick,
    index: usize,
    percent: u8,
    at: Rect,
) -> Option<RowEvent> {
    let id = slider_id(pick.id_of(index));
    let track = Rect::from_min_max(
        pos2(at.left(), at.center().y - SLIDER_HEIGHT / 2.0),
        pos2(
            at.right() - SLIDER_VALUE_WIDTH,
            at.center().y + SLIDER_HEIGHT / 2.0,
        ),
    );
    register_stop(ui, pick, id, track);
    keep_in_view(ui, id, track);
    let response = ui.interact(track.expand(6.0), id, Sense::click_and_drag());
    response.widget_info(|| WidgetInfo::labeled(Role::Slider, true, format!("Volume {percent}%")));
    let mut value = percent;
    if response.clicked() || response.dragged() {
        response.request_focus();
        if let Some(pos) = response.interact_pointer_pos() {
            let share = ((pos.x - track.left()) / track.width()).clamp(0.0, 1.0);
            value = (share * 100.0).round() as u8;
        }
    }
    if ui.ctx().memory(|memory| memory.has_focus(id)) {
        let up = ui.ctx().input_mut(|input| {
            input.consume_key(Modifiers::NONE, Key::ArrowRight)
                | input.consume_key(Modifiers::NONE, Key::ArrowUp)
        });
        let down = ui.ctx().input_mut(|input| {
            input.consume_key(Modifiers::NONE, Key::ArrowLeft)
                | input.consume_key(Modifiers::NONE, Key::ArrowDown)
        });
        if up {
            value = value.saturating_add(VOLUME_STEP).min(100);
        }
        if down {
            value = value.saturating_sub(VOLUME_STEP);
        }
    }
    let painter = ui.painter();
    painter.rect_filled(track, egui::CornerRadius::same(6), TRAY);
    let fill = Rect::from_min_max(
        track.left_top(),
        pos2(
            track.left() + track.width() * f32::from(value) / 100.0,
            track.bottom(),
        ),
    );
    painter.rect_filled(fill, egui::CornerRadius::same(6), BLUE.deep);
    painter.text(
        pos2(at.right(), at.center().y),
        egui::Align2::RIGHT_CENTER,
        format!("{value}%"),
        fonts::medium(15.0),
        TEXT,
    );
    (value != percent).then_some(RowEvent::Percent(value))
}

/// A wait's buttons: minus, the seconds, and plus. One second each way, one to sixty.
fn wait_buttons(
    ui: &mut Ui,
    pick: &Pick,
    index: usize,
    seconds: u64,
    at: Rect,
) -> Option<RowEvent> {
    let centre = at.center().y;
    let less = Rect::from_min_size(
        pos2(at.center().x - 120.0, centre - SQUARE / 2.0),
        vec2(SQUARE, SQUARE),
    );
    let more = Rect::from_min_size(
        pos2(at.center().x + 76.0, centre - SQUARE / 2.0),
        vec2(SQUARE, SQUARE),
    );
    let label = format!(
        "{seconds} {}",
        if seconds == 1 { "second" } else { "seconds" }
    );
    ui.painter().text(
        at.center(),
        egui::Align2::CENTER_CENTER,
        label,
        fonts::medium(16.0),
        TEXT,
    );
    let (less_key, more_key) = (less_id(pick, index), more_id(pick, index));
    register_stop(ui, pick, less_key, less);
    keep_in_view(ui, less_key, less);
    keep_in_view(ui, more_key, more);
    register_stop(ui, pick, more_key, more);
    // The plain minus and plus of the controls, without a face: a press or Enter acts, and a focus rings them.
    if plain_control(ui, less_key, less, "minus", LESS) && seconds > 1 {
        return Some(RowEvent::Seconds(seconds - 1));
    }
    if plain_control(ui, more_key, more, "plus", MORE) && seconds < host::WAIT_MAX_SECS {
        return Some(RowEvent::Seconds(seconds + 1));
    }
    None
}

/// A plain control of a wait: its picture and no face, in its square. Returns true when it is pressed.
fn plain_control(ui: &mut Ui, id: Id, at: Rect, picture: &str, name: &str) -> bool {
    let response = ui.interact(at, id, Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, name));
    let (acted, _) = key::press(ui, id, true, &response);
    // The focus ring shows for the keyboard only, as it does on a switch.
    if response.has_focus() && key::keyboard_in_use(ui) {
        key::outline(ui.painter(), at, 10.0);
    }
    let colour = if response.hovered() { TEXT } else { SOFT };
    let painter = ui.painter();
    // The font's minus is a filled square: a plain bar, as long and as thick as the plus's arms, is drawn instead.
    if picture == "minus" {
        let centre = at.center();
        painter.line_segment(
            [centre - vec2(7.0, 0.0), centre + vec2(7.0, 0.0)],
            egui::Stroke::new(2.0, colour),
        );
    } else {
        key::picture(painter, at.center(), picture, 18.0, colour);
    }
    acted
}

/// Whether a list of `content` points, shown `height` high and scrolled by `offset`, has rows above
/// its top and below its foot: an edge is shown for each that does.
fn more_edges(content: f32, height: f32, offset: f32) -> (bool, bool) {
    let above = offset > 1.0;
    let below = offset + height < content - 1.0;
    (above, below)
}

/// The soft edge of a list at its foot or its top: the list's ground fading out over its outer rows.
fn fade_edge(painter: &egui::Painter, list: Rect, foot: bool) {
    const STEPS: usize = 8;
    const FADE: f32 = 26.0;
    for index in 0..STEPS {
        let t = (index + 1) as f32 / STEPS as f32;
        let alpha = (t * 0.9 * 255.0) as u8;
        // At the foot the strips get more opaque downwards; at the top, upwards.
        let step = index as f32;
        let top = if foot {
            list.bottom() - FADE + FADE * step / STEPS as f32
        } else {
            list.top() + FADE - FADE * (step + 1.0) / STEPS as f32
        };
        let strip = Rect::from_min_max(
            pos2(list.left(), top),
            pos2(list.right(), top + FADE / STEPS as f32 + 0.5),
        );
        let ground = Color32::from_rgba_unmultiplied(0x1B, 0x27, 0x40, alpha);
        painter.rect_filled(strip, 0.0, ground);
    }
}

/// "Add a step" and "Undo" beside it, at the end of the rows. At twelve steps Add is
/// dimmed and says so. Returns true when Undo was pressed.
fn add_row(ui: &mut Ui, width: f32, pick: &mut Pick) -> bool {
    let full = pick.count >= host::MAX_STEPS;
    let (at, _) = ui.allocate_exact_size(vec2(width, ADD_HEIGHT + 10.0), Sense::hover());
    let add = Rect::from_min_size(at.left_top(), vec2(ADD_WIDTH, ADD_HEIGHT));
    let painter = ui.painter().clone();
    if full {
        painter.rect_filled(add, egui::CornerRadius::same(14), TRAY);
        painter.text(
            add.center(),
            egui::Align2::CENTER_CENTER,
            ADD,
            fonts::medium(15.0),
            SOFT,
        );
        painter.text(
            pos2(add.right() + 14.0, add.center().y),
            egui::Align2::LEFT_CENTER,
            MOST,
            fonts::text(15.0),
            SOFT,
        );
    } else {
        register_stop(ui, pick, add_id(), add);
        keep_in_view(ui, add_id(), add);
        let button = Button {
            picture: Some("plus"),
            ..Button::new(add_id(), ADD)
        };
        if key::button(&mut place(ui, add), &button).acted {
            pick.menu = Some(add);
            pick.menu_focus = true;
        }
    }
    if !pick.can_undo() {
        return false;
    }
    let undo = Rect::from_min_size(pos2(add.right() + 14.0, add.top()), vec2(120.0, ADD_HEIGHT));
    register_stop(ui, pick, undo_id(), undo);
    keep_in_view(ui, undo_id(), undo);
    let button = Button {
        picture: Some("arrow-counter-clockwise"),
        ..Button::new(undo_id(), UNDO)
    };
    key::button(&mut place(ui, undo), &button).acted
}

/// "If a step fails": Stop or Go on, and the line that says what it does.
fn fail_row(ui: &mut Ui, ask: Rect, top: f32, made: &mut Made, short: bool) {
    let painter = ui.painter().clone();
    parts::heading(&painter, pos2(ask.left(), top), FAIL_HEADING);
    let at = Rect::from_min_size(
        pos2(ask.left(), top + HEADING_HEIGHT + HEADING_BELOW),
        vec2(ask.width(), SWITCH_HEIGHT),
    );
    let chosen = usize::from(made.form.if_a_step_fails == OnFail::GoOn);
    if let Some(side) = parts::tabs(ui, at, fail_id(), &FAIL, chosen)
        && side != chosen
    {
        made.form.if_a_step_fails = if side == 1 {
            OnFail::GoOn
        } else {
            OnFail::Stop
        };
    }
    let line = FAIL_LINES[usize::from(made.form.if_a_step_fails == OnFail::GoOn)];
    if short {
        // The note stands on the heading's line, at the right: the rows have the height.
        painter.text(
            pos2(ask.right(), top + HEADING_HEIGHT / 2.0),
            egui::Align2::RIGHT_CENTER,
            line,
            fonts::text(15.0),
            SOFT,
        );
    } else {
        painter.text(
            pos2(ask.left(), at.bottom() + 8.0),
            egui::Align2::LEFT_TOP,
            line,
            fonts::text(15.0),
            SOFT,
        );
    }
}

/// Next at the right of the foot, lit. Dimmed while there is no step, and says why.
fn next_button(ui: &mut Ui, foot: Rect, made: &Made, changing: bool) -> bool {
    let at = Rect::from_min_size(
        pos2(foot.right() - FOOT_BUTTON_WIDTH, foot.top()),
        vec2(FOOT_BUTTON_WIDTH, 44.0),
    );
    if made.form.steps.is_empty() {
        let painter = ui.painter().clone();
        painter.rect_filled(at, egui::CornerRadius::same(14), TRAY);
        painter.text(
            at.center(),
            egui::Align2::CENTER_CENTER,
            NEXT,
            fonts::medium(15.0),
            SOFT,
        );
        painter.text(
            pos2(at.left() - 16.0, at.center().y),
            egui::Align2::RIGHT_CENTER,
            FIRST,
            fonts::text(15.0),
            SOFT,
        );
        return false;
    }
    nav::register(ui.ctx(), next_id(), at);
    // A change stores the list when it is left: its button says Done, as the one that adds says "Add to my deck".
    let words = if changing { DONE_WORDS } else { NEXT };
    let button = Button {
        lit: true,
        tint: BLUE,
        width: Width::Exact(at.width(), at.height()),
        ..Button::new(next_id(), words)
    };
    key::button(&mut place(ui, at), &button).acted
}

impl Way {
    /// A row is clicked: its page opens with its answer marked "Now", or, for a volume
    /// or a wait, its controls open. The page keeps the list under it, for Back.
    pub(super) fn open_step(&mut self, index: usize) {
        let Some(made) = self.made.as_ref() else {
            return;
        };
        let Some(step) = made.form.steps.get(index).cloned() else {
            return;
        };
        let Some((choice, form)) = step_form::form_of(&step) else {
            if let Some(made) = self.made.as_ref() {
                self.steps.toggle_open(&made.form.steps, index);
            }
            return;
        };
        self.stepping = Some(Stepping {
            at: Some(index),
            marked: Some((choice, form)),
        });
        match &step.action {
            Action::Keys { keys, to } => {
                self.forward(Page::Keys {
                    only: to.as_ref().map(Only::of),
                    then: None,
                });
                self.keys = Recorder::with_keys(keys.clone());
            }
            Action::Script {
                script,
                interpreter,
            } => {
                self.script.clone_from(script);
                self.kind = Some(*interpreter);
                self.forward(Page::Script);
            }
            Action::Url { .. } => {
                self.tab = Tab::Websites;
                self.forward(Page::Open);
            }
            Action::Open { command, .. } if command == OPENER => {
                self.tab = Tab::Files;
                self.forward(Page::Open);
            }
            _ => {
                self.tab = Tab::Programs;
                self.forward(Page::Open);
            }
        }
    }

    /// A kind picked from "Add a step": a page opens for a step that is made at the end, or
    /// a volume or a wait is made in its row, with its controls open.
    pub(super) fn add_kind(&mut self, kind: Kind) {
        match kind {
            Kind::Open => {
                self.stepping = Some(Stepping {
                    at: None,
                    marked: None,
                });
                self.tab = Tab::Programs;
                self.forward(Page::Open);
            }
            Kind::Keys => {
                self.stepping = Some(Stepping {
                    at: None,
                    marked: None,
                });
                self.forward(Page::Keys {
                    only: None,
                    then: None,
                });
            }
            Kind::Script => {
                self.stepping = Some(Stepping {
                    at: None,
                    marked: None,
                });
                self.script.clear();
                self.kind = None;
                self.forward(Page::Script);
            }
            Kind::Volume | Kind::Wait => {
                let step = Taken {
                    name: String::new(),
                    program: String::new(),
                    action: if kind == Kind::Volume {
                        Action::Volume {
                            percent: VOLUME_START,
                        }
                    } else {
                        Action::Wait {
                            seconds: WAIT_START,
                        }
                    },
                };
                let Some(made) = self.made.as_mut() else {
                    return;
                };
                let index = self.steps.push(&mut made.form.steps, step);
                self.steps.toggle_open(&made.form.steps, index);
                self.steps.reveal = true;
            }
        }
    }

    /// The step a page's answer makes, taken on the way: it is put at the end of the list,
    /// or in the row it changes, and the list comes back. Returns false when no step is
    /// being made.
    pub fn take_step(&mut self, form: &MacroForm) -> bool {
        let Some(stepping) = self.stepping.take() else {
            return false;
        };
        let program = match self.page() {
            Page::Keys {
                only: Some(only), ..
            } => Some(only.name.clone()),
            _ => None,
        };
        if let (Some(step), Some(made)) = (
            step_form::step_of(form, program.as_deref()),
            self.made.as_mut(),
        ) {
            match stepping.at {
                // The same answer leaves the step as it was, its own name included.
                Some(index)
                    if index < made.form.steps.len()
                        && made.form.steps[index].action == step.action
                        && made.form.steps[index].program == step.program => {}
                Some(index) if index < made.form.steps.len() => {
                    self.steps.changed();
                    made.form.steps[index] = step;
                }
                _ => {
                    self.steps.push(&mut made.form.steps, step);
                }
            }
        }
        while self.depth() > 1 && self.page() != &Page::Steps {
            self.back();
        }
        true
    }

    /// The answer the page shows marked "Now": the stored button's, or the step's.
    pub fn marked(&self) -> Option<Change> {
        if let Some(change) = self.change.as_ref() {
            return Some(change.clone());
        }
        let (choice, form) = self.stepping.as_ref()?.marked.clone()?;
        // The item only names the stored button of a change; a step has none.
        Some(Change {
            item: Item::Stored(String::new()),
            choice,
            form,
        })
    }
}

/// One step of a try as the last page shows it: its name, its state in the run, and the reason
/// the PC gives when the step failed or was not pressed here.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunRow {
    pub name: String,
    pub state: RunStepState,
    pub reason: String,
}

/// The colour of a failed step's words.
pub const FAILED_WORDS: Color32 = Color32::from_rgb(0xFF, 0x7A, 0x66);

/// The words that end a step's line in a try: the reason the PC gives, when it gives one, else the
/// state, each in its colour.
pub fn state_words(row: &RunRow) -> (String, Color32) {
    if !row.reason.is_empty() {
        let colour = if row.state == RunStepState::Failed {
            FAILED_WORDS
        } else {
            SOFT
        };
        return (row.reason.clone(), colour);
    }
    match row.state {
        RunStepState::Running => ("Running".to_string(), RUNNING),
        RunStepState::Done => ("Done".to_string(), DONE),
        RunStepState::Failed => ("Failed".to_string(), FAILED_WORDS),
        RunStepState::Waiting | RunStepState::Skipped => ("Not run".to_string(), SOFT),
        RunStepState::Unspecified => (String::new(), SOFT),
    }
}

/// The rows of a run of several steps, in order, with the state each step is in.
pub fn run_rows(run: &MacroRun) -> Vec<RunRow> {
    run.steps
        .iter()
        .map(|step| RunRow {
            name: step.name.clone(),
            state: state_of(step.state),
            reason: step.reason.clone(),
        })
        .collect()
}

/// The state a step's number stands for.
fn state_of(value: i32) -> RunStepState {
    [
        RunStepState::Waiting,
        RunStepState::Running,
        RunStepState::Done,
        RunStepState::Failed,
        RunStepState::Skipped,
    ]
    .into_iter()
    .find(|state| *state as i32 == value)
    .unwrap_or(RunStepState::Unspecified)
}

#[cfg(test)]
mod edge_tests {
    use super::*;

    /// Twelve steps at the rows' pitch, in a list 130 points high.
    fn twelve() -> f32 {
        12.0 * (ROW_HEIGHT + ROW_GAP)
    }

    #[test]
    fn a_list_at_its_top_shows_an_edge_only_below() {
        assert_eq!(more_edges(twelve(), 130.0, 0.0), (false, true));
    }

    #[test]
    fn a_list_in_the_middle_shows_an_edge_both_ways() {
        assert_eq!(more_edges(twelve(), 130.0, 300.0), (true, true));
    }

    #[test]
    fn a_list_at_its_end_shows_an_edge_only_above() {
        let end = twelve() - 130.0;
        assert_eq!(more_edges(twelve(), 130.0, end), (true, false));
    }

    #[test]
    fn a_list_that_fits_shows_no_edge() {
        assert_eq!(more_edges(60.0, 130.0, 0.0), (false, false));
    }
}
