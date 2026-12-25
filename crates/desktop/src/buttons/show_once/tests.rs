use deck_host::programs::look::{Look, Seen, Way};

use super::*;

fn seen(way: Way, name: &str) -> Seen {
    Seen {
        way,
        program: None,
        name: name.into(),
        shown: name.into(),
        since_ms: 0,
        command: String::new(),
        args: Vec::new(),
    }
}

fn look(seen: Vec<Seen>) -> Look {
    Look {
        seen,
        unread: Vec::new(),
    }
}

fn quiet() -> Look {
    look(Vec::new())
}

fn recording(name: &str) -> Look {
    look(vec![seen(Way::Records, name)])
}

/// Feeds `looks` one after the other, one each `step` seconds from `from`.
fn feed_each(session: &mut Session, from: f64, step: f64, looks: Vec<Look>) -> f64 {
    let mut now = from;
    for each in looks {
        session.feed(now, each);
        now += step;
    }
    now
}

#[test]
fn a_switch_that_is_on_at_the_start_waits_until_it_is_off() {
    let mut session = Session::new(0.0);
    session.feed(0.0, recording("dictation"));
    assert_eq!(session.stage(), &Stage::OffFirst, "turn it off first");
    session.feed(0.5, quiet());
    assert_eq!(
        session.stage(),
        &Stage::TurnOn,
        "off now: the watching starts"
    );
}

#[test]
fn a_look_that_cannot_be_read_is_taken_again_instead_of_giving_up() {
    let mut session = Session::new(0.0);
    let unread = Look {
        seen: Vec::new(),
        unread: vec![Way::Records, Way::Camera, Way::Running, Way::Plays],
    };
    session.feed(0.0, unread);
    assert_eq!(session.stage(), &Stage::Waiting);
    session.feed(0.5, quiet());
    assert_eq!(session.stage(), &Stage::TurnOn);
}

#[test]
fn a_change_held_for_one_and_a_half_seconds_moves_on_to_turn_it_off() {
    let mut session = Session::new(0.0);
    session.feed(0.0, quiet());
    let now = feed_each(
        &mut session,
        0.5,
        0.5,
        vec![recording("dictation"), recording("dictation")],
    );
    assert_eq!(session.stage(), &Stage::TurnOn, "seen, not yet held");
    feed_each(&mut session, now, 0.5, vec![recording("dictation"); 3]);
    assert_eq!(
        session.stage(),
        &Stage::TurnOff,
        "held since 1.0 s, for 1.5 s"
    );
}

#[test]
fn a_change_that_is_gone_before_it_is_held_is_no_change() {
    let mut session = Session::new(0.0);
    session.feed(0.0, quiet());
    session.feed(0.5, recording("dictation"));
    session.feed(1.0, recording("dictation"));
    session.feed(1.5, quiet());
    session.feed(3.0, recording("dictation"));
    assert_eq!(
        session.stage(),
        &Stage::TurnOn,
        "held again from 3.0 s, not yet"
    );
}

#[test]
fn the_program_that_was_on_is_found_when_it_is_off_again_and_held() {
    let mut session = Session::new(0.0);
    session.feed(0.0, quiet());
    let now = feed_each(&mut session, 0.5, 0.5, vec![recording("dictation"); 5]);
    assert_eq!(session.stage(), &Stage::TurnOff);
    feed_each(&mut session, now, 0.5, vec![quiet(); 4]);
    match session.stage() {
        Stage::Found(found) => assert_eq!(found.name, "dictation"),
        other => panic!("expected the program found, got {other:?}"),
    }
}

#[test]
fn two_programs_that_change_at_once_are_several_to_choose_from() {
    let both = look(vec![
        seen(Way::Records, "dictation"),
        seen(Way::Records, "call"),
    ]);
    let mut session = Session::new(0.0);
    session.feed(0.0, quiet());
    let now = feed_each(&mut session, 0.5, 0.5, vec![both.clone(); 5]);
    assert_eq!(session.stage(), &Stage::TurnOff);
    feed_each(&mut session, now, 0.5, vec![quiet(); 4]);
    match session.stage() {
        Stage::Several(found) => assert_eq!(found.len(), 2),
        other => panic!("expected several, got {other:?}"),
    }
}

#[test]
fn nothing_seen_in_sixty_seconds_is_unseen() {
    let mut session = Session::new(0.0);
    session.feed(0.0, quiet());
    feed_each(&mut session, 0.5, 0.5, vec![quiet(); 120]);
    assert_eq!(session.stage(), &Stage::Unseen);
}

