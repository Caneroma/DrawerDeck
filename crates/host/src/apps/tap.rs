//! The checks an app button passes before its link acts (a run, a row, a scene, a level).
//! They read the value as it is now, and the question as the person saw and confirmed it.

use deck_protocol::{InfoRow, InfoValue, RowCan};

/// Why a tap does not act.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// The program's connection is off.
    Off,
    /// The row is not listed now, or it cannot be run.
    Gone,
    /// The button or the row asks first and the device has not confirmed.
    Asks,
    /// The question or the row's offer changed between the look and the tap.
    Changed,
}

/// What the person tapped: a row of the list (or none), the confirmation, the question they
/// saw and confirmed (empty: none), and what the row offered then.
pub struct Tap<'a> {
    pub row: Option<&'a str>,
    pub confirm: bool,
    pub asked: &'a str,
    pub can: i32,
}

/// The refusal of a tap, or none. `allowed` (the decks-host check) goes in front of this.
pub fn refusal(connection_on: bool, value: &InfoValue, tap: &Tap) -> Option<Refusal> {
    if !connection_on {
        return Some(Refusal::Off);
    }
    // A row is checked on its own question and its own offer; the tile's question is the tile's.
    let question = match tap.row {
        None => value.ask.as_str(),
        Some(id) => {
            let listed: &InfoRow = match value.rows.iter().find(|listed| listed.id == id) {
                Some(listed) if listed.can != RowCan::None as i32 => listed,
                _ => return Some(Refusal::Gone),
            };
            if tap.can != listed.can {
                return Some(Refusal::Changed);
            }
            listed.ask.as_str()
        }
    };
    if question.is_empty() {
        return (!tap.asked.is_empty()).then_some(Refusal::Changed);
    }
    if tap.asked.is_empty() {
        return Some(Refusal::Asks);
    }
    if tap.asked != question {
        return Some(Refusal::Changed);
    }
    (!tap.confirm).then_some(Refusal::Asks)
}
