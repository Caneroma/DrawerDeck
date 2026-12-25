//! Wheels, sliders and one of a few on the deck of Your Decks: what each one shows,
//! and what a press, a turn, a drag or a key on it sends. What a control shows and
//! sends is decided in `controls.rs`; its parts are in `look/`; the PC's answers and
//! the sends are in `levels.rs`. A press on its name row or its edge is the control
//! (it is chosen, and a drag moves it); a press on its body is what the body does.

use deck_host::macros::MacroDefinition;
use deck_protocol::SwitchState;
use eframe::egui::{Id, Key, Rect, Role, Sense, Ui, WidgetInfo};

use super::controls::{self, Kind, Scroller, Shown};
use super::deck::{key_id, tint_of};
use super::model::Item;
use super::{ButtonsView, Snapshot};
use crate::look::control::{self, Frame, Zone};
use crate::look::{fader, key, one_of, wheel};
use crate::macros::picture::picture_for;

/// What a control did this frame, for the deck.
#[derive(Default)]
pub(super) struct ControlOut {
    /// A click on its name row or its edge: it is chosen.
    pub clicked: bool,
    /// A press on its name row or its edge: a drag of it starts.
    pub pressed: bool,
}

/// The temporary memory of one control, kept in the frame's memory under its id.
#[derive(Clone, Copy, Default)]
pub(super) struct Turning {
    /// Where the turn of a wheel began: its value and the pointer's x then.
    pub(super) start: Option<(f64, f32)>,
    /// The steps of a wheel of keys that are not whole yet, in points.
    pub(super) carry: f32,
    /// The value the control is turned to by the person, while it is held or sent.
    pub(super) local: Option<f64>,
}

/// The control of a stored button, when it is one.
pub(super) fn control_of<'a>(
    item: &Item,
    snap: &'a Snapshot,
) -> Option<(&'a MacroDefinition, Kind)> {
    let Item::Stored(id) = item;
    let def = snap.defs.iter().find(|def| def.id == *id)?;
    controls::kind_of(def).map(|kind| (def, kind))
}

/// The arrow and page keys pressed this frame, in the order the keys are listed.
pub(super) fn keys_pressed(ui: &Ui) -> Vec<Key> {
    const KEYS: [Key; 8] = [
        Key::ArrowRight,
        Key::ArrowUp,
        Key::ArrowLeft,
        Key::ArrowDown,
        Key::PageUp,
        Key::PageDown,
        Key::Home,
        Key::End,
    ];
    ui.input(|i| {
        KEYS.iter()
            .copied()
            .filter(|key| i.key_pressed(*key))
            .collect()
    })
}

/// The body of a control in its panel: a wheel, a slider, or the outputs of one of a few
/// (which have no panel head and stand 6 points above the bottom of their place).
pub(super) fn control_body(rect: Rect, kind: Kind) -> Rect {
    match kind {
        Kind::Few(_) => Rect::from_min_max(rect.min, rect.max - eframe::egui::vec2(0.0, 6.0)),
        _ => control::body(rect),
    }
}

/// A lifted control grows by this much, as a lifted button does (4%).
pub(super) const LIFT: f32 = 1.04;

/// The number that is shown for a level: a whole percentage.
fn percent(value: f64) -> String {
    format!("{}%", (value * 100.0).round() as i64)
}

fn turning_id(id: Id) -> Id {
    id.with("turning")
}

impl ButtonsView {
    /// Before the deck scrolls: over a wheel the mouse wheel turns the wheel, so its
    /// scroll is taken here and the deck stays where it is. What the wheels were drawn
    /// at last frame is what the pointer is checked against.
    /// The scroll belongs to the wheel it began over, or to the tray it began on; a wheel
    /// takes it only when nothing covers the deck, the top layer at the pointer is the
    /// deck's, and nothing is dragged. Nothing takes a scroll that a sheet or a menu gets.
    pub(super) fn take_wheel_scroll(&mut self, ui: &mut Ui, tray: Rect) {
        self.wheel_scroll = None;
        let (now, at, scrolling) = ui.input(|i| {
            (
                i.time,
                i.pointer.hover_pos(),
                i.smooth_scroll_delta.y != 0.0,
            )
        });
        let under = at.and_then(|at| {
            if let Some((id, _)) = self.wheels.iter().find(|(_, body)| body.contains(at)) {
                Some(Scroller::Wheel(id.value()))
            } else {
                tray.contains(at).then_some(Scroller::Tray)
            }
        });
        let on_top = at.is_some_and(|at| ui.ctx().layer_id_at(at) == Some(ui.layer_id()));
        let allowed = on_top && !self.held();
        let owner = self.scroll_owner.take(now, scrolling, allowed, under);
        if let Some(Scroller::Wheel(value)) = owner
            && let Some(id) = self
                .wheels
                .iter()
                .map(|(id, _)| *id)
                .find(|id| id.value() == value)
        {
            let dy = ui.input_mut(|i| std::mem::take(&mut i.smooth_scroll_delta.y));
            self.wheel_scroll = Some((id, dy));
        }
        self.wheels.clear();
    }

