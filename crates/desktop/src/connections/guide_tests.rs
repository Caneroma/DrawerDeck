//! The guides drawn without a screen: their tables, the keyboard, what stays when a sheet is
//! closed, and that no secret is painted. Nothing here opens a page or asks a website.

use eframe::egui::{self, Event, Key, Modifiers, Pos2, Rect, Shape, pos2, vec2};

use super::*;
use crate::connections::{ConnectionsView, discord, get, github, others};

const SECRET: &str = "abcdefgh12345678abcdefgh12345678";
const PASSWORD_TYPED: &str = "fake-obs-password";

fn all() -> Vec<&'static Guide> {
    let mut all = vec![&discord::GUIDE, &others::GUIDE, &github::GUIDE];
    all.extend(
        [
            Get::Docker,
            Get::DockerStopped,
            Get::DockerRights,
            Get::Steam,
            Get::Claude,
            Get::Codex,
            Get::OpenCode,
            Get::Antigravity,
        ]
        .map(get::page),
    );
    all
}

#[test]
fn every_step_has_a_title_and_words_and_its_bold_marks_are_closed() {
    for guide in all() {
        let listed: usize = guide.groups.iter().map(|(_, count)| count).sum();
        assert_eq!(listed, guide.steps.len(), "{}", guide.name);
        for step in guide.steps {
            assert!(!step.title.is_empty() && !step.head.is_empty());
            assert!(
                !step.text.is_empty() || !step.list.is_empty(),
                "{}: {} has no words",
                guide.name,
                step.title
            );
            let facts = step.facts.iter().map(|fact| fact.words);
            for words in step.list.iter().copied().chain(facts).chain([step.text]) {
                assert_eq!(words.matches("**").count() % 2, 0, "{words}");
            }
        }
    }
}

#[test]
fn the_bold_words_are_the_marked_ones_and_read_aloud_without_marks() {
    assert_eq!(
        parts("Press **Create**."),
        [("Press ", false), ("Create", true), (".", false)]
    );
}

#[test]
fn a_step_is_named_by_its_number_of_all_and_before_you_start_has_none() {
    assert_eq!(discord::GUIDE.number(0), None);
    assert_eq!(discord::GUIDE.count(), 8);
    assert_eq!(others::GUIDE.count(), 4);
    assert_eq!(others::GUIDE.said(3), "Step 3 of 4, Copy the password");
    assert_eq!(github::GUIDE.said(0), "Step 1 of 2, Get GitHub's own tool");
    assert_eq!(get::page(Get::Steam).said(0), "Get Steam");
}

#[test]
fn next_marks_a_step_done_and_stops_at_the_last() {
    let mut progress = Progress::default();
    progress.next(3);
    assert_eq!(progress.at, 1);
    assert!(progress.is_done(0) && !progress.is_done(1));
    progress.go(2);
    progress.next(3);
    assert_eq!(progress.at, 2);
}

/// A window 1200 x 800 showing Discord's guide, frame by frame.
struct Screen {
    ctx: egui::Context,
    view: ConnectionsView,
    time: f64,
    words: Vec<String>,
}

impl Screen {
    fn new(at: usize) -> Self {
        let ctx = egui::Context::default();
        let mut definitions = egui::FontDefinitions::default();
        fonts::add_to(&mut definitions);
        ctx.set_fonts(definitions);
        let mut view = ConnectionsView::default();
        view.discord_guide.go(at);
        view.guide = Some(Which::Discord);
        let mut screen = Self {
            ctx,
            view,
            time: 0.0,
            words: Vec::new(),
        };
        screen.settle();
        screen
    }

