//! The control of a level on the left of the way: a wheel or a slider where the made
//! button stands. It turns the PC as the deck's control does (`deck_turn::turn_level`),
//! so a turn on this page is real at once; it shows what the PC has, and is dimmed
//! with its word where the PC cannot say. With the keyboard it is a stop of the
//! sheet: when it has the keys, Left and Right (and Up, Down, Page keys, Home and
//! End) turn it, and Tab leaves it.

use deck_host::macros::level::{LevelHow, LevelOf, LevelSpec};
use eframe::egui::{Id, Rect, Role, Sense, Ui, WidgetInfo};

use super::change::Change;
use super::level;
use super::nav;
use super::{Made, Page};
use crate::buttons::choices::Choice;
use crate::buttons::controls::{self, Kind, Shown};
use crate::buttons::deck::shown_form;
use crate::buttons::deck_controls::{Face, Turning, keys_pressed, paint_face};
use crate::buttons::deck_turn::{LevelInput, turn_level};
use crate::buttons::levels::Levels;
use crate::look::control;

/// The control's name when no button has it yet: the control being made. Stored
/// ids are lowercase, so this name is never one of them.
pub const PREVIEW: &str = "Way-Preview";

/// What the left column shows as the made button. While "How do you want to use it?"
/// is shown for a change, it shows the level chosen (its way of use is not chosen
/// yet, so the level is shown and not turned); on every other page the made button.
pub fn on_use_page(page: &Page, made: Option<&Made>, change: Option<&Change>) -> Option<Made> {
    match (page, change) {
        (Page::Use(pick), Some(_)) => Some(Made::new(
            Choice::Level,
            level::form_of(pick, level_how_of(pick.of)),
        )),
        _ => made.cloned(),
    }
}

/// The way of use a level's control is drawn in before the person has chosen one: the first the way offers.
fn level_how_of(of: LevelOf) -> LevelHow {
    match level::hows(of, true).first() {
        Some(level::How::Slider) => LevelHow::Slider,
        _ => LevelHow::Wheel,
    }
}

/// The control of `made` on the way: the macro id it reads and sets, and the level
/// it sets. A stored button that the way changes keeps its own id only while the
/// level sets what it set before (its kind, and for a program its command and
/// arguments); the wheel or the slider alone is no difference. Any other control is
/// the control being made, read and set as a button not stored yet (`PREVIEW`).
pub fn control_of(made: &Made, change: Option<&Change>) -> Option<(String, LevelSpec)> {
    let spec = made.form.level.clone()?;
    let stored = change
        .filter(|change| !change.form.id.is_empty())
        .and_then(|change| change.form.level.as_ref().map(|level| (change, level)));
    match stored {
        Some((change, level)) if same_target(level, &spec) => Some((change.form.id.clone(), spec)),
        _ => Some((PREVIEW.to_string(), spec)),
    }
}

/// Whether two levels set the same thing: the same kind, and for a program the same command and arguments.
fn same_target(a: &LevelSpec, b: &LevelSpec) -> bool {
    a.of == b.of && a.command == b.command && a.args == b.args
}

/// The control of `made` that the way registers as a button not stored yet: only
/// the control being made (`PREVIEW`); a stored button's control is read by its own id.
/// A wheel of keys is never read: it has no number.
pub fn preview_of(made: &Made, change: Option<&Change>) -> Option<(String, LevelSpec)> {
    control_of(made, change).filter(|(id, spec)| id == PREVIEW && spec.of != LevelOf::Keys)
}

/// The macro id the control reads and sets.
pub fn control_id(made: &Made, change: Option<&Change>) -> String {
    control_of(made, change).map_or_else(|| PREVIEW.to_string(), |(id, _)| id)
}

/// The keyboard stop of the control of `made`.
pub fn focus_id(made: &Made, change: Option<&Change>) -> Id {
    Id::NULL.with(("way-level-control", control_id(made, change).as_str()))
}

