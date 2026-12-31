//! "Sound and mic": "What is it for?" with four answers, and the page of each: the mic, the sound
//! (the whole PC or one program) and the media keys. The answers of a page are data (`cards`), so
//! what a press does (`press`) and what a stored button is marked "Now" on (`is_now`) are read in
//! one place. What this PC cannot do is not offered.

use eframe::egui::{Id, Rect, Ui, pos2, vec2};

use super::change::{self, Change};
use super::demo::{self, Art, Mini};
use super::few_pick;
use super::level::{self, How, Pick};
use super::parts::{self, Card, Label, column_count, row, scrolled};
use super::reach::{self, Reach};
use super::results::{self, BLUE, CORAL, CYAN, GREEN, SLATE, VIOLET};
use super::sheet::Step;
use super::talk;
use super::use_page;
use super::what;
use super::{Page, Way};
use crate::buttons::choices::Choice;
use crate::look::colors::SOFT;
use deck_host::macros::level::{LevelHow, LevelOf};

pub const TITLE: &str = "What is it for?";
pub const MIC_TITLE: &str = "What should your mic button do?";
pub const SPEAKER_TITLE: &str = "What should your sound button do?";
pub const MEDIA_TITLE: &str = "What should it do with your media?";
pub const WHOLE: [&str; 2] = ["The whole PC", "One program"];
const NOTE: (&str, &str) = (
    "The icon and color show your real mic.",
    " Muted somewhere else? The button knows it too.",
);
const TITLE_GAP: f32 = 16.0;
const CARD_HEIGHT: f32 = 104.0;
const COMPACT_HEIGHT: f32 = 84.0;
const CARD_GAP: f32 = 14.0;
const CARD_MIN: f32 = 230.0;

