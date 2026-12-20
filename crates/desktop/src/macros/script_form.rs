//! Script kind helpers for the macro editor: the interpreter dropdown with what
//! this PC has, the note for a saved script whose interpreter is missing, and
//! the byte counter under the script text. Pure logic; the editor draws these.

use deck_host::macros::script::{INTERPRETERS, Interpreter, MAX_SCRIPT_BYTES};

/// Reason shown beside an interpreter this PC does not have.
pub const NOT_FOUND_REASON: &str = "Not found on this PC";

/// One row of the interpreter dropdown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InterpreterChoice {
    pub interpreter: Interpreter,
    pub name: &'static str,
    pub found: bool,
    /// Why the row is disabled, or `None` when it can be picked.
    pub reason: Option<&'static str>,
}

/// The name a person reads for an interpreter.
pub fn interpreter_name(interpreter: Interpreter) -> &'static str {
    match interpreter {
        Interpreter::Sh => "sh",
        Interpreter::Bash => "bash",
        Interpreter::Python => "Python",
        Interpreter::Powershell => "PowerShell",
        Interpreter::Cmd => "cmd",
        Interpreter::Autohotkey => "AutoHotkey",
    }
}

/// Whether `available` lists `interpreter` as found.
fn is_found(interpreter: Interpreter, available: &[(Interpreter, bool)]) -> bool {
    available
        .iter()
        .any(|(candidate, found)| *candidate == interpreter && *found)
}

/// The dropdown rows in host order. `available` is what `available_interpreters`
/// reports; an interpreter missing from it counts as not found.
pub fn interpreter_choices(available: &[(Interpreter, bool)]) -> Vec<InterpreterChoice> {
    INTERPRETERS
        .into_iter()
        .map(|interpreter| {
            let found = is_found(interpreter, available);
            InterpreterChoice {
                interpreter,
                name: interpreter_name(interpreter),
                found,
                reason: (!found).then_some(NOT_FOUND_REASON),
            }
        })
        .collect()
}

/// A note for a saved script whose interpreter this PC does not have. `None`
/// when there is no interpreter yet or the interpreter is found.
pub fn interpreter_note(
    interpreter: Option<Interpreter>,
    available: &[(Interpreter, bool)],
) -> Option<String> {
    let interpreter = interpreter?;
    if is_found(interpreter, available) {
        return None;
    }
    Some(format!(
        "{} is not on this PC. This button will fail when it runs here.",
        interpreter_name(interpreter)
    ))
}

/// The counter under the script text, such as "12 of 16384 bytes".
pub fn size_text(script: &str) -> String {
    format!("{} of {MAX_SCRIPT_BYTES} bytes", script.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choices_follow_host_order_and_mark_missing_interpreters() {
        let available = [(Interpreter::Sh, true), (Interpreter::Python, false)];
        let choices = interpreter_choices(&available);
        let order: Vec<Interpreter> = choices.iter().map(|choice| choice.interpreter).collect();
        assert_eq!(order, INTERPRETERS);

        let sh = &choices[0];
        assert_eq!(sh.name, "sh");
        assert!(sh.found);
        assert_eq!(sh.reason, None);

        let python = choices
            .iter()
            .find(|choice| choice.interpreter == Interpreter::Python)
            .expect("python row");
        assert_eq!(python.name, "Python");
        assert!(!python.found);
        assert_eq!(python.reason, Some(NOT_FOUND_REASON));

        // Cmd is not in the list at all, so it counts as not found.
        let cmd = choices
            .iter()
            .find(|choice| choice.interpreter == Interpreter::Cmd)
            .expect("cmd row");
        assert!(!cmd.found);
    }

    #[test]
    fn interpreter_names_are_the_ones_people_read() {
        assert_eq!(interpreter_name(Interpreter::Powershell), "PowerShell");
        assert_eq!(interpreter_name(Interpreter::Autohotkey), "AutoHotkey");
        assert_eq!(interpreter_name(Interpreter::Bash), "bash");
    }

    #[test]
    fn note_appears_only_for_a_saved_interpreter_that_is_missing() {
        let available = [(Interpreter::Sh, true), (Interpreter::Powershell, false)];
        assert_eq!(interpreter_note(None, &available), None);
        assert_eq!(interpreter_note(Some(Interpreter::Sh), &available), None);
        let note = interpreter_note(Some(Interpreter::Powershell), &available)
            .expect("missing interpreter has a note");
        assert!(note.starts_with("PowerShell is not on this PC"), "{note}");
        assert!(!note.contains('!') && !note.contains('—'));
    }

    #[test]
    fn size_counts_bytes_against_the_host_limit() {
        assert_eq!(size_text(""), "0 of 16384 bytes");
        assert_eq!(size_text("é"), "2 of 16384 bytes");
        assert_eq!(size_text("echo hi\n"), "8 of 16384 bytes");
    }
}