/// Draws the control in `at` and does what its press, turn or key asks. Returns
/// what it shows, so that the page can say what it cannot read.
pub fn show(
    ui: &mut Ui,
    at: Rect,
    made: &Made,
    change: Option<&Change>,
    live: bool,
    levels: &mut Levels,
) -> Shown {
    let Some((macro_id, spec)) = control_of(made, change) else {
        return Shown::Pending;
    };
    // A wheel of keys has no number and is not turned on this page: the keys would be pressed in DrawerDeck.
    let blind = spec.of == LevelOf::Keys;
    let live = live && !blind;
    let kind = match spec.how {
        LevelHow::Wheel => Kind::Wheel { blind },
        LevelHow::Slider => Kind::Slider,
    };
    let id = focus_id(made, change);
    let now = ui.input(|input| input.time);
    let response = ui.interact(at, id, Sense::click_and_drag());
    nav::register(ui.ctx(), id, at);
    let (pointer, pressed, press_origin, scroll) = ui.input(|input| {
        (
            input.pointer.interact_pos(),
            input.pointer.primary_pressed(),
            input.pointer.press_origin(),
            input.smooth_scroll_delta.y,
        )
    });
    let in_body = |at_point: Option<eframe::egui::Pos2>| {
        at_point.is_some_and(|point| control::zone(at, point) == control::Zone::Body)
    };
    let held = response.is_pointer_button_down_on();
    let body = control::body(at);
    // A mouse wheel over the control turns it; the sheet does not scroll for it.
    let scroll = if response.hovered() { scroll } else { 0.0 };
    let turning_id = id.with("turning");
    let mut turning = ui
        .ctx()
        .data_mut(|data| data.get_temp::<Turning>(turning_id).unwrap_or_default());
    let input = LevelInput {
        pressed_in_body: pressed && in_body(pointer),
        pressed,
        on_body: in_body(press_origin) && held,
        held,
        dragged: response.dragged(),
        pointer,
        body,
        scroll,
        keys: if response.has_focus() && live {
            keys_pressed(ui)
        } else {
            Vec::new()
        },
    };
    // Shown but not turned while the way of use is chosen: nothing changes before that.
    if live {
        turn_level(levels, &macro_id, &spec, kind, &input, &mut turning);
    }
    let holding = held && turning.start.is_some();
    let local = turning.local.unwrap_or(0.0);
    let from_pc = controls::level_shown(levels.reading(&macro_id).as_ref());
    let shown = if blind {
        Shown::Blind
    } else {
        controls::showing(holding, levels.sending(&macro_id), local, from_pc)
    };
    let failure = levels.failure(&macro_id, now);
    let (picture, colour) = shown_form(&made.form);
    paint_face(
        ui.painter(),
        at,
        body,
        &Face {
            name: &made.form.label,
            picture,
            colour: &colour,
            kind,
            shown,
            failure,
            chosen: response.has_focus(),
        },
    );
    ui.ctx()
        .data_mut(|data| data.insert_temp(turning_id, turning));
    response.widget_info(|| WidgetInfo::labeled(Role::Slider, true, made.form.label.clone()));
    shown
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::buttons::choices::Choice;
    use crate::buttons::model::Item;
    use crate::macros::model::MacroForm;
    use deck_host::macros::MacroKind;
    use deck_host::macros::level::LevelOf;

    /// A level form with a kind, a way of use and what it sets, under `id` (empty for a new one).
    fn level(id: &str, of: LevelOf, command: &str, how: LevelHow) -> MacroForm {
        let mut form = MacroForm {
            id: id.to_string(),
            kind: MacroKind::Level,
            ..MacroForm::default()
        };
        form.level = Some(LevelSpec {
            of,
            how,
            command: command.to_string(),
            args: Vec::new(),
            right: Vec::new(),
            left: Vec::new(),
        });
        form
    }

    fn changing(form: &MacroForm) -> Change {
        Change {
            item: Item::Stored(form.id.clone()),
            choice: Choice::Level,
            form: form.clone(),
        }
    }

    /// A stored "Volume of the PC" changed to "How loud my mic is" is a control of its
    /// own: the wheel must not turn the PC's volume while it is meant for the mic.
    #[test]
    fn a_stored_level_changed_to_another_target_is_a_control_of_its_own() {
        let stored = level("vol", LevelOf::Pc, "", LevelHow::Wheel);
        let made = Made::new(
            Choice::Level,
            level("vol", LevelOf::Mic, "", LevelHow::Wheel),
        );
        let change = changing(&stored);
        let (id, spec) = control_of(&made, Some(&change)).expect("a level");
        assert_eq!(id, PREVIEW, "the mic is read and set under its own id");
        assert_eq!(spec.of, LevelOf::Mic);
        assert_eq!(
            preview_of(&made, Some(&change)),
            Some((PREVIEW.to_string(), spec))
        );
    }

    /// Changing only the way of use keeps the stored control: it is read as the deck reads it.
    #[test]
    fn a_stored_level_with_the_same_target_keeps_its_control() {
        let stored = level("vol", LevelOf::Pc, "", LevelHow::Wheel);
        let made = Made::new(
            Choice::Level,
            level("vol", LevelOf::Pc, "", LevelHow::Slider),
        );
        let change = changing(&stored);
        let (id, spec) = control_of(&made, Some(&change)).expect("a level");
        assert_eq!(id, "vol");
        assert_eq!(spec.how, LevelHow::Slider);
        assert_eq!(preview_of(&made, Some(&change)), None);
    }

    /// A program's level changed to another program is a control of its own, too.
    #[test]
    fn a_program_changed_to_another_program_is_a_control_of_its_own() {
        let stored = level("vol", LevelOf::Program, "calc", LevelHow::Slider);
        let made = Made::new(
            Choice::Level,
            level("vol", LevelOf::Program, "player", LevelHow::Slider),
        );
        assert_eq!(
            control_id(&made, Some(&changing(&stored))),
            PREVIEW,
            "another program is another control"
        );
    }

    /// A new level is read and set under the preview's id, never a stored one's.
    #[test]
    fn a_new_level_is_a_control_of_its_own() {
        let made = Made::new(Choice::Level, level("", LevelOf::Pc, "", LevelHow::Wheel));
        assert_eq!(control_id(&made, None), PREVIEW);
        assert!(preview_of(&made, None).is_some());
    }

    /// While "How do you want to use it?" is shown for a change, the hero shows the
    /// level the button will be (the mic, say), not the stored one, which it is not any more.
    #[test]
    fn the_use_page_of_a_change_shows_the_level_chosen_and_not_the_stored_one() {
        let stored = level("vol", LevelOf::Pc, "", LevelHow::Wheel);
        let stored_made = Made::new(Choice::Level, stored.clone());
        let change = changing(&stored);
        let pick = crate::buttons::way::level::kind_pick(LevelOf::Mic);
        let shown = on_use_page(&Page::Use(pick), Some(&stored_made), Some(&change))
            .expect("a level is shown");
        assert_eq!(
            shown.form.level.as_ref().map(|level| level.of),
            Some(LevelOf::Mic),
            "the mic is shown on the way of use"
        );
        assert_eq!(
            on_use_page(&Page::Sound, Some(&stored_made), Some(&change))
                .expect("a level")
                .form
                .level
                .as_ref()
                .map(|level| level.of),
            Some(LevelOf::Pc),
            "any other page keeps the stored button"
        );
    }
}
