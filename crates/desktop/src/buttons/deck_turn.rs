//! What a press, a turn, a drag or a key does to a control on the deck: the
//! wheel's drag and mouse wheel and keys, the slider's track and keys, the
//! one-of-a-few's outputs. Each one sends at most what the PC should get
//! (`levels.rs` keeps one change at a time).

use deck_host::macros::MacroDefinition;
use eframe::egui::{Id, Rect, Ui};

use deck_host::macros::level::LevelSpec;

use super::ButtonsView;
use super::controls::{self, Kind, Send, Shown};
use super::deck_controls::{Turning, keys_pressed};
use super::levels::{Levels, Target};
use crate::look::control::Zone;
use crate::look::{control, fader, one_of};

impl ButtonsView {
    /// The part of the control that changes what the PC has: a turn, a drag on a
    /// track, a click on an output, or a key while the control has the keys.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn turn_control(
        &mut self,
        ui: &Ui,
        response: &eframe::egui::Response,
        rect: Rect,
        body: Rect,
        def: &MacroDefinition,
        kind: Kind,
        pressed: bool,
        pointer: Option<eframe::egui::Pos2>,
        press_origin: Option<eframe::egui::Pos2>,
        click_at: Option<eframe::egui::Pos2>,
        turning: &mut Turning,
        keys_here: bool,
        id: Id,
    ) {
        let in_body = |at: Option<eframe::egui::Pos2>| {
            at.is_some_and(|at| control::zone(rect, at) == Zone::Body)
        };
        let on_body = in_body(press_origin) && response.is_pointer_button_down_on();
        let send = |this: &mut Self, what: Send| {
            let target = match kind {
                Kind::Few(_) => def.few.clone().map(Target::Few),
                _ => def.level.clone().map(Target::Level),
            };
            if let Some(target) = target {
                this.levels.offer(&def.id, target, what);
            }
        };
        match kind {
            Kind::Wheel { blind: false } | Kind::Slider => {
                let Some(spec) = def.level.as_ref() else {
                    return;
                };
                let input = LevelInput {
                    pressed_in_body: pressed && in_body(pointer),
                    pressed,
                    on_body,
                    held: response.is_pointer_button_down_on(),
                    dragged: response.dragged(),
                    pointer,
                    body,
                    scroll: self.wheel_scroll_for(id),
                    keys: if keys_here {
                        keys_pressed(ui)
                    } else {
                        Vec::new()
                    },
                };
                turn_level(&mut self.levels, &def.id, spec, kind, &input, turning);
            }
            Kind::Wheel { blind: true } => {
                // A wheel of keys: the drag and the wheel are steps; nothing is shown as a number.
                if pressed && in_body(pointer) {
                    turning.start = Some((0.0, 0.0));
                }
                let mut steps = 0;
                if response.dragged() && on_body {
                    let (n, rest) =
                        controls::steps_after_drag(turning.carry, response.drag_delta().x);
                    turning.carry = rest;
                    steps += n;
                }
                let dy = self.wheel_scroll_for(id);
                if dy != 0.0 {
                    let (n, rest) = controls::steps_after_notches(turning.carry, dy);
                    turning.carry = rest;
                    steps += n;
                }
                if keys_here {
                    steps += controls::wheel_key_steps(&keys_pressed(ui));
                }
                if steps != 0 {
                    send(self, Send::Steps(steps));
                }
                if !response.is_pointer_button_down_on() {
                    turning.start = None;
                }
            }
            Kind::Few(count) => {
                let segments = one_of::segments(body, count);
                if response.clicked()
                    && in_body(click_at)
                    && let Some(index) = click_at.and_then(|at| one_of::at(&segments, at))
                    && self.output_may_be_chosen(def, index)
                {
                    send(self, Send::Choice(index as u32 + 1));
                }
                if keys_here {
                    let now = self.chosen_output(def);
                    let next = keys_pressed(ui)
                        .first()
                        .and_then(|key| controls::few_key_choice(now, count, *key));
                    if let Some(next) = next
                        && self.output_may_be_chosen(def, next as usize - 1)
                    {
                        send(self, Send::Choice(next));
                    }
                }
            }
        }
    }

    /// The output of a button of one of a few that the PC has chosen now, as its index.
    fn chosen_output(&self, def: &MacroDefinition) -> Option<u32> {
        self.levels
            .reading(&def.id)
            .and_then(|reading| reading.chosen)
    }

    /// Whether output `index` of a button of one of a few can be chosen now.
    fn output_may_be_chosen(&self, def: &MacroDefinition, index: usize) -> bool {
        controls::output_can_choose(self.levels.reading(&def.id).as_ref(), index as u32 + 1)
    }

    /// The mouse wheel's scroll taken for this wheel this frame (see `take_wheel_scroll`).
    fn wheel_scroll_for(&self, id: Id) -> f32 {
        match self.wheel_scroll {
            Some((over, dy)) if over == id => dy,
            _ => 0.0,
        }
    }
}

