//! The list's rules with made-up reads and a clock that the test moves.

use std::time::Duration;

use tokio::time::Instant;

use deck_protocol::ChatState;

use super::*;

const P: &str = "Test program";

fn chat(key: &str, title: &str, state: Option<ChatState>) -> Seen {
    Seen {
        key: key.to_string(),
        title: title.to_string(),
        state,
    }
}

fn after(start: Instant, secs: u64) -> Instant {
    start + Duration::from_secs(secs)
}

fn states(tracker: &Tracker) -> Vec<(String, ChatState)> {
    tracker
        .views()
        .into_iter()
        .map(|view| (view.title, view.state))
        .collect()
}

#[test]
fn a_working_chat_shows_at_once_with_its_own_id_and_time() {
    let start = Instant::now();
    let mut tracker = Tracker::default();
    tracker.apply(
        P,
        &[chat("a", "Tidy", Some(ChatState::Working))],
        start,
        5_000,
    );
    let views = tracker.views();
    assert_eq!(views.len(), 1);
    assert_eq!(views[0].id, 1);
    assert_eq!(views[0].program, P);
    assert_eq!(views[0].title, "Tidy");
    assert_eq!(views[0].state, ChatState::Working);
    assert_eq!(views[0].since_ms, 5_000);
}

#[test]
fn asking_shows_at_once() {
    let start = Instant::now();
    let mut tracker = Tracker::default();
    tracker.apply(P, &[chat("a", "Plan", Some(ChatState::NeedsYou))], start, 0);
    assert_eq!(
        states(&tracker),
        [("Plan".to_string(), ChatState::NeedsYou)]
    );
}

#[test]
fn a_chat_that_is_already_over_at_the_first_look_is_not_shown() {
    let start = Instant::now();
    let mut tracker = Tracker::default();
    tracker.apply(P, &[chat("a", "Old", Some(ChatState::Done))], start, 0);
    assert!(tracker.views().is_empty());
    tracker.apply(
        P,
        &[chat("a", "Old", Some(ChatState::Done))],
        after(start, 10),
        0,
    );
    assert!(tracker.views().is_empty(), "still over, still not shown");
}

#[test]
fn a_chat_that_finishes_shows_done_only_after_two_seconds_without_work() {
    let start = Instant::now();
    let mut tracker = Tracker::default();
    tracker.apply(P, &[chat("a", "Fix", Some(ChatState::Working))], start, 0);
    tracker.apply(
        P,
        &[chat("a", "Fix", Some(ChatState::Done))],
        after(start, 1),
        1_000,
    );
    assert_eq!(states(&tracker), [("Fix".to_string(), ChatState::Working)]);
    tracker.apply(
        P,
        &[chat("a", "Fix", Some(ChatState::Done))],
        after(start, 2),
        2_000,
    );
    assert_eq!(states(&tracker), [("Fix".to_string(), ChatState::Working)]);
    tracker.apply(
        P,
        &[chat("a", "Fix", Some(ChatState::Done))],
        after(start, 3),
        3_000,
    );
    assert_eq!(states(&tracker), [("Fix".to_string(), ChatState::Done)]);
}

#[test]
fn a_short_idle_between_two_turns_never_shows_as_done() {
    let start = Instant::now();
    let mut tracker = Tracker::default();
    tracker.apply(P, &[chat("a", "Fix", Some(ChatState::Working))], start, 0);
    // Idle for less than two seconds, then working again.
    tracker.apply(
        P,
        &[chat("a", "Fix", Some(ChatState::Done))],
        after(start, 1),
        0,
    );
    for second in 2..5 {
        tracker.apply(
            P,
            &[chat("a", "Fix", Some(ChatState::Working))],
            after(start, second),
            0,
        );
        assert_eq!(states(&tracker), [("Fix".to_string(), ChatState::Working)]);
    }
    // An idle with no state at all: the chat is still shown as working for two seconds, then it is gone.
    tracker.apply(P, &[chat("a", "Fix", None)], after(start, 10), 0);
    tracker.apply(P, &[chat("a", "Fix", None)], after(start, 11), 0);
    assert_eq!(states(&tracker), [("Fix".to_string(), ChatState::Working)]);
    tracker.apply(P, &[chat("a", "Fix", None)], after(start, 12), 0);
    assert!(tracker.views().is_empty());
}

