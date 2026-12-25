//! "Speakers or headset": the outputs a button of one of a few chooses, made from the
//! sound outputs this PC lists. A new button starts with the connected outputs only
//! (at most four), and nothing else is chosen for the person. "Which ones" turns each
//! listed output on or off, keeps two to four on, and names each one (a label of 1 to
//! 14 characters, never the same as another's). An output that is not connected now
//! may be on, and stays in the list. Pure: the listing comes from the PC (`reach`).

use deck_host::levels::few::Offered;
use deck_host::macros::few::{FewOutput, MAX_LABEL_CHARS, MAX_OUTPUTS, MIN_OUTPUTS, label_key};

use super::sentence::Piece;

pub const TILE: &str = "Speakers or headset";
pub const TILE_LINE: &str = "One press changes where sound comes out";
/// The name a new one of a few starts with.
pub const NAME: &str = "Sound goes to";
pub const PICTURE: &str = "headphones";
pub const TWO_AT_LEAST: &str = "Keep at least two outputs on.";
pub const FOUR_AT_MOST: &str = "Four outputs at most.";
pub const LABEL_EMPTY: &str = "A name of 1 to 14 letters.";
pub const LABEL_LONG: &str = "A name of 1 to 14 letters.";
pub const LABEL_SAME: &str = "Another output has this name.";

/// One row of "Which ones": an output the PC lists, or a stored one the PC does not list now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub name: String,
    pub port: Option<String>,
    pub label: String,
    pub icon: String,
    /// The sound server's long name of the output; empty for a stored output it does not list.
    pub long: String,
    /// Whether the PC lists it as connected now.
    pub there: bool,
    pub on: bool,
}

/// The tile is offered where the PC lists at least two outputs and at least two are connected.
pub fn offered(listing: &[Offered]) -> bool {
    listing.len() >= MIN_OUTPUTS && listing.iter().filter(|o| o.there).count() >= MIN_OUTPUTS
}

/// The outputs a new button starts with: the connected ones the PC lists, in its order, at most four.
pub fn first(listing: &[Offered]) -> Vec<FewOutput> {
    let mut taken: Vec<String> = Vec::new();
    listing
        .iter()
        .filter(|o| o.there)
        .take(MAX_OUTPUTS)
        .map(|o| {
            let label = unique(&o.label, &taken);
            taken.push(label.clone());
            FewOutput {
                name: o.name.clone(),
                port: o.port.clone(),
                label,
                icon: o.icon.clone(),
            }
        })
        .collect()
}

/// The rows of "Which ones": the connected outputs the PC lists and the stored ones, in the
/// PC's order; then the stored outputs the PC does not list now. An output that is not
/// connected and not chosen is not a row: it appears when it is plugged in.
pub fn rows(listing: &[Offered], outputs: &[FewOutput]) -> Vec<Row> {
    let mut rows: Vec<Row> = listing
        .iter()
        .filter(|o| o.there || outputs.iter().any(|out| same(out, &o.name, &o.port)))
        .map(|o| {
            let stored = outputs.iter().find(|out| same(out, &o.name, &o.port));
            Row {
                name: o.name.clone(),
                port: o.port.clone(),
                label: stored.map_or_else(|| o.label.clone(), |out| out.label.clone()),
                icon: stored.map_or_else(|| o.icon.clone(), |out| out.icon.clone()),
                long: o.long.clone(),
                there: o.there,
                on: stored.is_some(),
            }
        })
        .collect();
    for out in outputs {
        if !listing.iter().any(|o| same(out, &o.name, &o.port)) {
            rows.push(Row {
                name: out.name.clone(),
                port: out.port.clone(),
                label: out.label.clone(),
                icon: out.icon.clone(),
                long: String::new(),
                there: false,
                on: true,
            });
        }
    }
    rows
}

/// Turns the output (`name`, `port`) on or off. The outputs stay in the PC's order;
/// two are kept at least and four at most. An output turned on gets a label that no
/// other one has. Nothing changes when it is refused.
pub fn switch(
    outputs: &mut Vec<FewOutput>,
    listing: &[Offered],
    name: &str,
    port: Option<&str>,
    on: bool,
) -> Result<(), &'static str> {
    let mut all = rows(listing, outputs);
    let Some(row) = all
        .iter_mut()
        .find(|row| row.name == name && row.port.as_deref() == port)
    else {
        return Err("This output is not listed.");
    };
    if row.on == on {
        return Ok(());
    }
    row.on = on;
    let count = all.iter().filter(|row| row.on).count();
    if count < MIN_OUTPUTS {
        return Err(TWO_AT_LEAST);
    }
    if count > MAX_OUTPUTS {
        return Err(FOUR_AT_MOST);
    }
    // A new output's label must not be one that a stored output already has.
    let mut taken: Vec<String> = outputs.iter().map(|out| out.label.clone()).collect();
    let mut next = Vec::new();
    for row in all.iter().filter(|row| row.on) {
        let label = if outputs.iter().any(|out| same(out, &row.name, &row.port)) {
            row.label.clone()
        } else {
            unique(&row.label, &taken)
        };
        taken.push(label.clone());
        next.push(FewOutput {
            name: row.name.clone(),
            port: row.port.clone(),
            label,
            icon: row.icon.clone(),
        });
    }
    *outputs = next;
    Ok(())
}

