//! The levels of the way: a wheel, a slider or two buttons of the PC's volume, of
//! one program's volume, of the mic's level, or of the screen's brightness. What
//! this PC offers is given (`reach`), and nothing is chosen for the person: the
//! program, and how the control is used, are what they answer. Pure.

use deck_host::levels::Offers;
use deck_host::macros::KeysTo;
use deck_host::macros::level::{LevelHow, LevelOf, LevelSpec};

use super::results::{AMBER, CYAN, GREEN, to_of};
use super::sentence::Piece;
use crate::buttons::choices;
use crate::macros::model::MacroForm;
use deck_host::programs::{Program, webapp};

/// One way of using a level: a wheel, a slider, or two ordinary buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    Wheel,
    Slider,
    /// Two ordinary buttons, one for more and one for less. Only the PC's volume has them.
    Two,
}

/// The level the way is making: what it sets, the program it is for, and the name,
/// picture and colour the button starts with. Nothing here is stored.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pick {
    pub of: LevelOf,
    /// The program of a volume of one program.
    pub only: Option<KeysTo>,
    pub name: String,
    pub picture: &'static str,
    pub colour: &'static str,
}

/// The pick of a level of this PC that is not about a program: the name, picture
/// and colour its button starts with.
pub fn kind_pick(of: LevelOf) -> Pick {
    let (name, picture, colour) = match of {
        LevelOf::Mic => ("Mic level", "microphone", GREEN),
        LevelOf::Light => ("Brightness", "lightbulb", AMBER),
        LevelOf::Pc | LevelOf::Program | LevelOf::Keys => ("Volume", "speaker-high", CYAN),
    };
    Pick {
        of,
        only: None,
        name: name.to_string(),
        picture,
        colour,
    }
}

/// The pick of a volume of one program: the program's name, picture and the
/// command it is found by (the way of an ordinary program button).
pub fn program_pick(program: &Program) -> Pick {
    Pick {
        of: LevelOf::Program,
        only: Some(to_of(program)),
        name: choices::label_of(&program.name),
        picture: choices::picture_of(program),
        colour: CYAN,
    }
}

/// A web app that was picked for a volume or a mic: its sound is its browser's,
/// which the button is for instead. The last page says so once.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Inside {
    pub app: String,
    pub browser: String,
    /// The browser, as the button names it.
    pub to: KeysTo,
}

impl Inside {
    pub fn words(&self) -> String {
        let (app, browser) = (&self.app, &self.browser);
        format!("{app} plays inside {browser}. This changes the sound of all of {browser}.")
    }

    /// Whether `form` is the volume or the mic of this browser.
    pub fn is_about(&self, form: &MacroForm) -> bool {
        let level = form.level.as_ref();
        form.of.as_ref() == Some(&self.to)
            || level
                .is_some_and(|level| level.command == self.to.command && level.args == self.to.args)
    }
}

/// The program a volume or a mic of `program` is for: itself, or for a web app
/// its browser, with what is said about that.
pub fn stands_for(program: &Program, list: &[Program]) -> (Program, Option<Inside>) {
    match webapp::browser_of(program, list) {
        Some(browser) => {
            let inside = Inside {
                app: program.name.clone(),
                browser: browser.name.clone(),
                to: to_of(&browser),
            };
            (browser, Some(inside))
        }
        None => (program.clone(), None),
    }
}

/// Whether this PC offers a level of this kind. A kind that is not known yet is not offered.
pub fn offered(of: LevelOf, offers: Offers) -> bool {
    match of {
        LevelOf::Pc => offers.pc,
        LevelOf::Mic => offers.mic,
        LevelOf::Program => offers.program,
        LevelOf::Light => offers.light,
        // The keys of a wheel have their own page, with the next task.
        LevelOf::Keys => false,
    }
}

/// The ways a level of this kind is used. Two buttons
/// is only for the PC's volume (the ordinary "Louder" and "Quieter" buttons), and
/// a change of a stored level keeps its wheel or slider.
pub fn hows(of: LevelOf, change: bool) -> Vec<How> {
    match of {
        LevelOf::Light => vec![How::Slider, How::Wheel],
        LevelOf::Mic => vec![How::Wheel, How::Slider],
        LevelOf::Pc if !change => vec![How::Wheel, How::Slider, How::Two],
        LevelOf::Pc | LevelOf::Program => vec![How::Wheel, How::Slider],
        LevelOf::Keys => Vec::new(),
    }
}

/// The card of a way: its title, the line under it and its picture.
pub fn card(how: How) -> (&'static str, &'static str, &'static str) {
    match how {
        How::Wheel => ("Wheel", "Turn it without looking", "faders"),
        How::Slider => ("Slider", "Set it to a place at once", "equalizer"),
        How::Two => ("Two buttons", "One for more, one for less", "squares-four"),
    }
}

/// The line under a tile of a level on "Louder and quieter".
pub const fn tile_line(of: LevelOf) -> &'static str {
    match of {
        LevelOf::Pc => "As a wheel, a slider or two buttons",
        LevelOf::Program => "Experimental. Game louder, voice chat quieter",
        LevelOf::Mic => "As a wheel or a slider",
        LevelOf::Light => "As a slider or a wheel",
        LevelOf::Keys => "",
    }
}