#[test]
fn an_idle_chat_with_no_state_is_not_shown() {
    let start = Instant::now();
    let mut tracker = Tracker::default();
    tracker.apply(P, &[chat("a", "Idle", None)], start, 0);
    tracker.apply(P, &[chat("a", "Idle", None)], after(start, 60), 0);
    assert!(tracker.views().is_empty());
}

#[test]
fn an_ended_chat_stays_for_ten_minutes_and_then_leaves() {
    let start = Instant::now();
    let mut tracker = Tracker::default();
    tracker.apply(P, &[chat("a", "Fix", Some(ChatState::Working))], start, 0);
    tracker.apply(
        P,
        &[chat("a", "Fix", Some(ChatState::Done))],
        after(start, 3),
        0,
    );
    // Shown from the moment it became done (3 s, as it held for 2 s after that).
    tracker.apply(
        P,
        &[chat("a", "Fix", Some(ChatState::Done))],
        after(start, 5),
        0,
    );
    tracker.expire(after(start, 5 + 599));
    assert_eq!(states(&tracker), [("Fix".to_string(), ChatState::Done)]);
    tracker.expire(after(start, 5 + 600));
    assert!(tracker.views().is_empty());
}

#[test]
fn an_ended_chat_stays_even_when_the_program_no_longer_lists_it() {
    let start = Instant::now();
    let mut tracker = Tracker::default();
    tracker.apply(P, &[chat("a", "Fix", Some(ChatState::Working))], start, 0);
    tracker.apply(
        P,
        &[chat("a", "Fix", Some(ChatState::Failed))],
        after(start, 1),
        0,
    );
    tracker.apply(
        P,
        &[chat("a", "Fix", Some(ChatState::Failed))],
        after(start, 3),
        0,
    );
    tracker.apply(P, &[], after(start, 100), 0);
    assert_eq!(states(&tracker), [("Fix".to_string(), ChatState::Failed)]);
    tracker.expire(after(start, 3 + 600));
    assert!(tracker.views().is_empty());
}

#[test]
fn an_expired_chat_is_not_shown_again_while_it_stays_over() {
    let start = Instant::now();
    let mut tracker = Tracker::default();
    tracker.apply(P, &[chat("a", "Fix", Some(ChatState::Working))], start, 0);
    tracker.apply(
        P,
        &[chat("a", "Fix", Some(ChatState::Done))],
        after(start, 1),
        0,
    );
    tracker.apply(
        P,
        &[chat("a", "Fix", Some(ChatState::Done))],
        after(start, 3),
        0,
    );
    tracker.expire(after(start, 3 + 600));
    tracker.apply(
        P,
        &[chat("a", "Fix", Some(ChatState::Done))],
        after(start, 3 + 602),
        0,
    );
    assert!(tracker.views().is_empty());
}

#[test]
fn a_chat_that_is_over_at_first_look_is_shown_once_it_works_and_then_ends() {
    let start = Instant::now();
    let mut tracker = Tracker::default();
    tracker.apply(P, &[chat("a", "Again", Some(ChatState::Done))], start, 0);
    tracker.apply(
        P,
        &[chat("a", "Again", Some(ChatState::Working))],
        after(start, 1),
        0,
    );
    assert_eq!(
        states(&tracker),
        [("Again".to_string(), ChatState::Working)]
    );
    tracker.apply(
        P,
        &[chat("a", "Again", Some(ChatState::Stopped))],
        after(start, 2),
        0,
    );
    tracker.apply(
        P,
        &[chat("a", "Again", Some(ChatState::Stopped))],
        after(start, 4),
        0,
    );
    assert_eq!(
        states(&tracker),
        [("Again".to_string(), ChatState::Stopped)]
    );
}

#[test]
fn a_working_chat_that_disappears_is_removed_at_once() {
    let start = Instant::now();
    let mut tracker = Tracker::default();
    tracker.apply(P, &[chat("a", "Gone", Some(ChatState::Working))], start, 0);
    tracker.apply(P, &[], after(start, 1), 0);
    assert!(tracker.views().is_empty());
}