    /// Paints the control `item` in `rect` and does what its press, turn or key asks.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn paint_control(
        &mut self,
        ui: &mut Ui,
        rect: Rect,
        item: &Item,
        def: &MacroDefinition,
        kind: Kind,
        chosen: bool,
        lifted: bool,
    ) -> ControlOut {
        let id = key_id(item);
        let now = ui.input(|i| i.time);
        let sense = if lifted {
            Sense::hover()
        } else {
            Sense::click_and_drag()
        };
        let response = ui.interact(rect, id, sense);
        let mut out = ControlOut::default();
        let (pointer, pressed, press_origin) = ui.input(|i| {
            (
                i.pointer.interact_pos(),
                i.pointer.primary_pressed(),
                i.pointer.press_origin(),
            )
        });
        // A click's place is where the press was; the origin is gone once it is let go.
        // A drag is judged where it began; a click is judged where it was let go.
        let click_at = response.interact_pointer_pos().or(press_origin);
        let mut turning = ui
            .ctx()
            .data_mut(|d| d.get_temp::<Turning>(turning_id(id)).unwrap_or_default());
        let zone_at = |at: Option<eframe::egui::Pos2>| at.map(|at| control::zone(rect, at));
        let body = control_body(rect, kind);
        if matches!(kind, Kind::Wheel { .. }) && !lifted {
            self.wheels.push((id, body));
        }
        // Behind a sheet or a menu no key reaches the control.
        let keys_here =
            !lifted && !self.held() && self.keyboard.turning == Some(id) && response.has_focus();
        if !lifted {
            out.pressed = pressed
                && response.hovered()
                && matches!(zone_at(pointer), Some(Zone::Name | Zone::Edge));
            out.clicked =
                response.clicked() && matches!(zone_at(click_at), Some(Zone::Name | Zone::Edge));
            if keys_here {
                key::keep_arrows(ui, &response);
            }
            self.turn_control(
                ui,
                &response,
                rect,
                body,
                def,
                kind,
                pressed,
                pointer,
                press_origin,
                click_at,
                &mut turning,
                keys_here,
                id,
            );
        }
        let from_pc = match kind {
            Kind::Wheel { blind: true } => Shown::Blind,
            Kind::Few(_) => Shown::Pending,
            _ => controls::level_shown(self.levels.reading(&def.id).as_ref()),
        };
        let sending = self.levels.sending(&def.id);
        let holding = response.is_pointer_button_down_on() && turning.start.is_some();
        let local = turning.local.unwrap_or(0.0);
        let shown = controls::showing(holding, sending, local, from_pc);
        ui.ctx()
            .data_mut(|d| d.insert_temp(turning_id(id), turning));
        if lifted {
            self.paint_control_face(ui, rect, body, def, kind, shown, chosen, now);
            return out;
        }
        self.paint_control_face(ui, rect, body, def, kind, shown, chosen, now);
        response.widget_info(|| WidgetInfo::labeled(Role::Slider, true, def.label.clone()));
        out
    }

    /// A control while it is lifted: its face as the PC has it, grown 4% as a lifted
    /// button is. Nothing is turned while it is lifted.
    pub(super) fn paint_control_lifted(
        &self,
        ui: &mut Ui,
        rect: Rect,
        def: &MacroDefinition,
        kind: Kind,
    ) {
        let now = ui.input(|i| i.time);
        let shown = match kind {
            Kind::Wheel { blind: true } => Shown::Blind,
            Kind::Few(_) => Shown::Pending,
            _ => controls::level_shown(self.levels.reading(&def.id).as_ref()),
        };
        let grown = rect.scale_from_center(LIFT);
        let body = control_body(grown, kind);
        self.paint_control_face(ui, grown, body, def, kind, shown, true, now);
    }

    /// Paints a control's face: its panel and head with the number or word, and its body.
    #[allow(clippy::too_many_arguments)]
    fn paint_control_face(
        &self,
        ui: &Ui,
        rect: Rect,
        body: Rect,
        def: &MacroDefinition,
        kind: Kind,
        shown: Shown,
        chosen: bool,
        now: f64,
    ) {
        let painter = ui.painter();
        let failure = self.levels.failure(&def.id, now);
        if !matches!(kind, Kind::Few(_)) {
            paint_face(
                painter,
                rect,
                body,
                &Face {
                    name: &def.label,
                    icon: &def.icon,
                    site_icon: def.site_icon.is_some(),
                    colour: &def.color,
                    kind,
                    shown,
                    failure,
                    chosen,
                },
            );
            return;
        }
        if chosen {
            control::outline(painter, rect);
        }
        match kind {
            Kind::Wheel { .. } | Kind::Slider => {}
            Kind::Few(_) => {
                let Some(few) = def.few.as_ref() else {
                    return;
                };
                let reading = self.levels.reading(&def.id);
                // The words of each output, as the phone says them: a failure on the output that
                // was asked for, "Not here" when the PC does not know the default, "Not connected"
                // for an output that is not there, otherwise On or Off.
                let failed = self.levels.failed_choice(&def.id, now);
                let failure_words = failure;
                let unknown = reading
                    .as_ref()
                    .is_some_and(|reading| reading.state() == SwitchState::Unknown);
                let pieces: Vec<one_of::Piece> = few
                    .outputs
                    .iter()
                    .enumerate()
                    .map(|(index, output)| {
                        let id = index as u32 + 1;
                        let gone = !controls::output_can_choose(reading.as_ref(), id);
                        let chosen = controls::output_lit(reading.as_ref(), id);
                        let word = if failed == Some(id) {
                            failure_words.unwrap_or("")
                        } else if unknown {
                            "Not here"
                        } else if gone {
                            "Not connected"
                        } else if chosen {
                            "On"
                        } else {
                            "Off"
                        };
                        one_of::Piece {
                            name: &output.label,
                            word,
                            picture: picture_for(&output.icon, false),
                            chosen,
                            gone,
                        }
                    })
                    .collect();
                one_of::paint(painter, body, tint_of(&def.color), &pieces);
            }
        }
    }
}

