//! The asks and their rules, with an injected clock: an answer is taken once, only from a
//! device that was shown the ask and still has the rights, only while it waits, and only when
//! it is whole. Silence (the time over, the connection gone, the app closed) is never an allow.

use std::collections::BTreeSet;

use super::{Answer, AnswerError, Ask, Book, Choice, Content, Outcome, Picked, Question, View};
use crate::asks::ASK_TIME_MS;
use crate::asks::ENDED_KEPT_MS;

const T0: u64 = 1_000_000;

fn command(deny_only: bool) -> Ask {
    Ask {
        id: "ask-1".to_string(),
        source: "Claude".to_string(),
        title: "Plan the trip".to_string(),
        project: "site".to_string(),
        since_ms: T0,
        deadline_ms: T0 + ASK_TIME_MS,
        content: Content::Command {
            command: "cargo test".to_string(),
            says: "Run the tests".to_string(),
        },
        deny_only,
        shown_to: BTreeSet::from(["phone".to_string()]),
        choices_only: false,
    }
}

fn questions(count: usize, choices: usize, several: bool) -> Ask {
    let question = Question {
        text: "Which?".to_string(),
        header: "Pick".to_string(),
        several,
        choices: (0..choices)
            .map(|n| Choice {
                name: format!("choice {n}"),
                explains: String::new(),
            })
            .collect(),
    };
    Ask {
        content: Content::Questions(vec![question; count]),
        ..command(false)
    }
}

fn pick(chosen: &[usize], own: &str) -> Picked {
    Picked {
        chosen: chosen.to_vec(),
        own_text: own.to_string(),
    }
}

#[test]
fn silence_is_never_an_allow_and_the_time_over_ends_the_ask() {
    let mut book = Book::default();
    book.raise(command(false));
    assert_eq!(book.expire(T0 + ASK_TIME_MS - 1), Vec::<String>::new());
    assert_eq!(book.expire(T0 + ASK_TIME_MS), ["ask-1"]);
    assert_eq!(
        book.answer("ask-1", "phone", true, &Answer::Allow, T0 + ASK_TIME_MS + 1),
        Err(AnswerError::Gone),
        "an ask that timed out cannot be allowed later"
    );
}

#[test]
fn only_a_device_that_was_shown_the_ask_can_answer_it() {
    let mut book = Book::default();
    book.raise(command(false));
    assert_eq!(
        book.answer("ask-1", "tablet", true, &Answer::Allow, T0),
        Err(AnswerError::NotAllowed)
    );
    assert!(book.waiting("ask-1"), "a refused answer ends nothing");
    assert_eq!(
        book.answer("ask-1", "phone", false, &Answer::Allow, T0),
        Err(AnswerError::NotAllowed),
        "a device whose right was taken meanwhile is refused"
    );
    assert!(book.waiting("ask-1"));
}

#[test]
fn an_answer_is_taken_once_and_a_second_one_finds_nothing() {
    let mut book = Book::default();
    book.raise(command(false));
    assert_eq!(
        book.answer("ask-1", "phone", true, &Answer::Allow, T0),
        Ok(Answer::Allow)
    );
    assert_eq!(
        book.answer("ask-1", "phone", true, &Answer::Deny, T0 + 1),
        Err(AnswerError::Gone)
    );
}

#[test]
fn a_wrong_id_finds_nothing() {
    let mut book = Book::default();
    book.raise(command(false));
    assert_eq!(
        book.answer("ask-2", "phone", true, &Answer::Allow, T0),
        Err(AnswerError::Gone)
    );
}

#[test]
fn an_ask_that_left_something_out_can_only_be_denied() {
    let mut book = Book::default();
    book.raise(command(true));
    assert_eq!(
        book.answer("ask-1", "phone", true, &Answer::Allow, T0),
        Err(AnswerError::Invalid),
        "the PC refuses an allow whatever the device sends"
    );
    assert!(book.waiting("ask-1"));
    assert_eq!(
        book.answer("ask-1", "phone", true, &Answer::Deny, T0),
        Ok(Answer::Deny)
    );
}

#[test]
fn an_allow_is_not_for_questions_and_a_deny_is_not_for_them_either() {
    let mut book = Book::default();
    book.raise(questions(1, 2, false));
    assert_eq!(
        book.answer("ask-1", "phone", true, &Answer::Allow, T0),
        Err(AnswerError::Invalid)
    );
    assert_eq!(
        book.answer("ask-1", "phone", true, &Answer::Deny, T0),
        Err(AnswerError::Invalid)
    );
}

