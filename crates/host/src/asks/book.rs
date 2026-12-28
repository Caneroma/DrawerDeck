//! The asks of the AI chats and their rules. Pure: the clock is handed in. An answer is taken
//! once, only from a device that was shown the ask and still has its rights, only while the ask
//! waits, and only when it is whole and valid. Nothing here allows by silence: an ask that is
//! left alone ends as too late, and the hook then gets no decision.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use super::{ASK_TIME_MS, ENDED_KEPT_MS};

/// The most characters of one's own answer to a question.
pub const MAX_OWN_TEXT: usize = 2000;

/// One line of a file change. Its text is not shown by `Debug`.
#[derive(Clone, PartialEq, Eq)]
pub struct Line {
    pub kind: LineKind,
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineKind {
    Gone,
    New,
    Same,
}

/// One choice of a question.
#[derive(Clone, PartialEq, Eq)]
pub struct Choice {
    pub name: String,
    pub explains: String,
}

/// One question with its choices.
#[derive(Clone, PartialEq, Eq)]
pub struct Question {
    pub text: String,
    pub header: String,
    pub several: bool,
    pub choices: Vec<Choice>,
}

/// What an ask is about. `Debug` leaves the words out.
#[derive(Clone, PartialEq, Eq)]
pub enum Content {
    Command {
        command: String,
        says: String,
    },
    File {
        file: String,
        lines: Vec<Line>,
        more: usize,
        note: String,
    },
    Tool {
        tool: String,
        detail: String,
    },
    Questions(Vec<Question>),
}

/// One ask of an AI chat that waits for an answer. `Debug` leaves its content out.
#[derive(Clone, PartialEq, Eq)]
pub struct Ask {
    pub id: String,
    pub source: String,
    pub title: String,
    pub project: String,
    pub since_ms: u64,
    pub deadline_ms: u64,
    pub content: Content,
    /// Something was left out: the ask can only be denied.
    pub deny_only: bool,
    /// The devices that were shown the ask; only they may answer it.
    pub shown_to: BTreeSet<String>,
    /// Only the listed choices can be answered: an answer of one's own is refused.
    pub choices_only: bool,
}

/// How an ask ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Allowed,
    Denied,
    Answered,
    Elsewhere,
    TooLate,
}

/// The answer of a device. `Debug` leaves one's own text out.
#[derive(Clone, PartialEq, Eq)]
pub enum Answer {
    Allow,
    Deny,
    Questions(Vec<Picked>),
}

/// The choices of one question, by index, and one's own text. `Debug` leaves the text out.
#[derive(Clone, PartialEq, Eq)]
pub struct Picked {
    pub chosen: Vec<usize>,
    pub own_text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnswerError {
    /// No such ask waits any more: unknown, answered already, or timed out.
    Gone,
    /// This device may not answer it: not shown the ask, or without the rights.
    NotAllowed,
    /// The answer does not fit the ask. The ask keeps waiting.
    Invalid,
    /// The program did not take the answer. The ask keeps waiting; nothing is sent again by itself.
    Failed,
}

/// An ask that ended and is kept for the devices for ten seconds.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Ended {
    id: String,
    outcome: Outcome,
    at_ms: u64,
    shown_to: BTreeSet<String>,
}

