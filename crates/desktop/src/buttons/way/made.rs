//! What the last page of the way decides about the button it has made: whether
//! it needs a name from the person, the pictures that are offered beside the one
//! it has, and the time choices of "Stop it if it takes too long". Pure.

use super::Made;
use crate::buttons::choices::Choice;
use crate::buttons::edit_script;
use crate::look::icons::LIBRARY;
use crate::macros::colour::{nearest_colour, nearest_swatch};
use crate::macros::model::MacroForm;
use deck_host::apps::AppName;
use deck_host::macros::MacroKind;
use deck_host::macros::fixed_look::{FixedLook, fixed_look};

/// The common shortcuts, by their keys: a button of one of these is named by it.
const COMMON: [[&str; 2]; 6] = [
    ["ctrl", "c"],
    ["ctrl", "v"],
    ["ctrl", "z"],
    ["ctrl", "s"],
    ["alt", "tab"],
    ["alt", "f4"],
];

/// Whether nobody could guess the name of the button `form` makes: keys that are
/// not one of the common shortcuts, and a script. A program, a website and a
/// folder are named by what they are.
pub fn needs_name(choice: Choice, form: &MacroForm) -> bool {
    match choice {
        Choice::Keys => !COMMON.iter().any(|keys| form.chord == keys),
        Choice::Script => true,
        // A tile of days until a date has no name of its own: the person says what it counts.
        Choice::Info => form
            .info
            .as_ref()
            .is_some_and(|spec| spec.shows == deck_host::macros::info::Shows::Days),
        // A wheel of keys has no name of its own: the person names it.
        Choice::Level => form
            .level
            .as_ref()
            .is_some_and(|level| level.of == deck_host::macros::level::LevelOf::Keys),
        _ => false,
    }
}

/// The pictures that fit a kind of button, after the one it has. Each name is in
/// the picture library.
pub fn fitting(choice: Choice) -> &'static [&'static str] {
    match choice {
        Choice::Keys => &[
            "keyboard",
            "lightning",
            "star",
            "cursor-click",
            "game-controller",
        ],
        Choice::Steps => &[
            "list-numbers",
            "rocket-launch",
            "lightning",
            "star",
            "game-controller",
        ],
        Choice::Script => &[
            "file-code",
            "terminal-window",
            "robot",
            "rocket-launch",
            "lightning",
        ],
        Choice::Open => &["file-code", "brain", "rocket-launch", "lightning", "star"],
        Choice::PlayPause | Choice::Next | Choice::Previous => &[
            "music-notes",
            "playlist",
            "speaker-high",
            "headphones",
            "radio",
        ],
        _ => &[
            "star",
            "heart",
            "rocket-launch",
            "house",
            "game-controller",
            "fire",
        ],
    }
}

/// The look a button of the mic, the sound, a talk or a program's mute shows (see
/// `fixed_look`), with the words that say there is nothing to choose. None: its own
/// picture and colour stay to choose.
pub fn fixed_of(form: &MacroForm) -> Option<(FixedLook, &'static str)> {
    let definition = form.to_definition(&[]);
    let look = fixed_look(&definition)?;
    let words = match definition.kind {
        MacroKind::Mic | MacroKind::Talk => {
            "They show your real mic, so there is nothing to choose. Muted in another program or on the headset: the button changes too."
        }
        MacroKind::Sound => {
            "They show your real sound, so there is nothing to choose. Muted somewhere else: the button changes too."
        }
        MacroKind::App => match definition.app.as_ref()?.app {
            AppName::Obs => "They show what OBS really does, so there is nothing to choose.",
            AppName::Discord => {
                "They show what Discord really does, so there is nothing to choose."
            }
            _ => return None,
        },
        _ => "",
    };
    Some((look, words))
}

/// How many pictures the row offers at most, the one the button has included.
pub const ROW: usize = 7;
/// The width of a pick, the space between picks, and "All pictures" with its padding.
const PICK: f32 = 48.0;
const PICK_GAP: f32 = 9.0;
const ALL_PICTURES: f32 = 110.0;

/// The width a row of `count` pictures and "All pictures" takes, with the gap before it.
pub fn row_width(count: usize) -> f32 {
    let picks = count as f32;
    picks * PICK + (picks - 1.0) * PICK_GAP + PICK_GAP + ALL_PICTURES
}

/// The pictures a row shows in `width`: `ROW` where that and "All pictures" fit on
/// one line, one fewer where they do not, so that "All pictures" stays in the row.
pub fn row_size(width: f32) -> usize {
    if row_width(ROW) <= width {
        ROW
    } else {
        ROW - 1
    }
}

/// The picture row of a button: the one it has, then the one it started with,
/// then the ones that fit its kind, `count` in all and none twice. Only pictures
/// of the library are offered.
pub fn picture_row(current: &str, first: &str, choice: Choice, count: usize) -> Vec<&'static str> {
    let mut row: Vec<&'static str> = Vec::new();
    for name in std::iter::once(current)
        .chain(std::iter::once(first))
        .chain(fitting(choice).iter().copied())
    {
        if row.len() == count {
            break;
        }
        if let Some(&known) = LIBRARY
            .iter()
            .map(|(name, _, _)| name)
            .find(|known| **known == name)
            && !row.contains(&known)
        {
            row.push(known);
        }
    }
    row
}

/// The seven colours' names, as a button's colour reads: the nearest of the seven.
pub fn colour_name(colour: &str) -> &'static str {
    nearest_colour(colour)
}

/// The choices of "Stop it if it takes too long": Never, then the four times,
/// then a stored time that is none of them, kept as it is.
pub fn stop_options(form: &MacroForm) -> Vec<u64> {
    edit_script::stop_choices(form).0
}

/// Whether the made button still has the picture the app gave it, so that the logo of its program
/// or website takes its place; true when it takes the logo's colour too.
pub fn takes_logo(made: &Made) -> Option<bool> {
    let logo_kind = matches!(
        made.choice,
        Choice::Program | Choice::Website | Choice::Open
    );
    let app_picture = made.form.icon == format!(":{}", made.base) && !made.own_picture;
    (logo_kind && app_picture && made.form.site_icon.is_none())
        .then(|| !made.own_colour && nearest_swatch(&made.form.colour) == made.offered.1)
}

/// The picture a form carries, without the colon the form keeps before a name of the set.
pub fn picture_of_form(form: &MacroForm) -> &str {
    form.icon.strip_prefix(':').unwrap_or(&form.icon)
}

#[cfg(test)]
#[path = "made_tests.rs"]
mod tests;
