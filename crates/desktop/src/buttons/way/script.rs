//! "What should it run?": the script a button runs, typed or read from a file.
//! Pure: the editor and
//! the file window are the page's (`script_page`); what is made of the text is
//! here. A script is never shown to a phone and is only kept in the button.

use std::io::Read;
use std::path::Path;

use deck_host::macros::script::MAX_SCRIPT_BYTES;

use super::results;
use crate::buttons::choices::{self, Choice};
use crate::macros::model::MacroForm;

const TOO_LONG: &str = "This file is too long to be a script.";
const NOT_TEXT: &str = "This file is not text, so it cannot be a script.";
const NOT_READ: &str = "This file cannot be read.";

/// The script button made of `text`, named "My script" until the person names
/// it. Nothing is made while the text is blank: "Use this script" waits for words.
pub fn made(text: &str) -> Option<(Choice, Box<MacroForm>)> {
    if text.trim().is_empty() {
        return None;
    }
    let (mut form, from) = results::blank();
    choices::change(&mut form, &from, Choice::Script);
    form.script = text.to_string();
    results::look(&mut form, "My script", "file-code", results::SLATE);
    Some((Choice::Script, Box::new(form)))
}

/// The text of a file chosen as a script: its bytes as text, or why they are not.
pub fn text_of_bytes(bytes: &[u8]) -> Result<String, &'static str> {
    if bytes.len() > MAX_SCRIPT_BYTES {
        return Err(TOO_LONG);
    }
    std::str::from_utf8(bytes)
        .map(str::to_string)
        .map_err(|_| NOT_TEXT)
}

/// The text of the file at `path`, read only when it is an ordinary file that is
/// not too long for a script. A folder or a pipe is refused before it is opened,
/// and what is read stops one byte over the limit, so a pipe or a file that keeps
/// growing cannot hang the window or fill its memory.
pub fn read_file(path: &Path) -> Result<String, &'static str> {
    let meta = std::fs::metadata(path).map_err(|_| NOT_READ)?;
    if !meta.is_file() {
        return Err(NOT_READ);
    }
    if meta.len() > MAX_SCRIPT_BYTES as u64 {
        return Err(TOO_LONG);
    }
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .map_err(|_| NOT_READ)?
        .take(MAX_SCRIPT_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| NOT_READ)?;
    text_of_bytes(&bytes)
}

#[cfg(test)]
#[path = "script_tests.rs"]
mod tests;