/// What a device is shown: a waiting ask, or an ended one without its content.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View<'a> {
    Waiting { ask: &'a Ask, left_ms: u64 },
    Ended { id: &'a str, outcome: Outcome },
}

/// The asks, the ones that ended, and their rules.
#[derive(Debug, Default)]
pub struct Book {
    asks: BTreeMap<String, Ask>,
    ended: Vec<Ended>,
}

impl Book {
    /// Puts an ask in the list. Its id must be new.
    pub fn raise(&mut self, ask: Ask) {
        self.asks.insert(ask.id.clone(), ask);
    }

    /// Shows the waiting asks to a device that was not shown them when they were raised.
    /// True when any ask changed.
    pub fn admit(&mut self, device: &str) -> bool {
        let mut changed = false;
        for ask in self.asks.values_mut() {
            changed |= ask.shown_to.insert(device.to_string());
        }
        changed
    }

    /// Whether the ask waits.
    pub fn waiting(&self, id: &str) -> bool {
        self.asks.contains_key(id)
    }

    /// Each waiting ask with the devices that were shown it.
    pub fn waiting_shown(&self) -> Vec<(String, BTreeSet<String>)> {
        self.asks
            .values()
            .map(|ask| (ask.id.clone(), ask.shown_to.clone()))
            .collect()
    }

    /// Takes an answer from a device. `allowed` is whether the device has the rights now.
    /// Taken once: the ask ends with the answer. An answer that does not fit leaves it waiting.
    pub fn answer(
        &mut self,
        id: &str,
        device: &str,
        allowed: bool,
        answer: &Answer,
        now_ms: u64,
    ) -> Result<Answer, AnswerError> {
        self.may_answer(id, device, allowed, answer)?;
        let outcome = match answer {
            Answer::Allow => Outcome::Allowed,
            Answer::Deny => Outcome::Denied,
            Answer::Questions(_) => Outcome::Answered,
        };
        self.end(id, outcome, now_ms);
        Ok(answer.clone())
    }

    /// Whether an answer from this device may be taken now: the ask waits, the device was shown
    /// it and has the rights, and the answer fits. Nothing changes.
    pub fn may_answer(
        &self,
        id: &str,
        device: &str,
        allowed: bool,
        answer: &Answer,
    ) -> Result<(), AnswerError> {
        let ask = self.asks.get(id).ok_or(AnswerError::Gone)?;
        if !ask.shown_to.contains(device) || !allowed {
            return Err(AnswerError::NotAllowed);
        }
        check(&ask.content, ask.deny_only, answer)
    }

    /// Gives a waiting ask a new time of its own, when the program still waits for it and less
    /// than half of its time is left: a device is not told of a change for nothing. True when renewed.
    pub fn renew(&mut self, id: &str, now_ms: u64) -> bool {
        match self.asks.get_mut(id) {
            Some(ask) if ask.deadline_ms.saturating_sub(now_ms) < ASK_TIME_MS / 2 => {
                ask.deadline_ms = deadline_from(now_ms);
                true
            }
            _ => false,
        }
    }

    /// Ends a waiting ask with this outcome. True when it was waiting.
    pub fn end(&mut self, id: &str, outcome: Outcome, now_ms: u64) -> bool {
        let Some(ask) = self.asks.remove(id) else {
            return false;
        };
        self.ended.push(Ended {
            id: ask.id,
            outcome,
            at_ms: now_ms,
            shown_to: ask.shown_to,
        });
        true
    }

    /// Ends every ask whose time is over, as too late. Returns their ids.
    pub fn expire(&mut self, now_ms: u64) -> Vec<String> {
        let due: Vec<String> = self
            .asks
            .values()
            .filter(|ask| ask.deadline_ms <= now_ms)
            .map(|ask| ask.id.clone())
            .collect();
        for id in &due {
            self.end(id, Outcome::TooLate, now_ms);
        }
        due
    }

    /// Drops the ended asks that are older than the time they are kept.
    pub fn prune(&mut self, now_ms: u64) {
        self.ended
            .retain(|ended| now_ms.saturating_sub(ended.at_ms) < ENDED_KEPT_MS);
    }

    /// Ends every ask with no outcome kept: the app is closing. Returns their ids.
    /// Takes out the waiting asks of one program. Their ids are returned.
    pub fn clear_source(&mut self, source: &str) -> Vec<String> {
        let ids: Vec<String> = self
            .asks
            .values()
            .filter(|ask| ask.source == source)
            .map(|ask| ask.id.clone())
            .collect();
        self.asks.retain(|_, ask| ask.source != source);
        ids
    }

    pub fn clear(&mut self) -> Vec<String> {
        let ids: Vec<String> = self.asks.keys().cloned().collect();
        self.asks.clear();
        ids
    }

    /// What a device is shown now: its waiting asks, the oldest first, then the ended ones it
    /// was shown, the oldest first.
    pub fn view(&self, device: &str, now_ms: u64) -> Vec<View<'_>> {
        let mut waiting: Vec<&Ask> = self
            .asks
            .values()
            .filter(|ask| ask.shown_to.contains(device))
            .collect();
        waiting.sort_by_key(|ask| (ask.since_ms, ask.id.clone()));
        let mut out: Vec<View<'_>> = waiting
            .into_iter()
            .map(|ask| View::Waiting {
                ask,
                left_ms: ask.deadline_ms.saturating_sub(now_ms),
            })
            .collect();
        let mut ended: Vec<&Ended> = self
            .ended
            .iter()
            .filter(|ended| {
                ended.shown_to.contains(device)
                    && now_ms.saturating_sub(ended.at_ms) < ENDED_KEPT_MS
            })
            .collect();
        ended.sort_by_key(|ended| (ended.at_ms, ended.id.clone()));
        out.extend(ended.into_iter().map(|ended| View::Ended {
            id: &ended.id,
            outcome: ended.outcome,
        }));
        out
    }
}

