//! Dragging a row of the steps: the row lies over the others, a drag closes the controls that
//! were open, and a row held at the foot of a long list scrolls it.

use super::steps::{box_of, list_with, pause, shows};
use super::*;
use eframe::egui::{Event, Pos2, Role};

/// Whether a slider (a volume's) is on the screen.
fn slider_shown(screen: &Screen) -> bool {
    screen
        .boxes
        .iter()
        .any(|(_, role, _)| *role == Role::Slider)
}

#[test]
fn a_drag_closes_the_controls_that_were_open() {
    let mut screen = list_with(vec![pause(1), super::steps::volume(10)]);
    screen.click_on("Volume 10%");
    screen.settle();
    assert!(slider_shown(&screen), "{:?}", screen.names);
    let from = box_of(&screen, "Move Wait 1 s").center();
    let to = box_of(&screen, "Volume 10%").center();
    screen.drag_to(from, to);
    assert!(
        !slider_shown(&screen),
        "the slider is still open: {:?}",
        screen.names
    );
    screen.drop_at(to);
}

#[test]
fn a_dragged_row_lies_over_the_rows_it_passes() {
    let mut screen = list_with(vec![pause(1), pause(2), pause(3)]);
    let from = box_of(&screen, "Move Wait 1 s").center();
    let to = Pos2::new(from.x, box_of(&screen, "Wait 3 s").center().y + 4.0);
    screen.drag_to(from, to);
    let order: Vec<&str> = screen
        .words
        .iter()
        .map(|(word, _)| word.as_str())
        .filter(|word| word.starts_with("Wait "))
        .collect();
    assert_eq!(
        order.last().copied(),
        Some("Wait 1 s"),
        "the dragged row is drawn last: {order:?}"
    );
    screen.drop_at(to);
}

#[test]
fn a_row_held_at_the_foot_of_a_long_list_scrolls_it() {
    let steps: Vec<_> = (0..12).map(|index| pause(index + 1)).collect();
    let mut screen = list_with(steps);
    screen.size = eframe::egui::vec2(1000.0, 640.0);
    screen.settle();
    assert!(!shows(&screen, "Wait 12 s"), "{:?}", screen.shown());
    let from = box_of(&screen, "Move Wait 1 s").center();
    // Just above "If a step fails", which is the foot of the list.
    let to = Pos2::new(from.x, screen.at("If a step fails").y - 22.0);
    eprintln!(
        "DBGT from={from:?} heading={:?} to={to:?}",
        screen.at("If a step fails")
    );
    screen.drag_to(from, to);
    for _ in 0..40 {
        screen.frame(vec![Event::PointerMoved(to)]);
    }
    assert!(
        shows(&screen, "Wait 12 s"),
        "the list did not scroll: {:?}",
        screen.shown()
    );
    screen.drop_at(to);
}
