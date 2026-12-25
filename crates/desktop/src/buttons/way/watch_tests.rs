use super::*;
use crate::buttons::show_once::Stage;
use deck_host::programs::look::{Seen, Way as Shown};

fn seen(shown: &str, way: Shown) -> Seen {
    Seen {
        way,
        program: None,
        name: shown.into(),
        shown: shown.into(),
        since_ms: 0,
        command: String::new(),
        args: Vec::new(),
    }
}

/// The buttons of each card: Skip this only while the PC is watched, Good on
/// "Found it", None of these on the tiles, and Try again with That is fine when
/// nothing was seen.
#[test]
fn each_card_has_its_own_buttons_and_skip_this_stands_only_while_it_watches() {
    for stage in [
        Stage::OffFirst,
        Stage::Waiting,
        Stage::TurnOn,
        Stage::TurnOff,
    ] {
        assert_eq!(buttons(&stage), &[Button::Skip], "{stage:?}");
    }
    assert_eq!(
        buttons(&Stage::Found(seen("Sample", Shown::Records))),
        &[Button::Good]
    );
    assert_eq!(
        buttons(&Stage::Several(vec![
            seen("a", Shown::Records),
            seen("b", Shown::Camera)
        ])),
        &[Button::NoneOfThese]
    );
    assert_eq!(buttons(&Stage::Unseen), &[Button::TryAgain, Button::Fine]);
}

/// The words of a card are its own words.
#[test]
fn the_cards_have_the_words_of_the_mock_up_where_it_has_them() {
    assert_eq!(heading(&Stage::Waiting), "Turn it on now");
    assert!(sub(&Stage::Waiting).starts_with("The way you always do."));
    assert_eq!(heading(&Stage::TurnOn), "Turn it on now");
    assert_eq!(heading(&Stage::TurnOff), "Now turn it off again");
    assert_eq!(
        sub(&Stage::TurnOff),
        "Then DrawerDeck is sure what to look for."
    );
    assert_eq!(
        heading(&Stage::Found(seen("Sample", Shown::Records))),
        "Found it"
    );
    assert_eq!(heading(&Stage::Unseen), "DrawerDeck cannot see it");
    assert_eq!(
        heading(&Stage::OffFirst),
        "Turn it off first, then we start."
    );
}

/// "Found it" says which program was found, in words the watch has always used.
#[test]
fn found_it_names_the_program_that_was_found() {
    let text = sub(&Stage::Found(seen("Sample", Shown::Records)));
    assert!(
        text.starts_with("It is on while \"Sample\" uses the mic."),
        "{text}"
    );
    assert!(text.contains("will always show the truth"), "{text}");
}