/// Whether an answer fits the content of the ask. Allow is refused for an ask that left
/// something out, and for questions; a deny fits everything but questions.
pub fn check(content: &Content, deny_only: bool, answer: &Answer) -> Result<(), AnswerError> {
    match (content, answer) {
        (Content::Questions(_), Answer::Allow | Answer::Deny) => Err(AnswerError::Invalid),
        (Content::Questions(_), Answer::Questions(picked)) => check_questions(content, picked),
        (_, Answer::Questions(_)) => Err(AnswerError::Invalid),
        (_, Answer::Allow) if deny_only => Err(AnswerError::Invalid),
        (_, Answer::Allow | Answer::Deny) => Ok(()),
    }
}

fn check_questions(content: &Content, picked: &[Picked]) -> Result<(), AnswerError> {
    let Content::Questions(questions) = content else {
        return Err(AnswerError::Invalid);
    };
    if picked.len() != questions.len() {
        return Err(AnswerError::Invalid);
    }
    for (question, answer) in questions.iter().zip(picked) {
        let mut seen = BTreeSet::new();
        for &index in &answer.chosen {
            if index >= question.choices.len() || !seen.insert(index) {
                return Err(AnswerError::Invalid);
            }
        }
        if !question.several && answer.chosen.len() > 1 {
            return Err(AnswerError::Invalid);
        }
        if answer.chosen.is_empty() && answer.own_text.trim().is_empty() {
            return Err(AnswerError::Invalid);
        }
        if answer.own_text.chars().count() > MAX_OWN_TEXT {
            return Err(AnswerError::Invalid);
        }
    }
    Ok(())
}

/// The deadline of an ask that starts now.
pub fn deadline_from(now_ms: u64) -> u64 {
    now_ms.saturating_add(ASK_TIME_MS)
}

#[cfg(test)]
#[path = "book_tests.rs"]
mod tests;

/// The words of an ask are never shown by `Debug`: a log, an error or a file must not get them.
const WITHHELD: &str = "<withheld>";

impl fmt::Debug for Content {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Content({WITHHELD})")
    }
}

impl fmt::Debug for Ask {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Ask {{ id: {}, {WITHHELD} }}", self.id)
    }
}

impl fmt::Debug for Answer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Answer::Allow => f.write_str("Allow"),
            Answer::Deny => f.write_str("Deny"),
            Answer::Questions(_) => write!(f, "Questions({WITHHELD})"),
        }
    }
}

impl fmt::Debug for Picked {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Picked({WITHHELD})")
    }
}