/// What an answer does.
#[derive(Clone, Debug, PartialEq)]
pub enum Answer {
    /// The next page of the way.
    Goto(Page),
    /// A thing of the search's table, by its title: made at once.
    Thing(&'static str),
    /// The hold-to-talk tile; true mutes the mic while held.
    Hold(bool),
    /// A level of the PC or of one program, used as a wheel, a slider or two buttons.
    Level(Pick, How),
}

/// One card of a page: its words, its look and what a press does.
pub struct Spec {
    pub title: &'static str,
    pub line: &'static str,
    pub look: Look,
    pub answer: Answer,
}

pub enum Look {
    /// A card with a picture in its ball.
    Ball(&'static str, &'static str),
    /// A card with a drawing of what it makes.
    Drawn(Art),
}

// The drawings of the keys, as constants so that a card can keep them.
const MIC_ON: Mini = Mini {
    name: "Mic",
    word: None,
    picture: "microphone",
    colour: GREEN,
    lit: true,
    lamp: Some(true),
};
const MIC_OFF: Mini = Mini {
    picture: "microphone-slash",
    colour: CORAL,
    lit: false,
    lamp: Some(false),
    ..MIC_ON
};
const MUTE_OPEN: [Mini; 2] = [MIC_ON, MIC_OFF];
const HOLD_TALK: [Mini; 2] = [
    Mini {
        name: "Hold",
        picture: "microphone-slash",
        colour: SLATE,
        lit: false,
        lamp: None,
        word: None,
    },
    Mini {
        name: "Hold",
        ..MIC_ON
    },
];
const HOLD_MUTE: [Mini; 2] = [
    Mini {
        name: "Hold",
        ..MIC_ON
    },
    Mini {
        name: "Hold",
        ..MIC_OFF
    },
];
const SOUND_KEYS: [Mini; 2] = [
    Mini {
        name: "Sound",
        picture: "speaker-high",
        ..MIC_ON
    },
    Mini {
        name: "Sound",
        picture: "speaker-slash",
        ..MIC_OFF
    },
];

const TWO_KEYS: [Mini; 2] = [
    Mini {
        name: "Quieter",
        word: None,
        picture: "speaker-low",
        colour: CYAN,
        lit: false,
        lamp: None,
    },
    Mini {
        name: "Louder",
        word: None,
        picture: "speaker-high",
        colour: CYAN,
        lit: false,
        lamp: None,
    },
];
const ONE_LOUDER: [Mini; 1] = [TWO_KEYS[1]];
const ONE_QUIETER: [Mini; 1] = [TWO_KEYS[0]];

fn drawn(title: &'static str, line: &'static str, art: Art, answer: Answer) -> Spec {
    Spec {
        title,
        line,
        look: Look::Drawn(art),
        answer,
    }
}

fn ball(
    title: &'static str,
    line: &'static str,
    picture: &'static str,
    colour: &'static str,
    answer: Answer,
) -> Spec {
    Spec {
        title,
        line,
        look: Look::Ball(picture, colour),
        answer,
    }
}

/// The level of a stored button, when it is one.
fn level_of(change: Option<&Change>) -> Option<LevelOf> {
    change
        .filter(|change| change.choice == Choice::Level)
        .and_then(|change| change.form.level.as_ref())
        .map(|level| level.of)
}

/// The cards of a page of "Sound and mic", for what this PC can do (`reach`). A stored button
/// that already is something this PC cannot do keeps its card. `here` is the Music tile the open
/// deck has.
pub fn cards(page: &Page, reach: Reach, change: Option<&Change>, here: Option<&str>) -> Vec<Spec> {
    let changes = change.map(|change| change.choice);
    let offers = |of: LevelOf| level::offered(of, reach.levels) || level_of(change) == Some(of);
    let mut list = Vec::new();
    match page {
        Page::Mic => {
            list.push(drawn(
                "Mute and open",
                "Press once, press again",
                Art::Keys(&MUTE_OPEN),
                Answer::Thing("Mute my mic"),
            ));
            list.push(drawn(
                "Hold to talk",
                "Open only while you hold it",
                Art::Keys(&HOLD_TALK),
                Answer::Hold(false),
            ));
            list.push(drawn(
                "Hold to mute",
                "Muted only while you hold it",
                Art::Keys(&HOLD_MUTE),
                Answer::Hold(true),
            ));
            if offers(LevelOf::Mic) {
                list.push(drawn(
                    "How loud it is",
                    "A wheel or a slider",
                    Art::Wheel,
                    Answer::Goto(Page::Use(level::kind_pick(LevelOf::Mic))),
                ));
            }
        }
        Page::Speaker(None) => {
            let pc = level::kind_pick(LevelOf::Pc);
            list.push(drawn(
                "Mute and open",
                "Press once, press again",
                Art::Keys(&SOUND_KEYS),
                Answer::Thing("Mute the sound"),
            ));
            if offers(LevelOf::Pc) {
                list.push(drawn(
                    "A wheel",
                    "Turn it without looking",
                    Art::Wheel,
                    Answer::Level(pc.clone(), How::Wheel),
                ));
                list.push(drawn(
                    "A slider",
                    "Set it to a place at once",
                    Art::Slider,
                    Answer::Level(pc.clone(), How::Slider),
                ));
            }
            // A stored Louder or Quieter shows the two keys apart, to mark the one it is. Two
            // buttons cannot be made out of one that is stored.
            if changes == Some(Choice::Volume) {
                list.push(drawn(
                    "Louder",
                    "One press, louder",
                    Art::Keys(&ONE_LOUDER),
                    Answer::Thing("Louder"),
                ));
                list.push(drawn(
                    "Quieter",
                    "One press, quieter",
                    Art::Keys(&ONE_QUIETER),
                    Answer::Thing("Quieter"),
                ));
            } else if change.is_none() && level::offered(LevelOf::Pc, reach.levels) {
                list.push(drawn(
                    "Two buttons",
                    "One for louder, one for quieter",
                    Art::Keys(&TWO_KEYS),
                    Answer::Level(pc, How::Two),
                ));
            }
        }
        Page::Speaker(Some(pick)) => {
            list.push(drawn(
                "A wheel",
                "Turn it without looking",
                Art::Wheel,
                Answer::Level(pick.clone(), How::Wheel),
            ));
            list.push(drawn(
                "A slider",
                "Set it to a place at once",
                Art::Slider,
                Answer::Level(pick.clone(), How::Slider),
            ));
        }
        Page::Media => {
            let player = if here.is_some() {
                results::ALREADY_LINE
            } else {
                "What is playing, with its buttons"
            };
            list.push(ball(
                "The player",
                player,
                "music-notes",
                VIOLET,
                Answer::Thing(results::MUSIC_TITLE),
            ));
            list.push(ball(
                "Play and pause",
                "Music and videos",
                "play",
                CYAN,
                Answer::Thing("Play and pause"),
            ));
            list.push(ball(
                "Next song",
                "One press",
                "skip-forward",
                CYAN,
                Answer::Thing("Next song"),
            ));
            list.push(ball(
                "Previous song",
                "One press",
                "skip-back",
                CYAN,
                Answer::Thing("Previous song"),
            ));
        }
        _ => {
            list.push(ball(
                "Microphone",
                "Mute it, hold to talk, or set how loud it is",
                "microphone",
                GREEN,
                Answer::Goto(Page::Mic),
            ));
            list.push(ball(
                "Sound",
                "Mute it, or make it louder and quieter",
                "speaker-high",
                CYAN,
                Answer::Goto(Page::Speaker(None)),
            ));
            list.push(ball(
                "Media",
                "The player, or one key for the next song",
                "music-notes",
                VIOLET,
                Answer::Goto(Page::Media),
            ));
            if reach.levels.few || changes == Some(Choice::Few) {
                list.push(ball(
                    few_pick::TILE,
                    "Choose where the sound goes",
                    few_pick::PICTURE,
                    BLUE,
                    Answer::Thing(few_pick::TILE),
                ));
            }
        }
    }
    list
}

/// What a press on an answer does.
pub fn press(answer: &Answer, way: &mut Way) -> Step {
    match answer {
        Answer::Goto(page) => Step::Forward(page.clone()),
        Answer::Thing(title) => {
            let found = results::thing_found(results::thing(title));
            what::take_at(&found, way.here.as_deref())
        }
        Answer::Hold(muted) => Step::Take(Choice::Talk, Box::new(results::hold_form(*muted))),
        Answer::Level(pick, how) => use_page::take(way, pick, *how),
    }
}

/// Whether the stored button is what this answer makes (or, for a page, one of its answers).
pub fn is_now(answer: &Answer, change: &Change) -> bool {
    match answer {
        Answer::Goto(page) => {
            // The level of the mic has its own page after the mic's: its card is the one it is.
            if matches!(page, Page::Use(pick) if pick.of == LevelOf::Mic) {
                level_of(Some(change)) == Some(LevelOf::Mic)
            } else {
                std::mem::discriminant(page)
                    == std::mem::discriminant(&change::page_of_change(change).0)
            }
        }
        Answer::Thing(title) => {
            change::now_of(&results::thing_found(results::thing(title)), Some(change))
        }
        Answer::Hold(muted) => {
            change.choice == Choice::Talk && talk::muted_of(&change.form) == *muted
        }
        Answer::Level(pick, how) => {
            let level = change.form.level.as_ref();
            change.choice == Choice::Level
                && level.is_some_and(|level| {
                    level.of == pick.of
                        && pick.only.as_ref().is_none_or(|only| {
                            level.command == only.command && level.args == only.args
                        })
                        && matches!(
                            (how, level.how),
                            (How::Wheel, LevelHow::Wheel) | (How::Slider, LevelHow::Slider)
                        )
                })
        }
    }
}

/// The title of a page.
pub fn title_of(page: &Page) -> &'static str {
    match page {
        Page::Mic => MIC_TITLE,
        Page::Speaker(_) => SPEAKER_TITLE,
        Page::Media => MEDIA_TITLE,
        _ => TITLE,
    }
}