#[test]
fn an_invalid_answer_to_questions_leaves_the_ask_waiting() {
    let mut book = Book::default();
    book.raise(questions(2, 3, false));
    let short = Answer::Questions(vec![pick(&[0], "")]);
    assert_eq!(
        book.answer("ask-1", "phone", true, &short, T0),
        Err(AnswerError::Invalid),
        "one answer for each question"
    );
    let out_of_range = Answer::Questions(vec![pick(&[0], ""), pick(&[3], "")]);
    assert_eq!(
        book.answer("ask-1", "phone", true, &out_of_range, T0),
        Err(AnswerError::Invalid)
    );
    let two_on_one = Answer::Questions(vec![pick(&[0, 1], ""), pick(&[0], "")]);
    assert_eq!(
        book.answer("ask-1", "phone", true, &two_on_one, T0),
        Err(AnswerError::Invalid),
        "one choice only when the question is not several"
    );
    let empty = Answer::Questions(vec![pick(&[], "  "), pick(&[0], "")]);
    assert_eq!(
        book.answer("ask-1", "phone", true, &empty, T0),
        Err(AnswerError::Invalid),
        "a question needs a choice or a text"
    );
    assert!(book.waiting("ask-1"));
    let right = Answer::Questions(vec![pick(&[1], ""), pick(&[], "my own answer")]);
    assert_eq!(
        book.answer("ask-1", "phone", true, &right, T0),
        Ok(right.clone())
    );
}

#[test]
fn several_choices_are_taken_when_the_question_allows_them_and_an_own_text_is_an_answer() {
    let mut book = Book::default();
    book.raise(questions(1, 4, true));
    let both = Answer::Questions(vec![pick(&[0, 2], "and this")]);
    assert_eq!(
        book.answer("ask-1", "phone", true, &both, T0),
        Ok(both.clone())
    );
}

#[test]
fn an_own_text_that_is_too_long_is_refused() {
    let mut book = Book::default();
    book.raise(questions(1, 2, false));
    let long = Answer::Questions(vec![pick(&[], &"x".repeat(2001))]);
    assert_eq!(
        book.answer("ask-1", "phone", true, &long, T0),
        Err(AnswerError::Invalid)
    );
}

#[test]
fn an_ended_matter_stays_ten_seconds_without_its_content() {
    let mut book = Book::default();
    book.raise(command(false));
    assert!(book.end("ask-1", Outcome::Elsewhere, T0));
    let seen = book.view("phone", T0 + ENDED_KEPT_MS - 1);
    assert!(matches!(
        seen.as_slice(),
        [View::Ended {
            outcome: Outcome::Elsewhere,
            ..
        }]
    ));
    book.prune(T0 + ENDED_KEPT_MS);
    assert!(book.view("phone", T0 + ENDED_KEPT_MS).is_empty());
}

#[test]
fn a_device_sees_its_own_waiting_asks_first_and_then_what_ended() {
    let mut book = Book::default();
    book.raise(command(false));
    let mut other = command(false);
    other.id = "ask-2".to_string();
    other.shown_to = BTreeSet::from(["tablet".to_string()]);
    book.raise(other);
    let mine = book.view("phone", T0);
    assert_eq!(mine.len(), 1, "only the ask shown to the phone");
    book.end("ask-1", Outcome::Denied, T0);
    let after = book.view("phone", T0 + 1);
    assert!(matches!(
        after.as_slice(),
        [View::Ended {
            outcome: Outcome::Denied,
            ..
        }]
    ));
    assert!(
        book.view("tablet", T0 + 1)
            .iter()
            .all(|v| matches!(v, View::Waiting { .. }))
    );
}

#[test]
fn leaving_the_app_closes_every_ask_and_nothing_is_allowed() {
    let mut book = Book::default();
    book.raise(command(false));
    assert_eq!(book.clear(), ["ask-1"]);
    assert_eq!(
        book.answer("ask-1", "phone", true, &Answer::Allow, T0),
        Err(AnswerError::Gone)
    );
}

#[test]
fn nothing_of_an_ask_or_an_answer_is_shown_by_debug() {
    let ask = Ask {
        content: Content::Command {
            command: "rm -rf secret-path-marker".to_string(),
            says: "marker-says".to_string(),
        },
        ..command(false)
    };
    let text = format!("{ask:?} {:?}", ask.content);
    assert!(
        !text.contains("secret-path-marker") && !text.contains("marker-says"),
        "{text}"
    );
    let answer = Answer::Questions(vec![pick(&[0], "typed-marker")]);
    let shown = format!("{answer:?}");
    assert!(!shown.contains("typed-marker"), "{shown}");
}

#[test]
fn a_waiting_ask_gets_a_new_time_only_when_less_than_half_of_it_is_left() {
    let mut book = Book::default();
    book.raise(command(false));
    assert!(
        !book.renew("ask-1", T0 + 1_000),
        "nearly all of its time is left"
    );
    assert_eq!(
        book.view("phone", T0 + 1_000)
            .into_iter()
            .find_map(|view| match view {
                View::Waiting { left_ms, .. } => Some(left_ms),
                View::Ended { .. } => None,
            }),
        Some(ASK_TIME_MS - 1_000),
        "the time is kept as it was"
    );
    let late = T0 + ASK_TIME_MS / 2 + 1;
    assert!(book.renew("ask-1", late), "less than half is left");
    let left = book
        .view("phone", late)
        .into_iter()
        .find_map(|view| match view {
            View::Waiting { left_ms, .. } => Some(left_ms),
            View::Ended { .. } => None,
        });
    assert_eq!(left, Some(ASK_TIME_MS), "a new time of its own");
    assert!(!book.renew("missing", late), "no such ask");
}
