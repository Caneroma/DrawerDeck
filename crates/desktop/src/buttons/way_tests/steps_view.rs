//! The list of steps keeps what has the focus in view: a keyboard walk through twelve steps at
//! 1000x640 (down, to "Add a step" and "If a step fails", and back with Shift+Tab), a row moved out
//! of view with Alt, the wheel, and a step added at the end with its controls.

use super::steps::{box_of, list_with, pause, scroll_list_down, shows, tab_to_row};
use super::*;
use crate::buttons::way::steps as way_steps;
use eframe::egui::{Id, Pos2, Rect};

/// The part of the window the list shows: from under its heading to above "If a step fails".
fn viewport(screen: &Screen) -> Rect {
    let top = screen.at("Steps, one after another").y + 19.0;
    let bottom = screen.at("If a step fails").y - 28.0;
    Rect::from_min_max(Pos2::new(0.0, top), Pos2::new(screen.size.x, bottom))
}

/// The rectangle of the widget that has the keyboard, if it has been drawn.
fn focused_rect(screen: &Screen) -> Option<(Id, Rect)> {
    let id = screen.ctx.memory(|memory| memory.focused())?;
    screen
        .ctx
        .read_response(id)
        .map(|response| (id, response.rect))
}

/// The page: where every focused widget must be at least in part.
fn window(screen: &Screen) -> Rect {
    Rect::from_min_size(Pos2::ZERO, screen.size)
}

/// Asserts the focused widget is wholly in the list, when it is one of the list's; otherwise it
/// is wholly in the window.
fn assert_focus_in_view(screen: &Screen, in_list: bool, step: &str) {
    let (id, rect) =
        focused_rect(screen).unwrap_or_else(|| panic!("nothing has the focus at {step}"));
    let area = if in_list {
        viewport(screen)
    } else {
        window(screen)
    };
    assert!(
        area.contains(rect.min) && area.contains(rect.max),
        "{step}: the focused {id:?} at {rect:?} is not inside {area:?}"
    );
}

fn steps_on_a_long_list() -> Screen {
    let steps: Vec<_> = (0..12).map(|index| pause(index + 1)).collect();
    let mut screen = list_with(steps);
    screen.size = eframe::egui::vec2(1000.0, 640.0);
    screen.settle();
    screen
}

#[test]
fn the_keyboard_keeps_the_focused_step_in_view_down_and_back_up() {
    let mut screen = steps_on_a_long_list();
    tab_to_row(&mut screen, 0);
    assert_focus_in_view(&screen, true, "the first row");
    for index in 1..12 {
        for _ in 0..40 {
            if screen.ctx.memory(|memory| memory.focused())
                == Some(way_steps::row_id(
                    &screen.view.way.as_ref().expect("the way").steps,
                    index,
                ))
            {
                break;
            }
            screen.press(Key::Tab);
            if let Some((id, _)) = focused_rect(&screen)
                && id != way_steps::add_id()
                && id != way_steps::fail_id()
            {
                assert_focus_in_view(&screen, true, &format!("Tab towards row {index}"));
            }
        }
        assert_focus_in_view(&screen, true, &format!("row {index}"));
    }
    for _ in 0..40 {
        if screen.ctx.memory(|memory| memory.focused()) == Some(way_steps::add_id()) {
            break;
        }
        screen.press(Key::Tab);
    }
    assert_focus_in_view(&screen, true, "Add a step");
    screen.press(Key::Tab);
    assert_focus_in_view(&screen, false, "If a step fails");
    for _ in 0..40 {
        if screen.ctx.memory(|memory| memory.focused())
            == Some(way_steps::row_id(
                &screen.view.way.as_ref().expect("the way").steps,
                0,
            ))
        {
            break;
        }
        screen.shift(Key::Tab);
        if let Some((id, _)) = focused_rect(&screen)
            && id != way_steps::fail_id()
            && id != way_steps::add_id()
        {
            assert_focus_in_view(&screen, true, "Shift+Tab back up");
        }
    }
    assert_focus_in_view(&screen, true, "the first row again");
}

#[test]
fn alt_moves_a_row_out_of_view_and_the_row_stays_in_view_with_the_keyboard() {
    let mut screen = steps_on_a_long_list();
    tab_to_row(&mut screen, 0);
    for _ in 0..10 {
        screen.press_with(Key::ArrowDown, Modifiers::ALT);
    }
    assert_focus_in_view(&screen, true, "the row moved to the tenth place");
}

#[test]
fn the_wheel_still_scrolls_the_list() {
    let mut screen = steps_on_a_long_list();
    assert!(!shows(&screen, "Wait 12 s"));
    scroll_list_down(&mut screen);
    assert!(shows(&screen, "Wait 12 s"), "{:?}", screen.shown());
}

#[test]
fn a_step_added_at_the_end_is_in_view_with_its_controls() {
    let steps: Vec<_> = (0..11).map(|index| pause(index + 1)).collect();
    let mut screen = list_with(steps);
    screen.size = eframe::egui::vec2(1000.0, 640.0);
    screen.settle();
    tab_to_row(&mut screen, 0);
    for _ in 0..40 {
        if screen.ctx.memory(|memory| memory.focused()) == Some(way_steps::add_id()) {
            break;
        }
        screen.press(Key::Tab);
    }
    screen.press(Key::Enter);
    screen.settle();
    screen.press(Key::ArrowDown);
    screen.press(Key::ArrowDown);
    screen.press(Key::Enter);
    screen.settle();
    let slider = box_of(&screen, "Volume 50%");
    let area = viewport(&screen);
    assert!(
        area.contains(slider.min) && area.contains(slider.max),
        "{slider:?} is not in {area:?}"
    );
}
