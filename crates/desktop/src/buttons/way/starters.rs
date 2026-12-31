//! The four buttons the first page starts with: "Mute my mic", "Open YouTube",
//! "Play and pause" and "Lock my PC". Each is the result the search makes for
//! the same thing, so it has the same name, picture and colour as when it is
//! typed; the way takes it to "This is your button" with everything filled in.
//! Pure.

use super::find::{Found, Lead, Picture};
use super::results::{self, SITES, THINGS};
use crate::buttons::choices::{self, Choice};
use crate::macros::model::MacroForm;

/// The words of the four starters, as the first page shows them.
pub const STARTERS: [&str; 4] = [
    "Mute my mic",
    "Open YouTube",
    "Play and pause",
    "Lock my PC",
];

/// The search's result for starter `at`, with its picture and colour.
/// The table's thing of this title. The starters name their things, not their places.
fn thing(title: &str) -> &'static results::Thing {
    THINGS
        .iter()
        .find(|thing| thing.title == title)
        .expect("a starter's thing is in the table")
}

pub fn found(at: usize) -> Option<Found> {
    Some(match at {
        0 => results::thing_found(thing("Mute my mic")),
        1 => results::site_found(&SITES[0]),
        2 => results::thing_found(thing("Play and pause")),
        3 => results::thing_found(thing("Lock it")),
        _ => return None,
    })
}

/// The choice and the form starter `at` makes: a button that is ready to be added.
pub fn made(at: usize) -> Option<(Choice, MacroForm)> {
    match found(at)?.lead {
        Lead::Form(form) => Some((choices::of_form(&form), *form)),
        Lead::Page(_) | Lead::Connections | Lead::Files => None,
    }
}

/// The picture a starter shows on the first page: the symbol the result has.
pub fn picture(found: &Found) -> &'static str {
    match found.picture {
        Picture::Symbol(name) => name,
        Picture::Program(_) => "app-window",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_are_four_starters_and_each_is_a_button_ready_to_add() {
        assert_eq!(STARTERS.len(), 4);
        for at in 0..STARTERS.len() {
            assert!(made(at).is_some(), "starter {at} makes a button");
        }
        assert!(found(4).is_none());
    }

    #[test]
    fn each_starter_makes_its_own_kind_of_button() {
        let kinds: Vec<Choice> = (0..4).filter_map(|at| made(at).map(|m| m.0)).collect();
        assert_eq!(
            kinds,
            [
                Choice::Mic,
                Choice::Website,
                Choice::PlayPause,
                Choice::Lock
            ]
        );
    }

    #[test]
    fn open_youtube_is_the_youtube_address() {
        let (_, form) = made(1).expect("a website");
        assert_eq!(form.url, "https://youtube.com");
        assert_eq!(form.label, "YouTube");
    }

    #[test]
    fn each_starter_has_the_picture_and_colour_its_search_result_has() {
        let mic = found(0).expect("mic");
        assert_eq!(picture(&mic), "microphone");
        assert_eq!(mic.colour, results::GREEN);
    }
}
