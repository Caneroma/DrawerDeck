use super::*;
use deck_host::macros::MacroKind;
use deck_host::macros::script::MAX_SCRIPT_BYTES;

/// A script that is typed is made as a script button, named by the person.
#[test]
fn a_typed_script_is_made_as_a_script_button_that_needs_its_name() {
    let (choice, form) = made("echo hello\n").expect("a script with words is made");
    assert_eq!(choice, Choice::Script);
    assert_eq!(form.kind, MacroKind::Script);
    assert_eq!(form.script, "echo hello\n");
    assert!(crate::buttons::way::made::needs_name(choice, &form));
}

/// "Use this script" does nothing while there is no text to run.
#[test]
fn an_empty_or_blank_script_makes_nothing() {
    assert!(made("").is_none());
    assert!(made("  \n\t ").is_none());
}

/// A chosen file is read as its text: plain text is used, binary or too long is refused in words.
#[test]
fn a_file_is_read_as_its_text_or_refused_in_plain_words() {
    assert_eq!(text_of_bytes(b"echo hi\n").as_deref(), Ok("echo hi\n"));
    assert_eq!(
        text_of_bytes(&[0xFF, 0xFE, 0x00]),
        Err("This file is not text, so it cannot be a script.")
    );
    let long = vec![b'a'; MAX_SCRIPT_BYTES + 1];
    assert_eq!(
        text_of_bytes(&long),
        Err("This file is too long to be a script.")
    );
}

/// A file that is a directory, or a pipe, is refused at once: reading it would
/// hang the window or read nothing a script can use.
#[test]
fn a_folder_or_a_pipe_is_refused_without_being_read() {
    let dir = tempfile::tempdir().expect("a folder for the test");
    assert_eq!(read_file(dir.path()), Err("This file cannot be read."));
    #[cfg(unix)]
    {
        let pipe = dir.path().join("pipe");
        let made = std::process::Command::new("mkfifo")
            .arg(&pipe)
            .status()
            .expect("mkfifo runs");
        assert!(made.success(), "the test needs a pipe to try");
        assert_eq!(read_file(&pipe), Err("This file cannot be read."));
    }
}

/// A file that grows past the script limit while it is read is cut at one
/// byte over the limit, so the window never holds more than that.
#[test]
fn a_file_is_read_at_most_one_byte_over_the_script_limit() {
    let dir = tempfile::tempdir().expect("a folder for the test");
    let path = dir.path().join("long.sh");
    std::fs::write(&path, vec![b'a'; MAX_SCRIPT_BYTES * 3]).expect("write");
    assert_eq!(
        read_file(&path),
        Err("This file is too long to be a script.")
    );
    let fits = dir.path().join("fits.sh");
    std::fs::write(&fits, "echo ok\n").expect("write");
    assert_eq!(read_file(&fits).as_deref(), Ok("echo ok\n"));
}