/// What one frame of a wheel's or a slider's input was, as the control sees it.
pub(crate) struct LevelInput {
    /// The primary button went down this frame on the control's body.
    pub pressed_in_body: bool,
    /// The primary button went down this frame anywhere on the control.
    pub pressed: bool,
    /// A press that began on the body is still held, and the pointer is on the body.
    pub on_body: bool,
    /// The primary button is down on the control now.
    pub held: bool,
    /// The pointer moved while it was held.
    pub dragged: bool,
    /// Where the pointer is now.
    pub pointer: Option<eframe::egui::Pos2>,
    /// The body of the control (the track of a slider, the grip of a wheel).
    pub body: Rect,
    /// The mouse wheel's scroll over the control this frame, in points.
    pub scroll: f32,
    /// The arrow and page keys pressed this frame, while the control has the keys.
    pub keys: Vec<eframe::egui::Key>,
}

/// The value a wheel or a slider is at for the person: the one they turned it to
/// while it is held or sent, otherwise the PC's. Pure but for the levels' readings.
pub(crate) fn current_of(levels: &Levels, macro_id: &str, turning: &Turning) -> f64 {
    if levels.sending(macro_id) {
        return turning.local.unwrap_or(0.0);
    }
    match controls::level_shown(levels.reading(macro_id).as_ref()) {
        Shown::Level(value) => value,
        _ => turning.local.unwrap_or(0.0),
    }
}

/// What a press, a drag, the mouse wheel or a key does to a wheel or a slider of
/// the PC's level (or of one program's, or the mic's, or the brightness): what it
/// sends, and what it remembers while it is turned. The deck's controls and the
/// control of the way's last page both turn this way.
pub(crate) fn turn_level(
    levels: &mut Levels,
    macro_id: &str,
    spec: &LevelSpec,
    kind: Kind,
    input: &LevelInput,
    turning: &mut Turning,
) {
    let level = |value: f64| Send::Level(value.clamp(0.0, 1.0));
    match kind {
        Kind::Wheel { blind: false } => {
            let current = current_of(levels, macro_id, turning);
            if input.pressed_in_body {
                turning.start = Some((current, input.pointer.map_or(0.0, |p| p.x)));
            }
            if let (true, Some((start, x0)), Some(p)) =
                (input.dragged && input.on_body, turning.start, input.pointer)
            {
                let value = controls::wheel_after_drag(start, p.x - x0).clamp(0.0, 1.0);
                turning.local = Some(value);
                levels.offer(macro_id, Target::Level(spec.clone()), level(value));
            }
            if input.scroll != 0.0 {
                let (steps, rest) = controls::steps_after_notches(turning.carry, input.scroll);
                turning.carry = rest;
                if steps != 0 {
                    let value = controls::wheel_after(current, steps).clamp(0.0, 1.0);
                    turning.local = Some(value);
                    levels.offer(macro_id, Target::Level(spec.clone()), level(value));
                }
            }
            let steps = controls::wheel_key_steps(&input.keys);
            if steps != 0 {
                let value = controls::wheel_after(current, steps).clamp(0.0, 1.0);
                turning.local = Some(value);
                levels.offer(macro_id, Target::Level(spec.clone()), level(value));
            }
            if !input.held && !levels.sending(macro_id) {
                turning.start = None;
            }
        }
        Kind::Slider => {
            let value_at = |p: eframe::egui::Pos2| {
                controls::slider_at(p.x - input.body.left(), input.body.width(), fader::KNOB_W)
            };
            if input.pressed_in_body {
                turning.start = Some((0.0, 0.0));
            }
            if let (true, Some(p)) = (
                input.held && input.on_body && (input.dragged || input.pressed),
                input.pointer,
            ) {
                let value = value_at(p);
                turning.local = Some(value);
                levels.offer(macro_id, Target::Level(spec.clone()), level(value));
            }
            let current = current_of(levels, macro_id, turning);
            let nudge = input
                .keys
                .first()
                .and_then(|key| controls::slider_key(*key));
            if let Some(nudge) = nudge {
                let value = controls::slider_after(current, nudge);
                turning.local = Some(value);
                levels.offer(macro_id, Target::Level(spec.clone()), level(value));
            }
            if !input.held && !levels.sending(macro_id) {
                turning.start = None;
            }
        }
        // A wheel of keys and one of a few are turned by their own code in `turn_control`.
        Kind::Wheel { blind: true } | Kind::Few(_) => {}
    }
}