#[test]
fn the_list_is_asks_failed_working_done_stopped_and_newest_first_within_each() {
    let start = Instant::now();
    let mut tracker = Tracker::default();
    tracker.apply(
        P,
        &[
            chat("w1", "Work one", Some(ChatState::Working)),
            chat("s1", "Stopped one", Some(ChatState::Working)),
            chat("f1", "Failed one", Some(ChatState::Working)),
            chat("n1", "Asks one", Some(ChatState::NeedsYou)),
        ],
        start,
        1_000,
    );
    // The two that end are settled two seconds later, with two new chats beside them.
    let read = [
        chat("w1", "Work one", Some(ChatState::Working)),
        chat("w2", "Work two", Some(ChatState::Working)),
        chat("s1", "Stopped one", Some(ChatState::Stopped)),
        chat("f1", "Failed one", Some(ChatState::Failed)),
        chat("n1", "Asks one", Some(ChatState::NeedsYou)),
        chat("n2", "Asks two", Some(ChatState::NeedsYou)),
    ];
    tracker.apply(P, &read, after(start, 1), 2_000);
    tracker.apply(P, &read, after(start, 3), 3_000);
    let order: Vec<String> = tracker.views().into_iter().map(|view| view.title).collect();
    assert_eq!(
        order,
        [
            "Asks two",
            "Asks one",
            "Failed one",
            "Work two",
            "Work one",
            "Stopped one"
        ],
        "asks first, then failed, working, done and stopped; the newer first within each"
    );
}

#[test]
fn ids_count_up_for_each_chat_seen_and_follow_the_order_of_seeing() {
    let start = Instant::now();
    let mut tracker = Tracker::default();
    tracker.apply(P, &[chat("x", "First", Some(ChatState::Working))], start, 0);
    tracker.apply(
        P,
        &[
            chat("x", "First", Some(ChatState::Working)),
            chat("y", "Second", Some(ChatState::Working)),
        ],
        after(start, 1),
        0,
    );
    let mut ids: Vec<(String, u64)> = tracker
        .views()
        .into_iter()
        .map(|view| (view.title, view.id))
        .collect();
    ids.sort();
    assert_eq!(ids, [("First".to_string(), 1), ("Second".to_string(), 2)]);
}

#[test]
fn control_characters_leave_and_titles_are_cut_at_eighty_characters() {
    let start = Instant::now();
    let mut tracker = Tracker::default();
    let long: String = "é".repeat(200);
    tracker.apply(
        P,
        &[
            chat("a", "Hi\u{7}\u{1b}[31m there", Some(ChatState::Working)),
            chat("b", &long, Some(ChatState::Working)),
            chat("c", " \u{0}\u{1} ", Some(ChatState::Working)),
        ],
        start,
        0,
    );
    let titles: Vec<String> = tracker.views().into_iter().map(|view| view.title).collect();
    assert_eq!(titles.len(), 2, "a title with nothing left is not shown");
    assert!(
        titles
            .iter()
            .all(|title| !title.chars().any(char::is_control))
    );
    assert!(titles.iter().any(|title| title.chars().count() == 80));
}

#[test]
fn a_repeated_key_in_one_read_counts_once_and_two_programs_do_not_mix() {
    let start = Instant::now();
    let mut tracker = Tracker::default();
    tracker.apply(
        P,
        &[
            chat("a", "One", Some(ChatState::Working)),
            chat("a", "Again", Some(ChatState::Working)),
        ],
        start,
        0,
    );
    tracker.apply(
        "Other",
        &[chat("a", "Elsewhere", Some(ChatState::Working))],
        start,
        0,
    );
    let mut titles: Vec<String> = tracker.views().into_iter().map(|view| view.title).collect();
    titles.sort();
    assert_eq!(titles, ["Elsewhere", "One"]);
}

#[test]
fn five_hundred_old_chats_are_left_out_quickly() {
    let start = Instant::now();
    let old: Vec<Seen> = (0..500)
        .map(|n| {
            chat(
                &format!("old-{n}"),
                &format!("Old chat {n}"),
                Some(ChatState::Done),
            )
        })
        .collect();
    let began = std::time::Instant::now();
    let mut tracker = Tracker::default();
    for second in 0..5 {
        tracker.apply(P, &old, after(start, second), 0);
        tracker.expire(after(start, second));
        assert!(tracker.views().is_empty());
    }
    assert!(
        began.elapsed() < Duration::from_secs(2),
        "took {:?}",
        began.elapsed()
    );
}

