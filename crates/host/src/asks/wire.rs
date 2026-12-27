//! The asks as the protocol's messages, and an answer read from a request. Pure: nothing is
//! added to what an ask holds, and nothing of it is shortened. Each error has a code and a short
//! line that repeats nothing of the ask.

use deck_protocol::{
    AnswerChatRequest, AskEnded as WireEnded, AskOutcome, ChatAsk, ChatAskList, CommandAsk,
    FileAsk, FileLine, FileLineKind, Question as WireQuestion, QuestionAsk, QuestionChoice,
    ToolAsk, answer_chat_request, chat_ask,
};

use super::book::{Answer, AnswerError, Content, LineKind, Outcome, Picked};
use super::service::OwnedView;

/// The list of the asks a device is shown, in the order they are given.
pub fn chat_ask_list(views: &[OwnedView]) -> ChatAskList {
    ChatAskList {
        asks: views.iter().map(ask_message).collect(),
    }
}

fn ask_message(view: &OwnedView) -> ChatAsk {
    match view {
        OwnedView::Waiting { ask, left_ms } => ChatAsk {
            id: ask.id.clone(),
            source: ask.source.clone(),
            title: ask.title.clone(),
            project: ask.project.clone(),
            since_ms: ask.since_ms,
            left_ms: *left_ms,
            deny_only: ask.deny_only,
            choices_only: ask.choices_only,
            kind: Some(kind_of(&ask.content)),
        },
        OwnedView::Ended { id, outcome } => ChatAsk {
            id: id.clone(),
            source: String::new(),
            title: String::new(),
            project: String::new(),
            since_ms: 0,
            left_ms: 0,
            deny_only: false,
            choices_only: false,
            kind: Some(chat_ask::Kind::Ended(WireEnded {
                outcome: outcome_of(*outcome) as i32,
            })),
        },
    }
}

fn kind_of(content: &Content) -> chat_ask::Kind {
    match content {
        Content::Command { command, says } => chat_ask::Kind::Command(CommandAsk {
            command: command.clone(),
            says: says.clone(),
        }),
        Content::File {
            file,
            lines,
            more,
            note,
        } => chat_ask::Kind::File(FileAsk {
            file: file.clone(),
            lines: lines
                .iter()
                .map(|line| FileLine {
                    kind: match line.kind {
                        LineKind::Gone => FileLineKind::FileLineGone,
                        LineKind::New => FileLineKind::FileLineNew,
                        LineKind::Same => FileLineKind::FileLineSame,
                    } as i32,
                    text: line.text.clone(),
                })
                .collect(),
            more: u32::try_from(*more).unwrap_or(u32::MAX),
            note: note.clone(),
        }),
        Content::Tool { tool, detail } => chat_ask::Kind::Tool(ToolAsk {
            tool: tool.clone(),
            detail: detail.clone(),
        }),
        Content::Questions(questions) => chat_ask::Kind::Questions(QuestionAsk {
            questions: questions
                .iter()
                .map(|question| WireQuestion {
                    text: question.text.clone(),
                    header: question.header.clone(),
                    several: question.several,
                    choices: question
                        .choices
                        .iter()
                        .map(|choice| QuestionChoice {
                            name: choice.name.clone(),
                            explains: choice.explains.clone(),
                        })
                        .collect(),
                })
                .collect(),
        }),
    }
}

fn outcome_of(outcome: Outcome) -> AskOutcome {
    match outcome {
        Outcome::Allowed => AskOutcome::AskAllowed,
        Outcome::Denied => AskOutcome::AskDenied,
        Outcome::Answered => AskOutcome::AskAnswered,
        Outcome::Elsewhere => AskOutcome::AskElsewhere,
        Outcome::TooLate => AskOutcome::AskTooLate,
    }
}

/// The answer a request carries. None when it carries none.
pub fn answer_of(request: &AnswerChatRequest) -> Option<Answer> {
    match request.answer.as_ref()? {
        answer_chat_request::Answer::Allow(_) => Some(Answer::Allow),
        answer_chat_request::Answer::Deny(_) => Some(Answer::Deny),
        answer_chat_request::Answer::Answers(answers) => Some(Answer::Questions(
            answers
                .answers
                .iter()
                .map(|answer| Picked {
                    chosen: answer.chosen.iter().map(|&index| index as usize).collect(),
                    own_text: answer.own_text.clone(),
                })
                .collect(),
        )),
    }
}

/// The code and the line for an error of an answer.
pub fn error_of(error: AnswerError) -> (&'static str, &'static str, bool) {
    match error {
        AnswerError::Gone => ("ASK_GONE", "That question is no longer waiting.", false),
        AnswerError::NotAllowed => ("PERMISSION_DENIED", "Permission denied", false),
        AnswerError::Invalid => ("INVALID_ARGUMENT", "Invalid answer", false),
        AnswerError::Failed => (
            "ASK_FAILED",
            "The answer did not reach the program. Nothing was sent again.",
            true,
        ),
    }
}

#[cfg(test)]
#[path = "wire_tests.rs"]
mod tests;
