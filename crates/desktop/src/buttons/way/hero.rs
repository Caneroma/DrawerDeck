//! The left column of the last page: the made button as it will look, with its
//! picture and name popping in when they change, and under the sentence Try it
//! and what the try said. The try runs through the same outcome code as a button
//! of the column (`edit_model::outcome_of`), and the run is the service's own.

use deck_host::macros::registry::MacroKind;
use eframe::egui::{self, Color32, Id, Painter, Rect, Sense, TextureId, Ui, pos2, vec2};

use super::Tried;
use super::demo;
use super::nav;
use super::options;
use super::sheet::Step;
use super::steps::{self, RunRow};
use super::{Made, Way};
use crate::buttons::choices::Choice;
use crate::buttons::deck::{shown_form, tint_of};
use crate::buttons::edit_model::{Outcome, heading};
use crate::buttons::edit_parts::place;
use crate::buttons::edit_try::{self, Asked};
use crate::look::colors::{INK, RUNNING, SLATE, SOFT, TEXT};
use crate::look::fonts;
use crate::look::key::{self, Button, Face, KeySpec, Skin, Width};

/// Try it, 44px high, under the sentence.
const TRY_HEIGHT: f32 = 44.0;
/// What a try says: at least 42 high.
const SAID_HEIGHT: f32 = 42.0;
/// The question of a button that asks first, in the place of Try it.
const ASK_HEIGHT: f32 = 120.0;
/// The colour of a try that worked, and of a failed one's words.
const WORKED: egui::Color32 = egui::Color32::from_rgb(0x8F, 0xEF, 0xC4);
use super::steps::FAILED_WORDS;
/// The name on the button's face, and the words of a try and of the labels.
const HERO_CAP: f32 = 17.0;
/// The second line of a switch on the left: 13px, under the name.
const HERO_WORD: f32 = 13.0;
const LABEL_SIZE: f32 = 15.0;

/// How long the picture and the name take to pop in on the left, after a change.
const POP_SECS: f64 = 0.34;

/// How far the picture and the name have popped in, 0 to 1: the time since the
/// picture or the name last changed, read from the frame clock. Reduced motion
/// shows them at once.
fn pop_progress(ui: &mut Ui, look: &str) -> f32 {
    let now = ui.input(|input| input.time);
    let id = Id::NULL.with("way-hero-look");
    let shown = ui.ctx().data(|data| data.get_temp::<(String, f64)>(id));
    let since = match shown {
        Some((kept, since)) if kept == look => since,
        _ => {
            ui.ctx()
                .data_mut(|data| data.insert_temp(id, (look.to_string(), now)));
            now
        }
    };
    if crate::look::motion::reduced() {
        return 1.0;
    }
    let t = ((now - since) / POP_SECS).clamp(0.0, 1.0) as f32;
    if t < 1.0 {
        ui.ctx().request_repaint();
    }
    t
}

/// How the made button stands in the left column: a switch (mic, sound, a
/// button that shows on and off) shows as on, lit with its lamp and its word on the second line; the others stand at rest with no lamp and no word.
/// Pure.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stands {
    pub lit: bool,
    pub word: Option<String>,
}

pub fn stands(made: &Made) -> Stands {
    let switch = matches!(made.choice, Choice::Mic | Choice::Sound) || made.form.switch.is_some();
    Stands {
        lit: switch,
        word: switch.then(|| options::words_of(&made.form).0),
    }
}

/// A mic button's two looks, side by side with their words under them: what it shows while it is
/// on and while muted, or, for a hold-to-talk tile, while held and after. The words take two lines.
pub fn mic_looks(ui: &mut Ui, at: Rect, made: &Made) {
    let talk = made.choice == Choice::Talk;
    let muted_first = talk && super::talk::muted_of(&made.form);
    let (first, second) = if talk {
        ("While you hold it", "When you let go")
    } else {
        ("While it is on", "While it is muted")
    };
    let gap = 14.0;
    let side = ((at.width() - gap) / 2.0).min(100.0);
    let height = side * 0.96;
    let left = at.center().x - side - gap / 2.0;
    for (index, words) in [first, second].into_iter().enumerate() {
        let muted = (index == 1) != muted_first;
        let look = demo::Mini {
            name: "",
            word: Some(if muted { "Muted" } else { "On" }),
            picture: if muted {
                "microphone-slash"
            } else {
                "microphone"
            },
            colour: if muted {
                super::results::CORAL
            } else {
                super::results::GREEN
            },
            lit: !muted,
            lamp: Some(!muted),
        };
        let x = left + index as f32 * (side + gap);
        let face = Rect::from_min_size(pos2(x, at.top()), vec2(side, height));
        // Where the first is drawn is kept: a button that is added flies from here.
        if index == 0 {
            ui.ctx()
                .data_mut(|data| data.insert_temp(crate::buttons::flight::hero_id(), face));
        }
        demo::key(ui.painter(), face, &look, &made.form.label);
        // A screen reader is told the look and when it shows.
        let told = format!(
            "{}, {}: {words}",
            made.form.label,
            look.word.unwrap_or_default()
        );
        ui.interact(
            face,
            Id::NULL.with(("way-hero-look", index)),
            Sense::hover(),
        )
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, told.clone()));
        let galley = ui
            .painter()
            .layout(words.to_owned(), fonts::text(14.0), SOFT, side);
        ui.painter()
            .galley(pos2(x, face.bottom() + 12.0), galley, SOFT);
    }
}