#[test]
fn a_read_that_fails_keeps_the_live_chats_for_ten_seconds_and_then_drops_them() {
    let start = Instant::now();
    let mut tracker = Tracker::default();
    tracker.apply(P, &[chat("a", "Live", Some(ChatState::Working))], start, 0);
    tracker.failed(P, after(start, 1), 1_000);
    tracker.failed(P, after(start, 9), 9_000);
    assert_eq!(states(&tracker), [("Live".to_string(), ChatState::Working)]);
    tracker.failed(P, after(start, 11), 11_000);
    assert!(
        tracker.views().is_empty(),
        "ten seconds of failed reads drop them"
    );
}

#[test]
fn an_empty_read_that_worked_empties_the_list_at_once() {
    let start = Instant::now();
    let mut tracker = Tracker::default();
    tracker.apply(P, &[chat("a", "Live", Some(ChatState::Working))], start, 0);
    tracker.apply(P, &[], after(start, 1), 1_000);
    assert!(tracker.views().is_empty());
}

#[test]
fn a_read_that_works_restarts_the_ten_second_count() {
    let start = Instant::now();
    let mut tracker = Tracker::default();
    tracker.apply(P, &[chat("a", "Live", Some(ChatState::Working))], start, 0);
    tracker.failed(P, after(start, 1), 1_000);
    tracker.apply(
        P,
        &[chat("a", "Live", Some(ChatState::Working))],
        after(start, 5),
        5_000,
    );
    tracker.failed(P, after(start, 9), 9_000);
    tracker.failed(P, after(start, 14), 14_000);
    assert_eq!(
        states(&tracker).len(),
        1,
        "counted again from the failure at 9 s"
    );
    tracker.failed(P, after(start, 19), 19_000);
    assert!(tracker.views().is_empty());
}

#[test]
fn at_most_thirty_chats_leave_the_pc_and_they_are_the_most_urgent() {
    let start = Instant::now();
    let mut tracker = Tracker::default();
    let mut read: Vec<Seen> = (0..100)
        .map(|n| {
            chat(
                &format!("w{n}"),
                &format!("Working {n}"),
                Some(ChatState::Working),
            )
        })
        .collect();
    read.push(chat("asks", "Asks", Some(ChatState::NeedsYou)));
    tracker.apply(P, &read, start, 5_000);
    let views = tracker.views();
    assert_eq!(views.len(), 30);
    assert_eq!(views[0].title, "Asks", "asks you comes first");
    assert!(
        views.iter().any(|view| view.title == "Working 99"),
        "the newest working chats are kept"
    );
    assert!(!views.iter().any(|view| view.title == "Working 0"));
}

#[test]
fn a_program_that_is_off_leaves_at_once_with_every_chat_of_it() {
    let start = Instant::now();
    let mut tracker = Tracker::default();
    tracker.apply(
        P,
        &[
            chat("a", "Working", Some(ChatState::Working)),
            chat("b", "Asking", Some(ChatState::NeedsYou)),
        ],
        start,
        0,
    );
    assert_eq!(states(&tracker).len(), 2);
    tracker.forget(P);
    assert!(states(&tracker).is_empty());
}

#[test]
fn a_chats_title_is_found_by_its_session_id_and_the_id_never_leaves_the_tracker() {
    let mut tracker = Tracker::default();
    let start = Instant::now();
    tracker.apply(
        "Claude Code",
        &[chat("s1", "Fix the build", Some(ChatState::Working))],
        start,
        1,
    );
    assert_eq!(
        tracker.title_of("Claude Code", "s1").as_deref(),
        Some("Fix the build")
    );
    assert_eq!(tracker.title_of("Claude Code", "s2"), None);
    assert_eq!(
        tracker.title_of("OpenCode", "s1"),
        None,
        "the program is part of the key"
    );
    let shown = format!("{:?}", tracker.views());
    assert!(shown.contains("Fix the build"));
    assert!(
        !shown.contains("s1"),
        "the session id is not in the list: {shown}"
    );
}
