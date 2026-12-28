use super::*;
use serde_json::json;

fn event(name: &str, session: &str, cwd: Option<&str>) -> HookEvent {
    serde_json::from_value(json!({
        "hook_event_name": name,
        "session_id": session,
        "cwd": cwd,
    }))
    .expect("event")
}

#[test]
fn nothing_is_shown_before_the_hook_runs_and_events_change_nothing_then() {
    let book = CodexBook::new();
    book.record(&event("Stop", "a", Some("/w/p")));
    assert_eq!(book.snapshot(), None);
    book.started();
    assert_eq!(book.snapshot(), Some(Vec::new()));
    assert!(!book.heard());
    book.record(&event("Stop", "a", Some("/work/Good Folder")));
    assert!(book.heard());
    let chats = book.snapshot().expect("running");
    assert_eq!(chats[0].title, "Good Folder");
    book.stopped();
    assert_eq!(book.snapshot(), None);
}

#[test]
fn each_event_sets_the_state_the_paper_names_and_session_end_removes_the_chat() {
    let book = CodexBook::new();
    book.started();
    let states = [
        ("SessionStart", None),
        ("UserPromptSubmit", Some(ChatState::Working)),
        ("PermissionRequest", Some(ChatState::NeedsYou)),
        ("Stop", Some(ChatState::Done)),
        ("Interrupt", Some(ChatState::Stopped)),
    ];
    for (name, state) in states {
        book.record(&event(name, "s", Some("/w/p")));
        let chats = book.snapshot().expect("running");
        assert_eq!(chats.len(), 1, "{name}");
        assert_eq!(chats[0].state, state, "{name}");
    }
    book.record(&event("SessionEnd", "s", None));
    assert_eq!(book.snapshot(), Some(Vec::new()));
}

#[test]
fn a_chat_without_a_folder_gets_the_program_name_and_unknown_events_change_nothing() {
    let book = CodexBook::new();
    book.started();
    book.record(&event("Surprise", "x", Some("/w/p")));
    assert_eq!(book.snapshot(), Some(Vec::new()));
    book.record(&event("UserPromptSubmit", "y", None));
    let chats = book.snapshot().expect("running");
    assert_eq!(chats[0].title, "Codex");
    assert_eq!(chats[0].state, Some(ChatState::Working));
}

#[test]
fn a_tool_that_ran_or_an_answer_taken_sets_the_chat_to_working() {
    let book = CodexBook::new();
    book.started();
    book.record(&event("PermissionRequest", "p", Some("/w/p")));
    assert_eq!(
        book.snapshot().expect("running")[0].state,
        Some(ChatState::NeedsYou)
    );
    book.record(&event("PostToolUse", "p", Some("/w/p")));
    assert_eq!(
        book.snapshot().expect("running")[0].state,
        Some(ChatState::Working)
    );
    book.record(&event("PermissionRequest", "p", Some("/w/p")));
    book.answered(&event("PermissionRequest", "p", Some("/w/p")));
    assert_eq!(
        book.snapshot().expect("running")[0].state,
        Some(ChatState::Working)
    );
}