/// Names the output (`name`, `port`) that is on: the label is trimmed, one to 14
/// characters, and no other output's (whatever its case). Nothing changes when refused.
pub fn rename(
    outputs: &mut [FewOutput],
    name: &str,
    port: Option<&str>,
    text: &str,
) -> Result<(), &'static str> {
    let label = text.trim();
    let chars = label.chars().count();
    if chars == 0 {
        return Err(LABEL_EMPTY);
    }
    if chars > MAX_LABEL_CHARS {
        return Err(LABEL_LONG);
    }
    let same_word = |other: &FewOutput| {
        !(other.name == name && other.port.as_deref() == port)
            && label_key(&other.label) == label_key(label)
    };
    if outputs.iter().any(same_word) {
        return Err(LABEL_SAME);
    }
    let Some(out) = outputs
        .iter_mut()
        .find(|out| same(out, name, &port.map(str::to_string)))
    else {
        return Err("This output is not on.");
    };
    out.label = label.to_string();
    Ok(())
}

/// `label`, or the same word with a number after it when another output has the
/// word already. The result is never longer than 14 characters.
pub fn unique(label: &str, taken: &[String]) -> String {
    let clash = |word: &str| {
        taken
            .iter()
            .any(|other| label_key(other) == label_key(word))
    };
    let label = label.trim();
    if !clash(label) {
        return label.to_string();
    }
    for number in 2.. {
        let suffix = format!(" {number}");
        let room = MAX_LABEL_CHARS.saturating_sub(suffix.chars().count());
        let base: String = label.chars().take(room).collect();
        let word = format!("{}{suffix}", base.trim_end());
        if !clash(&word) {
            return word;
        }
    }
    unreachable!("an unbounded count finds a free word")
}

/// The name of one output being changed in its own field. It belongs to the button it was
/// begun for (`owner`: the stored button's id, or "made" for a button not stored yet), and only
/// what the person typed into it may rename the output: `typed` is set by the field.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NameEdit {
    pub owner: String,
    pub name: String,
    pub port: Option<String>,
    pub text: String,
    pub typed: bool,
    /// The field is to take the keyboard, with its name selected, when it is drawn.
    pub focus: bool,
    /// Why the last name typed was refused; the field keeps it.
    pub refused: Option<&'static str>,
}

/// How an edit ended: the name is stored, nothing changed, or the name was refused (it stays).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ended {
    Stored,
    Unchanged,
    Refused,
}

impl NameEdit {
    /// The edit of `output`'s name for the button `owner`: the field starts with the name it has.
    pub fn begin(owner: &str, output: &FewOutput) -> Self {
        Self {
            owner: owner.to_string(),
            name: output.name.clone(),
            port: output.port.clone(),
            text: output.label.clone(),
            typed: false,
            focus: false,
            refused: None,
        }
    }
}

/// Ends `edit` as Enter or leaving the field does, on the outputs of the button `owner`. A
/// name is stored only when the person typed it, and only for the button the edit belongs to.
pub fn commit(edit: &mut NameEdit, owner: &str, outputs: &mut [FewOutput]) -> Ended {
    if edit.owner != owner || !edit.typed {
        return Ended::Unchanged;
    }
    if edit.text.trim() == label_of_output(outputs, &edit.name, edit.port.as_deref()) {
        return Ended::Unchanged;
    }
    match rename(outputs, &edit.name, edit.port.as_deref(), &edit.text) {
        Ok(()) => {
            edit.refused = None;
            Ended::Stored
        }
        Err(words) => {
            edit.refused = Some(words);
            Ended::Refused
        }
    }
}

fn label_of_output(outputs: &[FewOutput], name: &str, port: Option<&str>) -> String {
    outputs
        .iter()
        .find(|out| out.name == name && out.port.as_deref() == port)
        .map(|out| out.label.trim().to_string())
        .unwrap_or_default()
}

/// The sentence under the picture: "Tap to switch between Speakers and Headset."
pub fn sentence(outputs: &[FewOutput]) -> Vec<Piece> {
    let labels: Vec<&str> = outputs.iter().map(|out| out.label.as_str()).collect();
    vec![
        Piece::Plain("Tap to switch between ".into()),
        Piece::Strong(join_words(&labels)),
        Piece::Plain(".".into()),
    ]
}

/// The sentence as plain text, for the tests.
#[cfg(test)]
pub fn sentence_text(outputs: &[FewOutput]) -> String {
    sentence(outputs)
        .into_iter()
        .map(|piece| match piece {
            Piece::Plain(text) | Piece::Strong(text) => text,
            Piece::Gap => String::new(),
        })
        .collect()
}

/// "A", "A and B", "A, B and C": the labels in their order.
fn join_words(labels: &[&str]) -> String {
    match labels {
        [] => String::new(),
        [one] => (*one).to_string(),
        [head @ .., last] => format!("{} and {last}", head.join(", ")),
    }
}

fn same(out: &FewOutput, name: &str, port: &Option<String>) -> bool {
    out.name == name && out.port == *port
}

#[cfg(test)]
#[path = "few_pick_tests.rs"]
mod tests;