/// What a wheel or a slider face shows: its name, picture and colour, what the
/// PC has (or what the person is turning it to), a word in place of the number,
/// and whether it is the chosen control.
pub(crate) struct Face<'a> {
    pub name: &'a str,
    pub icon: &'a str,
    pub site_icon: bool,
    pub colour: &'a str,
    pub kind: Kind,
    pub shown: Shown,
    /// A failure said on the control for three seconds, which takes the word's place.
    pub failure: Option<&'static str>,
    pub chosen: bool,
}

/// Paints a wheel or a slider's face: its panel and head, and its body. A wheel of
/// keys has no number; a control that cannot be read is dimmed and says why.
/// Used by the deck and by the control of the way's last page alike.
pub(crate) fn paint_face(painter: &eframe::egui::Painter, rect: Rect, body: Rect, face: &Face) {
    let word = face.failure.or(face.shown.word());
    let number = match face.shown {
        Shown::Level(value) => Some(percent(value)),
        _ => None,
    };
    let dimmed = !matches!(face.shown, Shown::Level(_) | Shown::Blind) || face.failure.is_some();
    let frame = Frame {
        name: face.name,
        picture: picture_for(face.icon, face.site_icon),
        tint: tint_of(face.colour),
        number: if word.is_none() { number } else { None },
        word,
        word_style: controls::word_style(face.shown, face.failure.is_some()),
        dimmed,
    };
    control::paint(painter, rect, &frame);
    if face.chosen {
        control::outline(painter, rect);
    }
    let value = match face.shown {
        Shown::Level(value) => value,
        _ => 0.0,
    };
    match face.kind {
        Kind::Wheel { blind } => wheel::paint(painter, body, value, blind, dimmed),
        Kind::Slider => fader::paint(painter, body, value, dimmed),
        Kind::Few(_) => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_percentage_is_whole_and_rounded() {
        assert_eq!(percent(0.7), "70%");
        assert_eq!(percent(0.455), "46%");
        assert_eq!(percent(0.0), "0%");
    }

    #[test]
    fn the_turning_memory_starts_empty() {
        let turning = Turning::default();
        assert!(turning.start.is_none() && turning.local.is_none() && turning.carry == 0.0);
    }
}