/// Shows the page of the way that is shown, above `foot`. Returns the step of a press.
pub fn show(ui: &mut Ui, ask: Rect, foot: Rect, way: &mut Way, compact: bool) -> Step {
    let page = way.page().clone();
    let title = parts::title(ui, ask, title_of(&page));
    let mut top = ask.top() + title + TITLE_GAP;
    let reach = reach::now();
    let mut step = Step::Stay;
    // The whole PC or one program: the switch is there where this PC can do one program.
    if let Page::Speaker(pick) = &page
        && (pick.is_some() || level::offered(LevelOf::Program, reach.levels))
    {
        let at = Rect::from_min_size(pos2(ask.left(), top), vec2(ask.width(), 44.0));
        let chosen = usize::from(pick.is_some());
        match parts::tabs(ui, at, Id::NULL.with("way-sound-whole"), &WHOLE, chosen) {
            // The program is asked, again when one is chosen already.
            Some(1) => step = Step::Forward(Page::VolumeOf),
            Some(_) if chosen == 1 => {
                if let Some(last) = way.pages.last_mut() {
                    *last = Page::Speaker(None);
                }
            }
            _ => {}
        }
        top = at.bottom() + TITLE_GAP;
        if let Some(pick) = pick {
            // A stored button's program is named by its sentence, at the left.
            if way.change.is_none() {
                let at = pos2(ask.left(), top);
                top += parts::quiet(ui.painter(), at, &pick.name, ask.width()) + 4.0;
            }
            let note = parts::experimental_galley(ui.painter(), ask.width(), 15.0);
            let height = note.size().y;
            ui.painter().galley(pos2(ask.left(), top), note, SOFT);
            top += height + 10.0;
        }
    }
    let body = Rect::from_min_max(
        pos2(ask.left(), top),
        pos2(ask.right(), foot.top() - 8.0 - parts::ROOM),
    );
    let list = cards(&page, reach, way.change.as_ref(), way.here.as_deref());
    let drawn = list.iter().any(|spec| matches!(spec.look, Look::Drawn(_)));
    // A narrow card with "Now" has no room for its words: one card to a row then.
    let columns = if compact && !drawn && way.change.is_some() {
        1
    } else {
        column_count(body.width(), 2, CARD_MIN, CARD_GAP)
    };
    let height = match (drawn, compact) {
        (true, _) => demo::HEIGHT,
        (false, true) => COMPACT_HEIGHT,
        (false, false) => CARD_HEIGHT,
    };
    let mut pressed = None;
    scrolled(ui, body, |ui| {
        for (line, chunk) in list.chunks(columns).enumerate() {
            let cells = row(ui, columns, height, CARD_GAP);
            for (column, (cell, spec)) in cells.into_iter().zip(chunk).enumerate() {
                let id = Id::NULL.with(("way-sound", line * columns + column, spec.title));
                let now = way
                    .change
                    .as_ref()
                    .is_some_and(|change| is_now(&spec.answer, change));
                let hit = match &spec.look {
                    Look::Drawn(art) => demo::card(ui, cell, id, art, spec.title, spec.line, now),
                    Look::Ball(picture, colour) => {
                        let words = Label {
                            title: spec.title,
                            line: Some(spec.line),
                            key: now.then_some("Now"),
                        };
                        let kind = if compact { Card::Compact } else { Card::Big };
                        parts::card(ui, cell, id, picture, colour, &words, kind)
                    }
                };
                if hit {
                    pressed = Some(spec.answer.clone());
                }
            }
            ui.add_space(CARD_GAP);
        }
        if page == Page::Mic {
            ui.add_space(2.0);
            demo::state_note(ui, NOTE.0, NOTE.1);
        }
        Step::Stay
    });
    match pressed {
        Some(answer) => press(&answer, way),
        None => step,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use deck_host::levels::Offers;

    fn all() -> Reach {
        Reach {
            keys: true,
            mic: true,
            levels: Offers {
                pc: true,
                mic: true,
                program: true,
                light: true,
                keys: false,
                few: true,
            },
        }
    }

    fn titles(page: &Page, reach: Reach) -> Vec<&'static str> {
        cards(page, reach, None, None)
            .iter()
            .map(|spec| spec.title)
            .collect()
    }

    /// The four answers, and what each of their pages offers.
    #[test]
    fn the_pages_hold_the_answers_of_the_drawing() {
        assert_eq!(
            titles(&Page::Sound, all()),
            ["Microphone", "Sound", "Media", "Speakers or headset"]
        );
        assert_eq!(
            titles(&Page::Mic, all()),
            [
                "Mute and open",
                "Hold to talk",
                "Hold to mute",
                "How loud it is"
            ]
        );
        assert_eq!(
            titles(&Page::Speaker(None), all()),
            ["Mute and open", "A wheel", "A slider", "Two buttons"]
        );
        assert_eq!(
            titles(&Page::Media, all()),
            ["The player", "Play and pause", "Next song", "Previous song"]
        );
        let paint = deck_host::programs::Program {
            name: "Paint".into(),
            command: "paint".into(),
            ..Default::default()
        };
        assert_eq!(
            titles(&Page::Speaker(Some(level::program_pick(&paint))), all()),
            ["A wheel", "A slider"]
        );
    }

    /// What this PC cannot do is not offered.
    #[test]
    fn what_this_pc_cannot_do_is_not_offered() {
        let none = Reach::default();
        assert_eq!(titles(&Page::Sound, none), ["Microphone", "Sound", "Media"]);
        assert_eq!(
            titles(&Page::Mic, none),
            ["Mute and open", "Hold to talk", "Hold to mute"]
        );
        assert_eq!(titles(&Page::Speaker(None), none), ["Mute and open"]);
    }
}