/// The name of a level's tile on the page.
pub fn tile_title(of: LevelOf) -> &'static str {
    match of {
        LevelOf::Pc => "Volume of the PC",
        LevelOf::Program => "Volume of one program",
        LevelOf::Mic => "How loud my mic is",
        LevelOf::Light => "Brightness of the screen",
        LevelOf::Keys => "",
    }
}

/// The title of the last page of a level: "This is your wheel" or "This is your slider".
pub fn last_title(how: LevelHow) -> &'static str {
    match how {
        LevelHow::Wheel => "This is your wheel",
        LevelHow::Slider => "This is your slider",
    }
}

/// The line under the title of the last page: a turn on it is real, at once.
pub fn last_line(how: LevelHow) -> &'static str {
    match how {
        LevelHow::Wheel => "Turn it, it works already.",
        LevelHow::Slider => "Slide it, it works already.",
    }
}

/// The line that says when a volume of one program works: after the program plays something.
pub fn starts_when(name: &str) -> String {
    format!("It works as soon as {name} plays something.")
}

/// The button a pick makes, before it is set up: the wheel, slider or the kind's
/// first choice of how it is used. `how` is None while the person has not chosen.
pub fn form_of(pick: &Pick, how: LevelHow) -> MacroForm {
    let (mut form, from) = super::results::blank();
    crate::buttons::choices::change(&mut form, &from, crate::buttons::choices::Choice::Level);
    form.level = Some(LevelSpec {
        of: pick.of,
        how,
        command: pick
            .only
            .as_ref()
            .map_or_else(String::new, |to| to.command.clone()),
        args: pick
            .only
            .as_ref()
            .map_or_else(Vec::new, |to| to.args.clone()),
        right: Vec::new(),
        left: Vec::new(),
    });
    super::results::look(&mut form, &pick.name, pick.picture, pick.colour);
    form
}

/// A wheel of keys, one shortcut for each way. It has no number, and
/// is named and pictured as a new button is.
pub const WHEEL_OF_KEYS_NAME: &str = "My wheel";
pub const WHEEL_OF_KEYS_PICTURE: &str = "faders";

pub fn wheel_of_keys_form(right: Vec<String>, left: Vec<String>) -> MacroForm {
    let (mut form, from) = super::results::blank();
    crate::buttons::choices::change(&mut form, &from, crate::buttons::choices::Choice::Level);
    form.level = Some(LevelSpec {
        of: LevelOf::Keys,
        how: LevelHow::Wheel,
        command: String::new(),
        args: Vec::new(),
        right,
        left,
    });
    super::results::look(
        &mut form,
        WHEEL_OF_KEYS_NAME,
        WHEEL_OF_KEYS_PICTURE,
        super::results::BLUE,
    );
    form
}

/// Changes only the way a level is used (wheel or slider) in `form`: everything
/// else of the button stays. Returns false when the form is not a level.
pub fn set_how(form: &mut MacroForm, how: LevelHow) -> bool {
    match form.level.as_mut() {
        Some(level) => {
            level.how = how;
            true
        }
        None => false,
    }
}

/// What a level button does, as the sentence says it, in these words:
/// "Turning it changes the volume of your PC." The bold part is what it changes.
pub fn said(of: LevelOf, how: LevelHow, only: Option<&str>) -> Vec<Piece> {
    let verb = match how {
        LevelHow::Wheel => "Turning it changes ",
        LevelHow::Slider => "Sliding it sets ",
    };
    let (before, bold, after) = match of {
        LevelOf::Pc => ("the ", "volume of your PC".to_string(), ""),
        LevelOf::Program => (
            "the ",
            format!("volume of {}", only.unwrap_or("one program")),
            "",
        ),
        LevelOf::Mic => ("how loud your ", "mic".to_string(), " is"),
        LevelOf::Light => ("the ", "brightness".to_string(), " of your screen"),
        LevelOf::Keys => ("", String::new(), ""),
    };
    vec![
        Piece::Plain(format!("{verb}{before}")),
        Piece::Strong(bold),
        Piece::Plain(format!("{after}.")),
    ]
}

/// What a level of a pick does, before its way of use is chosen: the sentence of
/// "How do you want to use it?", which says the thing and no verb.
pub fn unchosen(pick: &Pick) -> Vec<Piece> {
    let (before, bold, after) = match pick.of {
        LevelOf::Pc => ("It changes the ", "volume of your PC".to_string(), ""),
        LevelOf::Program => ("It changes the ", format!("volume of {}", pick.name), ""),
        LevelOf::Mic => ("It changes how loud your ", "mic".to_string(), " is"),
        LevelOf::Light => (
            "It changes the ",
            "brightness".to_string(),
            " of your screen",
        ),
        LevelOf::Keys => ("", String::new(), ""),
    };
    vec![
        Piece::Plain(before.into()),
        Piece::Strong(bold),
        Piece::Plain(format!("{after}.")),
    ]
}

#[cfg(test)]
#[path = "level_tests.rs"]
mod tests;