/// The left column's button: the made button as it will look, with its picture
/// and name on its face, and its lamp and word when it is a switch. The picture
/// and the name pop in when they change.
/// A `logo` stands in the picture's place, with its colour when the button takes that.
pub fn hero_key(ui: &mut Ui, at: Rect, made: &Made, logo: Option<(TextureId, Option<&str>)>) {
    // Where it is drawn is kept: a button that is added flies from here.
    ui.ctx()
        .data_mut(|data| data.insert_temp(crate::buttons::flight::hero_id(), at));
    // A talk tile is drawn as its mute setting says, whatever its file holds (`choices::talk_look`).
    let (tint, picture) = if made.choice == Choice::Talk {
        let look = crate::buttons::choices::talk_look(&made.form);
        (tint_of(look.colour), look.picture.to_string())
    } else {
        let (picture, colour) = shown_form(&made.form);
        (tint_of(&colour), picture.to_string())
    };
    let tint = logo.and_then(|(_, colour)| colour).map_or(tint, tint_of);
    let logo = logo.map(|(texture, _)| texture);
    let name = made.form.label.clone();
    let stands = stands(made);
    let progress = pop_progress(
        ui,
        &format!("{picture}|{logo:?}|{name}|{}", made.form.colour),
    );
    let eased = crate::look::motion::POP.at(progress);
    let scale = 0.7 + 0.3 * eased;
    let spec = KeySpec {
        id: Id::NULL.with("way-hero"),
        name: name.clone(),
        size: at.size(),
        shape: key::DECK,
        skin: Skin::tint(tint),
        lit: stands.lit,
        on: stands.lit,
        chosen: false,
        enabled: true,
        selected: None,
        held: false,
    };
    let ink = stands.lit;
    let words = stands.word.clone();
    let mut child = place(ui, at);
    key::key_with_sense(
        &mut child,
        &spec,
        Sense::hover(),
        |painter: &Painter, face: &Face| {
            let rect = face.rect;
            let (text, picture_colour) = if ink { (INK, INK) } else { (TEXT, tint.bright) };
            let picture_size = 34.0 * scale;
            let centre = pos2(rect.left() + 12.0 + 17.0, rect.top() + 11.0 + 17.0);
            if let Some(logo) = logo {
                key::logo(painter, centre, picture_size, logo, Color32::WHITE);
            } else {
                key::picture(painter, centre, &picture, picture_size, picture_colour);
            }
            if ink {
                // The lamp of an on key: 15px, at 11px from the top and the right.
                let lamp = Rect::from_min_size(
                    pos2(rect.right() - 11.0 - 15.0, rect.top() + 11.0),
                    vec2(15.0, 15.0),
                );
                key::paint_lamp(painter, lamp, key::Lamp::On, 0.0);
            }
            let bottom = rect.bottom() - 9.0;
            let word = words.as_ref().map(|word| {
                painter.layout(
                    word.clone(),
                    fonts::text(HERO_WORD),
                    text,
                    rect.width() - 24.0,
                )
            });
            let word_top = word.as_ref().map_or(bottom, |word| bottom - word.size().y);
            if let Some(word) = word {
                painter.galley(pos2(rect.left() + 12.0, word_top), word, text);
            }
            let galley = painter.layout(
                name.clone(),
                fonts::medium(HERO_CAP),
                text,
                rect.width() - 24.0,
            );
            let top = word_top - galley.size().y - if words.is_some() { 2.0 } else { 0.0 };
            painter.galley(pos2(rect.left() + 12.0, top), galley, text);
        },
    );
}

