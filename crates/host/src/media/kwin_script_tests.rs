use super::*;

const WORD: &str = "0123456789abcdef0123456789abcdef";
const DEST: &str = ":1.42";
const WINDOW: &str = "{3f2a9c10-0b7e-4d2a-9f11-aaaabbbbcccc}";
const OTHER: &str = "{00000000-0000-4000-8000-000000000001}";
const KWIN: &str = ":1.7";

fn window_of(id: &str, pid: u32, minimized: bool) -> KWinWindow {
    KWinWindow {
        id: id.to_string(),
        pid,
        minimized,
    }
}

#[test]
fn only_braced_hex_ids_and_unique_names_are_taken_as_ids() {
    assert!(valid_internal_id(WINDOW));
    for bad in [
        "",
        "{}",
        "3f2a9c10-0b7e",
        "{3f2a9c10",
        "{3f2a'9c10}",
        "{3f2a\"}",
        "{ab cd}",
        "{x}",
        "{3f2a9c10}\n",
    ] {
        assert!(!valid_internal_id(bad), "{bad:?}");
    }
    assert!(valid_unique_name(DEST));
    for bad in [":", "1.42", ":1.42\"", ":1.a", "org.example.Name"] {
        assert!(!valid_unique_name(bad), "{bad:?}");
    }
}

#[test]
fn a_new_word_is_32_hex_digits_and_differs_each_time() {
    let first = new_word();
    let second = new_word();
    assert!(valid_word(&first));
    assert_ne!(first, second);
}

#[test]
fn the_front_script_holds_only_our_word_and_our_connection() {
    let text = front_script(WORD, DEST).expect("a script");
    assert!(text.contains(&format!("\"{WORD}\"")));
    assert!(text.contains(&format!("\"{DEST}\"")));
    assert!(text.contains("\"Front\""));
    assert!(!text.contains("@"), "every placeholder is filled: {text}");
    assert!(!text.contains("Trial"), "no name of an earlier trial");
}

#[test]
fn a_word_or_a_connection_name_that_is_not_in_our_form_makes_no_script() {
    assert!(front_script("abc", DEST).is_none());
    assert!(front_script(&format!("{WORD}\"); evil(\""), DEST).is_none());
    assert!(front_script(WORD, ":1.42\"); evil(\"").is_none());
    assert!(stack_script("", DEST).is_none());
}

#[test]
fn the_stack_script_asks_under_the_same_word() {
    let text = stack_script(WORD, DEST).expect("a script");
    assert!(text.contains(&format!("\"{WORD}\"")));
    assert!(text.contains("\"Stack\""));
    assert!(!text.contains('@'));
}

#[test]
fn the_back_script_names_only_checked_window_ids() {
    let text = back_script(WINDOW, OTHER, false).expect("a script");
    assert!(text.contains(&format!("\"{WINDOW}\"")));
    assert!(text.contains(&format!("\"{OTHER}\"")));
    assert!(!text.contains("minimized = true"), "not minimised: {text}");
    let minimised = back_script(WINDOW, OTHER, true).expect("a script");
    assert!(minimised.contains("minimized = true"));
    assert!(
        back_script("", OTHER, false).is_some(),
        "nothing to bring back"
    );
    assert!(back_script("\"); evil(\"", OTHER, false).is_none());
    assert!(back_script(WINDOW, "x", false).is_none());
}

#[test]
fn the_front_answer_is_read_only_in_its_form() {
    assert_eq!(
        parse_front("", "0", "false"),
        Some(None),
        "no window in front"
    );
    assert_eq!(
        parse_front(WINDOW, "42", "true"),
        Some(Some(window_of(WINDOW, 42, true)))
    );
    assert_eq!(parse_front("", "42", "false"), None);
    assert_eq!(parse_front(WINDOW, "nope", "false"), None);
    assert_eq!(
        parse_front(WINDOW, "0", "false"),
        None,
        "a window has a process"
    );
    assert_eq!(parse_front(WINDOW, "42", "yes"), None);
    assert_eq!(parse_front("{bad id}", "42", "false"), None);
}

#[test]
fn the_stacking_answer_lists_each_window_bottom_first() {
    assert_eq!(parse_stack(""), Some(Vec::new()));
    assert_eq!(
        parse_stack(&format!("{OTHER} 7 false,{WINDOW} 42 true")),
        Some(vec![
            window_of(OTHER, 7, false),
            window_of(WINDOW, 42, true)
        ])
    );
    assert_eq!(parse_stack(&format!("{WINDOW} 42")), None);
    assert_eq!(parse_stack(&format!("{WINDOW} 42 false extra")), None);
    assert_eq!(parse_stack(&format!("{WINDOW} 42 false,bad")), None);
}