#[test]
fn the_bar_runs_over_the_sixty_seconds_of_the_card() {
    let mut session = Session::new(0.0);
    session.feed(0.0, quiet());
    assert_eq!(session.fraction(0.0), 0.0);
    assert!((session.fraction(30.0) - 0.5).abs() < 1e-6);
    assert_eq!(session.fraction(90.0), 1.0);
}

#[test]
fn the_first_card_has_an_empty_bar_and_its_minute_begins_with_the_first_look() {
    let mut session = Session::new(0.0);
    assert_eq!(session.fraction(30.0), 0.0, "no look yet: nothing has run");
    session.feed(40.0, quiet());
    assert_eq!(session.stage(), &Stage::TurnOn);
    assert_eq!(session.fraction(40.0), 0.0);
    assert!((session.fraction(70.0) - 0.5).abs() < 1e-6);
}

#[test]
fn a_look_with_something_on_is_the_first_card_to_say_turn_it_off_first() {
    let mut session = Session::new(0.0);
    assert_eq!(session.stage(), &Stage::Waiting, "before the first look");
    session.feed(5.0, recording("dictation"));
    assert_eq!(session.stage(), &Stage::OffFirst);
}

#[test]
fn try_again_starts_from_the_beginning() {
    let mut session = Session::new(0.0);
    session.feed(0.0, quiet());
    feed_each(&mut session, 0.5, 0.5, vec![quiet(); 120]);
    assert_eq!(session.stage(), &Stage::Unseen);
    session.restart(70.0);
    assert_eq!(session.stage(), &Stage::Waiting);
    session.feed(70.5, quiet());
    assert_eq!(session.stage(), &Stage::TurnOn);
}

#[test]
fn the_sentence_names_the_program_and_its_way_in_plain_words() {
    assert_eq!(how_it_shows(Way::Records), "uses the mic");
    assert_eq!(how_it_shows(Way::Camera), "uses the camera");
    assert_eq!(how_it_shows(Way::Running), "is running");
    assert_eq!(how_it_shows(Way::Plays), "plays sound");
    assert_eq!(
        found_sentence(&seen(Way::Records, "Voice notes")),
        "It is on while \"Voice notes\" uses the mic."
    );
}

#[test]
fn none_of_these_ends_on_the_card_that_nothing_was_seen() {
    let mut session = Session::new(0.0);
    session.give_up(5.0);
    assert_eq!(session.stage(), &Stage::Unseen);
}

fn running(name: &str) -> Seen {
    seen(Way::Running, name)
}

#[test]
fn a_program_that_keeps_running_while_its_recording_stops_is_the_one_found() {
    let mut session = Session::new(0.0);
    session.feed(0.0, quiet());
    let both = look(vec![
        running("voice notes"),
        seen(Way::Records, "voice notes"),
    ]);
    let now = feed_each(&mut session, 0.5, 0.5, vec![both; 5]);
    assert_eq!(session.stage(), &Stage::TurnOff);
    // The program stays open; only its recording stops.
    let stays = look(vec![running("voice notes")]);
    feed_each(&mut session, now, 0.5, vec![stays; 4]);
    match session.stage() {
        Stage::Found(found) => assert_eq!(found.way, Way::Records),
        other => panic!("expected the recording found, got {other:?}"),
    }
}

#[test]
fn a_recording_that_starts_after_its_program_was_seen_is_the_one_found_when_it_stops() {
    let mut session = Session::new(0.0);
    session.feed(0.0, quiet());
    // The program opens first; its recording starts while it is being watched.
    let opened = look(vec![running("voice notes")]);
    let now = feed_each(&mut session, 0.5, 0.5, vec![opened; 5]);
    assert_eq!(
        session.stage(),
        &Stage::TurnOff,
        "the program is the change so far"
    );
    let recording = look(vec![
        running("voice notes"),
        seen(Way::Records, "voice notes"),
    ]);
    let now = feed_each(&mut session, now, 0.5, vec![recording; 2]);
    // The recording stops; the program stays open.
    let stays = look(vec![running("voice notes")]);
    feed_each(&mut session, now, 0.5, vec![stays; 4]);
    match session.stage() {
        Stage::Found(found) => assert_eq!(found.way, Way::Records),
        other => panic!("expected the recording found, got {other:?}"),
    }
}