/// The colour of what a try says: running in amber, worked in green, failed in
/// coral, and soft for what did not start.
fn said_colour(outcome: &Outcome) -> egui::Color32 {
    match outcome {
        Outcome::Running { .. } | Outcome::Open { .. } => RUNNING,
        Outcome::Worked { .. } => WORKED,
        Outcome::Failed { .. } => FAILED_WORDS,
        Outcome::Stopped | Outcome::NotReady { .. } => SOFT,
    }
}

/// What a try says, in one line: the heading, then the detail that goes with
/// it. A program says only that it is open, or that it worked; a button that
/// is not a script says only that it worked, and a script says how long it took.
/// A failure says why. `script` is whether the button runs a script. Pure.
pub fn said(outcome: &Outcome, script: bool, next: Option<&str>) -> String {
    let detail = match outcome {
        Outcome::Running { elapsed } => elapsed.clone(),
        Outcome::Open { .. } | Outcome::Stopped => String::new(),
        Outcome::Worked { .. } if !script => next.unwrap_or("").to_string(),
        Outcome::Worked { took } => took.clone(),
        Outcome::Failed { reason, help } => [reason.as_str(), help.as_str()]
            .into_iter()
            .filter(|words| !words.is_empty())
            .collect::<Vec<_>>()
            .join(" "),
        Outcome::NotReady { reason } => reason.clone(),
    };
    if detail.is_empty() {
        heading(outcome).to_string()
    } else {
        format!("{} {detail}", heading(outcome))
    }
}

/// Try it, and under it what the try said. A button that asks first shows its
/// question in place of Try it. Returns the step of the press or the answer.
pub fn try_area(ui: &mut Ui, hero: Rect, top: f32, way: &mut Way) -> Step {
    let Some(made) = way.made.clone() else {
        return Step::Stay;
    };
    // A script and a button of several steps stop while they run: Stop stands in place of Try it.
    let script = matches!(made.form.kind, MacroKind::Script | MacroKind::Steps)
        || (made.form.kind == MacroKind::Open && made.form.quiet);
    let width = hero.width() - 48.0;
    if way.tried == Tried::Asking {
        let at = Rect::from_min_size(pos2(hero.left() + 24.0, top), vec2(width, ASK_HEIGHT));
        return match edit_try::ask(ui, at, &made.form.label, true) {
            Asked::Yes => {
                way.tried = Tried::Nothing;
                Step::Try(true)
            }
            Asked::No => {
                way.tried = Tried::Nothing;
                Step::Stay
            }
            Asked::Nothing => Step::Stay,
        };
    }
    // While a tried script runs, Stop stands in place of Try it.
    let running = script && matches!(way.shown, Some(Outcome::Running { .. }));
    // A start that is being made waits for its answer: "One moment" stands in place of Try it, and does nothing.
    let starting = matches!(way.tried, Tried::Starting(_));
    let (words, picture, id) = if running {
        ("Stop", "stop-circle", Id::NULL.with("way-stop"))
    } else if starting {
        ("One moment", "play", Id::NULL.with("way-try-starting"))
    } else {
        ("Try it", "play", Id::NULL.with("way-try"))
    };
    let text = ui
        .painter()
        .layout_no_wrap(words.to_owned(), fonts::medium(LABEL_SIZE), TEXT)
        .size()
        .x;
    let button_width = 2.0 * 16.0 + 20.0 + 8.0 + text;
    let at = Rect::from_center_size(
        pos2(hero.center().x, top + TRY_HEIGHT / 2.0),
        vec2(button_width, TRY_HEIGHT),
    );
    nav::register(ui.ctx(), id, at);
    let button = Button {
        picture: Some(picture),
        words: Some(words),
        tint: SLATE,
        width: Width::Exact(button_width, 44.0),
        ..Button::new(id, words)
    };
    let pressed = key::button(&mut place(ui, at), &button).acted && !starting;
    let said_at = Rect::from_min_size(
        pos2(hero.left() + 24.0, at.bottom() + 14.0),
        vec2(hero.width() - 48.0, SAID_HEIGHT),
    );
    if let Some(outcome) = way.shown.clone() {
        let galley = ui.painter().layout(
            said(&outcome, script, way.shown_next),
            fonts::text(LABEL_SIZE),
            said_colour(&outcome),
            said_at.width(),
        );
        let x = said_at.center().x - galley.size().x / 2.0;
        ui.painter()
            .galley(pos2(x, said_at.top()), galley, said_colour(&outcome));
    }
    match (pressed, running) {
        (true, true) => Step::Stop,
        (true, false) => Step::Try(false),
        (false, _) => Step::Stay,
    }
}

/// The height of a row of the steps of a try.
const RUN_ROW: f32 = 24.0;
const RUN_SIZE: f32 = 14.0;

