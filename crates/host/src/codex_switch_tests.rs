use super::*;
use crate::asks::book::Answer;
use deck_protocol::Scope;
use std::time::Duration;

fn event(name: &str, session: &str, cwd: &str) -> String {
    serde_json::json!({"hook_event_name": name, "session_id": session, "cwd": cwd}).to_string()
}

fn request(session: &str) -> String {
    serde_json::json!({
        "hook_event_name": "PermissionRequest",
        "session_id": session,
        "cwd": "/work/Project One",
        "tool_name": "Bash",
        "tool_input": {"command": "ls -la", "description": "list"},
    })
    .to_string()
}

fn everything() -> crate::asks::service::Holds {
    Arc::new(|_device: &str, _scope: Scope| true)
}

#[test]
fn switching_on_listens_and_the_events_make_the_chats_then_off_ends_all() {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .expect("runtime");
    let home = tempfile::tempdir().expect("home");
    let data = tempfile::tempdir().expect("data");
    let book = CodexBook::new();
    let asks = runtime.block_on(async { AskService::start() });
    let switch = CodexSwitch::new(
        home.path().to_path_buf(),
        data.path().to_path_buf(),
        Arc::clone(&book),
        asks,
        runtime.handle().clone(),
    );
    assert_eq!(book.snapshot(), None);

    runtime
        .block_on(switch.on(PathBuf::from("/opt/DrawerDeck/deck-host")))
        .expect("on");
    assert_eq!(switch.status(), Status::On);
    assert!(data.path().join(crate::codex_hook::ADDRESS_FILE).exists());
    assert_eq!(book.snapshot(), Some(Vec::new()));

    for (name, session) in [("UserPromptSubmit", "a"), ("Stop", "b")] {
        let body = event(name, session, "/work/Project One");
        let mut output = Vec::new();
        crate::codex_hook::run_client(data.path(), &mut body.as_bytes(), &mut output);
        assert!(output.is_empty(), "no answer for {name}");
    }
    let states: Vec<_> = book
        .snapshot()
        .expect("running")
        .iter()
        .map(|c| (c.title.clone(), c.state))
        .collect();
    assert_eq!(
        states,
        vec![
            (
                "Project One".to_string(),
                Some(deck_protocol::ChatState::Working)
            ),
            (
                "Project One".to_string(),
                Some(deck_protocol::ChatState::Done)
            ),
        ]
    );

    switch.off().expect("off");
    assert_eq!(switch.status(), Status::Off);
    assert!(!data.path().join(crate::codex_hook::ADDRESS_FILE).exists());
    assert_eq!(book.snapshot(), None);
}

#[test]
fn a_permission_request_is_answered_only_by_a_listed_device_while_codex_asks_are_on() {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(3)
        .enable_all()
        .build()
        .expect("runtime");
    let home = tempfile::tempdir().expect("home");
    let data = tempfile::tempdir().expect("data");
    let book = CodexBook::new();
    let asks = runtime.block_on(async { AskService::start() });
    asks.bind_rights(everything());
    let switch = CodexSwitch::new(
        home.path().to_path_buf(),
        data.path().to_path_buf(),
        Arc::clone(&book),
        asks.clone(),
        runtime.handle().clone(),
    );
    runtime
        .block_on(switch.on(PathBuf::from("/opt/DrawerDeck/deck-host")))
        .expect("on");
    let _watch = asks.watch("phone-1");

    // Codex's asks are off: silence at once.
    let mut output = Vec::new();
    crate::codex_hook::run_client(data.path(), &mut request("s1").as_bytes(), &mut output);
    assert!(output.is_empty());

    asks.set_codex_on(true);
    let body = request("s2");
    let data_path = data.path().to_path_buf();
    let asker = std::thread::spawn(move || {
        let mut output = Vec::new();
        crate::codex_hook::run_client(&data_path, &mut body.as_bytes(), &mut output);
        output
    });
    let id = loop {
        let found = asks
            .view("phone-1")
            .into_iter()
            .find_map(|view| match view {
                crate::asks::service::OwnedView::Waiting { ask, .. } => Some(ask.id.clone()),
                _ => None,
            });
        if let Some(id) = found {
            break id;
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    asks.answer("phone-1", &id, Answer::Allow)
        .expect("answer taken");
    let output = String::from_utf8(asker.join().expect("thread")).expect("utf8");
    let working = book
        .snapshot()
        .expect("running")
        .iter()
        .any(|c| c.state == Some(deck_protocol::ChatState::Working));
    assert!(working, "an answer taken sets the chat to working");
    assert_eq!(
        output.trim_end(),
        r#"{"hookSpecificOutput":{"decision":{"behavior":"allow","message":""},"hookEventName":"PermissionRequest"}}"#
    );
    assert!(
        !asks
            .view("other-phone")
            .iter()
            .any(|v| matches!(v, crate::asks::service::OwnedView::Waiting { .. }))
    );
    switch.off().expect("off");
}
