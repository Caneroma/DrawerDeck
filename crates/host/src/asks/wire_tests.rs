//! The asks as the protocol's messages: the content as it is, the lines of a change with their
//! kinds, the deny-only mark, the time left, the ended ones without content, and an answer read
//! back from the request.

use std::collections::BTreeSet;

use deck_protocol::{AnswerChatRequest, AskOutcome, FileLineKind, answer_chat_request, chat_ask};

use super::{answer_of, chat_ask_list, error_of};
use crate::asks::book::{Answer, AnswerError, Ask, Content, Line, LineKind, Outcome, Picked};
use crate::asks::service::OwnedView;

fn ask(content: Content, deny_only: bool) -> Ask {
    Ask {
        id: "abc".to_string(),
        source: "Claude".to_string(),
        title: "Plan".to_string(),
        project: "site".to_string(),
        since_ms: 5,
        deadline_ms: 65_000,
        content,
        deny_only,
        shown_to: BTreeSet::new(),
        choices_only: false,
    }
}

#[test]
fn a_waiting_command_keeps_its_text_and_says_whether_it_can_only_be_denied() {
    let list = chat_ask_list(&[OwnedView::Waiting {
        ask: Box::new(ask(
            Content::Command {
                command: "echo\u{202e}olleh".to_string(),
                says: "Say hello".to_string(),
            },
            true,
        )),
        left_ms: 42_000,
    }]);
    let shown = &list.asks[0];
    assert_eq!(shown.id, "abc");
    assert_eq!(shown.project, "site");
    assert_eq!(shown.left_ms, 42_000);
    assert!(shown.deny_only);
    let Some(chat_ask::Kind::Command(command)) = &shown.kind else {
        panic!("a command")
    };
    assert_eq!(
        command.command, "echo\u{202e}olleh",
        "sent as it is; the page marks it"
    );
    assert_eq!(command.says, "Say hello");
}

#[test]
fn file_lines_keep_their_kinds_and_the_count_left_out() {
    let list = chat_ask_list(&[OwnedView::Waiting {
        ask: Box::new(ask(
            Content::File {
                file: "index.html".to_string(),
                lines: vec![
                    Line {
                        kind: LineKind::Gone,
                        text: "a".to_string(),
                    },
                    Line {
                        kind: LineKind::New,
                        text: "b".to_string(),
                    },
                    Line {
                        kind: LineKind::Same,
                        text: "c".to_string(),
                    },
                ],
                more: 4,
                note: "Writes the whole file.".to_string(),
            },
            true,
        )),
        left_ms: 1,
    }]);
    let Some(chat_ask::Kind::File(file)) = &list.asks[0].kind else {
        panic!("a file")
    };
    let kinds: Vec<i32> = file.lines.iter().map(|l| l.kind).collect();
    assert_eq!(
        kinds,
        [
            FileLineKind::FileLineGone as i32,
            FileLineKind::FileLineNew as i32,
            FileLineKind::FileLineSame as i32
        ]
    );
    assert_eq!(file.more, 4);
}

#[test]
fn an_ended_matter_has_its_outcome_and_no_content() {
    let list = chat_ask_list(&[OwnedView::Ended {
        id: "abc".to_string(),
        outcome: Outcome::TooLate,
    }]);
    let shown = &list.asks[0];
    assert_eq!(shown.id, "abc");
    assert!(shown.source.is_empty() && shown.project.is_empty() && shown.title.is_empty());
    let Some(chat_ask::Kind::Ended(ended)) = &shown.kind else {
        panic!("ended")
    };
    assert_eq!(ended.outcome, AskOutcome::AskTooLate as i32);
}

#[test]
fn an_answer_is_read_from_the_request_and_a_missing_one_is_none() {
    let allow = AnswerChatRequest {
        ask_id: "abc".to_string(),
        answer: Some(answer_chat_request::Answer::Allow(Default::default())),
    };
    assert_eq!(answer_of(&allow), Some(Answer::Allow));
    let picked = AnswerChatRequest {
        ask_id: "abc".to_string(),
        answer: Some(answer_chat_request::Answer::Answers(
            deck_protocol::QuestionAnswers {
                answers: vec![deck_protocol::QuestionAnswer {
                    chosen: vec![2],
                    own_text: "x".to_string(),
                }],
            },
        )),
    };
    assert_eq!(
        answer_of(&picked),
        Some(Answer::Questions(vec![Picked {
            chosen: vec![2],
            own_text: "x".to_string()
        }]))
    );
    let none = AnswerChatRequest {
        ask_id: "abc".to_string(),
        answer: None,
    };
    assert_eq!(answer_of(&none), None);
}

#[test]
fn each_error_has_a_code_and_a_line_that_repeats_nothing_of_the_ask() {
    assert_eq!(error_of(AnswerError::Gone).0, "ASK_GONE");
    assert_eq!(error_of(AnswerError::NotAllowed).0, "PERMISSION_DENIED");
    assert_eq!(error_of(AnswerError::Invalid).0, "INVALID_ARGUMENT");
}

#[test]
fn a_question_of_opencode_says_that_only_its_choices_can_be_answered() {
    let question = |choices_only: bool| Ask {
        choices_only,
        ..ask(
            Content::Questions(vec![crate::asks::book::Question {
                text: "Which?".to_string(),
                header: "Colour".to_string(),
                several: false,
                choices: vec![crate::asks::book::Choice {
                    name: "Green".to_string(),
                    explains: String::new(),
                }],
            }]),
            false,
        )
    };
    let says = |choices_only: bool| {
        let list = chat_ask_list(&[OwnedView::Waiting {
            ask: Box::new(question(choices_only)),
            left_ms: 1,
        }]);
        list.asks[0].choices_only
    };
    assert!(
        says(true),
        "an answer of one's own is refused for OpenCode's questions"
    );
    assert!(
        !says(false),
        "Claude's questions take an answer of one's own"
    );
}