/// The steps of the last try, one row each under its outcome: the name, and the state of the
/// step in its colour. A long list scrolls in the room that is left under the outcome.
pub fn run_rows(ui: &mut Ui, hero: Rect, top: f32, way: &Way) {
    let steps = way
        .made
        .as_ref()
        .is_some_and(|made| made.form.kind == MacroKind::Steps);
    if !steps || way.run_rows.is_empty() {
        return;
    }
    let rows = Rect::from_min_max(
        pos2(
            hero.left() + 24.0,
            top + TRY_HEIGHT + 14.0 + SAID_HEIGHT + 8.0,
        ),
        pos2(hero.right() - 24.0, hero.bottom() - 12.0),
    );
    if rows.height() < RUN_ROW {
        return;
    }
    let mut child = place(ui, rows);
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(&mut child, |ui| {
            for row in &way.run_rows {
                run_row(ui, row, rows.width());
            }
        });
}

/// One row of a try: the name cut with an ellipsis, and at its right the reason the PC gives, or else
/// the state of the step.
fn run_row(ui: &mut Ui, row: &RunRow, width: f32) {
    let (at, _) = ui.allocate_exact_size(vec2(width, RUN_ROW), Sense::hover());
    let (words, colour) = steps::state_words(row);
    let painter = ui.painter().clone();
    let galley = crate::look::key::cut_galley(
        &painter,
        &words,
        fonts::text(RUN_SIZE),
        colour,
        width * 0.55,
    );
    // The name and the state stand on one line: both are centred on the row's middle.
    let name_width = at.width() - galley.size().x - 12.0;
    let name = crate::look::key::cut_galley(
        &painter,
        row.name.as_str(),
        fonts::text(RUN_SIZE),
        TEXT,
        name_width,
    );
    painter.galley(
        pos2(at.left(), at.center().y - name.size().y / 2.0),
        name,
        TEXT,
    );
    let top = at.center().y - galley.size().y / 2.0;
    painter.galley(pos2(at.right() - galley.size().x, top), galley, colour);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_that_is_open_says_so_and_no_time_is_given() {
        let open = Outcome::Open {
            elapsed: "0:05".into(),
        };
        assert_eq!(said(&open, true, None), "It is open.");
    }

    #[test]
    fn a_program_or_a_key_that_worked_says_it_worked_and_no_time() {
        let worked = Outcome::Worked {
            took: "Open for 2 minutes.".into(),
        };
        assert_eq!(said(&worked, false, None), "It worked.");
        assert_eq!(
            said(&worked, false, Some("It counts from the next call on.")),
            "It worked. It counts from the next call on.",
            "a mic of a program that is not recording says the press counts from its next call"
        );
    }

    #[test]
    fn a_script_that_worked_says_how_long_it_took() {
        let worked = Outcome::Worked {
            took: "Took 2 seconds.".into(),
        };
        assert_eq!(said(&worked, true, None), "It worked. Took 2 seconds.");
    }

    #[test]
    fn a_script_that_runs_says_how_long_it_has_run() {
        let running = Outcome::Running {
            elapsed: "0:05".into(),
        };
        assert_eq!(said(&running, true, None), "Running 0:05");
    }

    #[test]
    fn a_failure_says_why_and_what_to_do() {
        let failed = Outcome::Failed {
            reason: "Not installed on this PC.".into(),
            help: "Install it first.".into(),
        };
        assert_eq!(
            said(&failed, true, None),
            "It did not work. Not installed on this PC. Install it first."
        );
    }
}

#[cfg(test)]
mod stands_tests {
    use super::*;
    use crate::macros::model::MacroForm;

    fn made(choice: Choice) -> Made {
        Made {
            choice,
            form: MacroForm::default(),
            base: String::new(),
            nameless: false,
            offered: (String::new(), ""),
            own_rows: false,
            own_picture: false,
            own_colour: false,
        }
    }

    /// A switch stands on as on, with its lamp and its word; the rest stand at rest.
    #[test]
    fn a_switch_stands_lit_with_its_word_and_the_rest_at_rest() {
        let mut shows = made(Choice::Keys);
        shows.form.switch = Some(deck_host::macros::Switch::default());
        for made in [made(Choice::Mic), made(Choice::Sound), shows] {
            let (choice, stands) = (made.choice, stands(&made));
            assert!(stands.lit, "{choice:?}");
            assert_eq!(stands.word.as_deref(), Some("On"), "{choice:?}");
        }
        for choice in [Choice::Keys, Choice::Lock, Choice::Program, Choice::Script] {
            assert_eq!(
                stands(&made(choice)),
                Stands {
                    lit: false,
                    word: None
                },
                "{choice:?}"
            );
        }
    }
}
