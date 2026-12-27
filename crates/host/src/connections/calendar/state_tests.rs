//! What the window says about the calendar: one sentence for each state, and no address
//! in any of them.

use super::{Status, sentence};

#[test]
fn each_state_has_its_sentence() {
    assert_eq!(
        sentence(&Status::NoAddress),
        "No address yet. Paste the secret address of your calendar."
    );
    assert_eq!(
        sentence(&Status::Waiting),
        "Connected, reading the calendar."
    );
    assert_eq!(
        sentence(&Status::Connected { next: 0 }),
        "Connected, no meeting in the next two days."
    );
    assert_eq!(
        sentence(&Status::Connected { next: 1 }),
        "Connected, 1 meeting next."
    );
    assert_eq!(
        sentence(&Status::Connected { next: 2 }),
        "Connected, 2 meetings next."
    );
    assert_eq!(
        sentence(&Status::WrongAddress),
        "This address does not open a calendar. Copy the secret address again from Google Calendar."
    );
    assert_eq!(
        sentence(&Status::NoInternet),
        "No internet now. DrawerDeck tries again in 10 minutes; the last meetings stay."
    );
    assert_eq!(
        sentence(&Status::TooOften),
        "Google asks to wait a while. DrawerDeck tries again later; the last meetings stay."
    );
    assert_eq!(
        sentence(&Status::Failed),
        "The calendar could not be read. DrawerDeck tries again in 10 minutes."
    );
}

#[test]
fn no_sentence_holds_an_address_or_a_web_address() {
    for status in [
        Status::NoAddress,
        Status::Waiting,
        Status::Connected { next: 3 },
        Status::WrongAddress,
        Status::NoInternet,
        Status::TooOften,
        Status::Failed,
    ] {
        let text = sentence(&status);
        assert!(
            !text.contains("http") && !text.contains("ics") && !text.contains('@'),
            "{text}"
        );
    }
}