#[test]
fn an_answer_from_kwin_for_its_question_is_taken_once() {
    let answers = Answers::default();
    let mut answer = answers.expect(WORD, Question::Front, KWIN);
    let reply = Reply::Front(Some(window_of(WINDOW, 42, false)));
    assert!(answers.deliver(KWIN, WORD, reply.clone()));
    assert_eq!(answer.try_recv().ok(), Some(reply.clone()));
    assert!(
        !answers.deliver(KWIN, WORD, reply),
        "a second answer for the same question is dropped"
    );
}

#[test]
fn an_answer_that_is_not_from_kwin_is_dropped_and_the_question_still_waits() {
    let answers = Answers::default();
    let mut answer = answers.expect(WORD, Question::Front, KWIN);
    let reply = Reply::Front(None);
    assert!(!answers.deliver(":1.99", WORD, reply.clone()));
    assert!(
        !answers.deliver("", WORD, reply.clone()),
        "no sender is not KWin"
    );
    assert!(answer.try_recv().is_err());
    assert!(answers.deliver(KWIN, WORD, reply.clone()));
    assert_eq!(answer.try_recv().ok(), Some(reply));
}

#[test]
fn an_answer_for_another_question_is_dropped() {
    let answers = Answers::default();
    let mut answer = answers.expect(WORD, Question::Front, KWIN);
    assert!(!answers.deliver(KWIN, "ffffffffffffffffffffffffffffffff", Reply::Front(None)));
    assert!(
        !answers.deliver(KWIN, WORD, Reply::Stack(Vec::new())),
        "a list is not a front"
    );
    assert!(answer.try_recv().is_err());
}

#[test]
fn a_question_that_is_no_longer_waited_for_takes_no_answer() {
    let answers = Answers::default();
    let _answer = answers.expect(WORD, Question::Stack, KWIN);
    answers.forget(WORD);
    assert!(!answers.deliver(KWIN, WORD, Reply::Stack(Vec::new())));
}

#[cfg(unix)]
#[test]
fn the_script_file_is_owner_only_and_gone_once_it_is_dropped() {
    use std::os::unix::fs::PermissionsExt;
    let path = std::env::temp_dir().join(format!("drawerdeck-kwin-test-{}.js", new_word()));
    let file = crate::macros::script::ScriptFile::create(path.clone(), "// text").expect("written");
    let mode = std::fs::metadata(&path)
        .expect("exists")
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o600);
    drop(file);
    assert!(!path.exists(), "removed when the question ends");
}

#[test]
fn the_lasting_script_tells_the_pid_and_a_flag_and_nothing_else() {
    let text = follow_script(WORD, DEST).expect("a script");
    assert!(text.contains(WORD) && text.contains(DEST) && text.contains(ANSWER_PATH));
    assert!(text.contains("\"Follow\"") && text.contains("windowActivated.connect(tell)"));
    assert!(!text.contains("caption") && !text.contains("@"));
    assert!(follow_script("not-a-word", DEST).is_none());
    assert!(follow_script(WORD, "bad name").is_none());
}

#[test]
fn a_follow_answer_is_a_pid_with_a_window_or_none_without() {
    assert_eq!(parse_follow("123", "1"), Some(Some(123)));
    assert_eq!(parse_follow("0", "0"), Some(None));
    assert_eq!(parse_follow("0", "1"), None);
    assert_eq!(parse_follow("x", "1"), None);
    assert_eq!(parse_follow("5", "yes"), None);
}

#[test]
fn a_follow_answer_is_taken_only_from_kwin_and_for_its_word() {
    let answers = Answers::default();
    let rx = answers.expect_follow(WORD, KWIN);
    assert!(!answers.deliver_follow(":9", WORD, Some(5)));
    assert!(!answers.deliver_follow(KWIN, OTHER_WORD, Some(5)));
    assert!(rx.borrow().is_none());
    assert!(answers.deliver_follow(KWIN, WORD, Some(5)));
    assert_eq!(*rx.borrow(), Some(Some(5)));
    answers.forget_follow(WORD);
    assert!(!answers.deliver_follow(KWIN, WORD, None));
}

const OTHER_WORD: &str = "ffffffffffffffffffffffffffffffff";