    fn frame(&mut self, events: Vec<Event>) {
        self.time += 1.0 / 30.0;
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1200.0, 800.0))),
            time: Some(self.time),
            events,
            ..Default::default()
        };
        let view = &mut self.view;
        let mut output = self.ctx.run_ui(input, |ui| {
            let area = Rect::from_min_max(pos2(212.0, 0.0), pos2(1200.0, 800.0));
            match view.guide {
                Some(Which::Discord) => {
                    discord::guide(ui.ctx(), area, &|| Ok(()), None, view);
                }
                Some(Which::Obs) => {
                    others::guide(ui.ctx(), area, &|| Ok(()), None, view);
                }
                _ => {}
            }
        });
        output.textures_delta.clear();
        self.words.clear();
        for clipped in output.shapes {
            collect(&clipped.shape, &mut self.words);
        }
    }

    fn settle(&mut self) {
        for _ in 0..4 {
            self.frame(Vec::new());
        }
    }

    fn press(&mut self, key: Key) {
        for pressed in [true, false] {
            self.frame(vec![Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: Modifiers::NONE,
            }]);
        }
        self.settle();
    }

    fn focused(&self) -> Option<Id> {
        self.ctx.memory(|memory| memory.focused())
    }

    fn painted(&self, words: &str) -> bool {
        self.words.iter().any(|painted| painted.contains(words))
    }
}

fn collect(shape: &Shape, words: &mut Vec<String>) {
    match shape {
        Shape::Text(text) => words.push(text.galley.text().to_string()),
        Shape::Vec(shapes) => shapes.iter().for_each(|shape| collect(shape, words)),
        _ => {}
    }
}

#[test]
fn the_keyboard_starts_on_next_and_tab_goes_through_steps_back_next_and_the_x() {
    let mut screen = Screen::new(2);
    assert_eq!(screen.focused(), Some(next_id()));
    let mut order = vec![close_id()];
    order.extend((0..discord::GUIDE.steps.len()).map(step_id));
    order.extend([back_id(), next_id()]);
    for id in order {
        screen.press(Key::Tab);
        assert_eq!(screen.focused(), Some(id), "{id:?}");
    }
}

#[test]
fn the_arrows_move_down_the_steps_and_enter_opens_one() {
    let mut screen = Screen::new(2);
    screen.press(Key::Tab);
    screen.press(Key::Tab);
    screen.press(Key::Tab);
    assert_eq!(screen.focused(), Some(step_id(1)));
    screen.press(Key::ArrowDown);
    assert_eq!(screen.focused(), Some(step_id(2)));
    screen.press(Key::ArrowDown);
    screen.press(Key::Enter);
    assert_eq!(screen.view.discord_guide.at, 3);
}

#[test]
fn esc_closes_and_the_guide_opens_again_at_the_same_step_with_its_fields() {
    let mut screen = Screen::new(6);
    screen.view.discord_client_id = "12345678901234567".into();
    screen.view.discord_secret = SECRET.into();
    screen.settle();
    screen.press(Key::Escape);
    assert_eq!(screen.view.guide, None);
    screen.view.open_guide(Which::Discord);
    screen.settle();
    assert_eq!(screen.view.discord_guide.at, 6);
    assert_eq!(screen.view.discord_client_id, "12345678901234567");
    assert_eq!(screen.view.discord_secret, SECRET);
    assert!(screen.painted("Copy the Client ID"));
    assert!(screen.painted("12345678901234567"));
}

#[test]
fn no_secret_is_painted_at_any_step() {
    for at in 0..discord::GUIDE.steps.len() {
        let mut screen = Screen::new(at);
        screen.view.discord_secret = SECRET.into();
        screen.view.obs_password = PASSWORD_TYPED.into();
        screen.settle();
        assert!(!screen.painted(SECRET), "step {at}");
        assert!(!screen.painted(PASSWORD_TYPED), "step {at}");
    }
    for at in 0..others::GUIDE.steps.len() {
        let mut screen = Screen::new(0);
        screen.view.guide = Some(Which::Obs);
        screen.view.obs_guide.go(at);
        screen.view.obs_password = PASSWORD_TYPED.into();
        screen.settle();
        assert!(
            screen.painted(others::GUIDE.steps[at].head),
            "OBS step {at}"
        );
        assert!(!screen.painted(PASSWORD_TYPED), "OBS step {at}");
    }
}
