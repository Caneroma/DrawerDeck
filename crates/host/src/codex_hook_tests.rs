use super::*;
use crate::asks::listen::Reply;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::time::Instant;

const PROMPT: &str = "prompt-SENTINEL-41c7";
const MESSAGE: &str = "last-message-SENTINEL-93be";
const TRANSCRIPT: &str = "/home/someone/transcript-SENTINEL-0a2d.jsonl";

fn permission_event() -> String {
    json!({
        "session_id": "s-1",
        "transcript_path": TRANSCRIPT,
        "cwd": "/work/project",
        "hook_event_name": "PermissionRequest",
        "model": "model-x",
        "turn_id": "t-1",
        "tool_name": "Bash",
        "tool_input": {"command": "ls", "description": "list"},
        "permission_mode": "default",
        "prompt": PROMPT,
        "last_assistant_message": MESSAGE,
    })
    .to_string()
}

fn allow_handler(seen: Arc<Mutex<Vec<Vec<u8>>>>) -> AskFn {
    Arc::new(move |body: Vec<u8>, _closed| {
        seen.lock().expect("seen").push(body);
        let reply: Pin<Box<dyn Future<Output = Reply> + Send>> = Box::pin(async {
            Some(
                json!({"hookSpecificOutput": {
                    "hookEventName": "PermissionRequest",
                    "decision": {"behavior": "allow", "message": "", "updatedInput": {}}
                }})
                .to_string(),
            )
        });
        reply
    })
}

fn silent_handler() -> AskFn {
    Arc::new(|_body, _closed| Box::pin(async { None }))
}

#[test]
fn the_printed_answer_has_only_the_event_name_the_behaviour_and_the_message() {
    let line = printed_answer(
        json!({"hookSpecificOutput": {"hookEventName": "PermissionRequest",
            "decision": {"behavior": "deny", "message": "No.", "interrupt": true}}})
        .to_string()
        .as_bytes(),
    )
    .expect("a decision");
    assert_eq!(
        line,
        r#"{"hookSpecificOutput":{"decision":{"behavior":"deny","message":"No."},"hookEventName":"PermissionRequest"}}"#
    );
    assert!(
        printed_answer(
            br#"{"hookSpecificOutput":{"hookEventName":"Stop","decision":{"behavior":"allow"}}}"#
        )
        .is_none()
    );
    assert!(printed_answer(br#"{"hookSpecificOutput":{"hookEventName":"PermissionRequest","decision":{"behavior":"ask"}}}"#).is_none());
    assert!(printed_answer(b"not json").is_none());
}

#[test]
fn the_event_keeps_its_few_fields_and_never_the_prompt_or_the_message() {
    let (event, name) = event_fields(permission_event().as_bytes()).expect("an event");
    assert_eq!(name, "PermissionRequest");
    let text = event.to_string();
    assert!(text.contains("\"tool_input\""));
    assert!(text.contains("\"session_id\""));
    for secret in [
        PROMPT,
        MESSAGE,
        TRANSCRIPT,
        "transcript_path",
        "last_assistant_message",
    ] {
        assert!(!text.contains(secret), "{secret} must not be handed over");
    }
    assert!(event_fields(b"[1,2]").is_none());
    assert!(event_fields(br#"{"session_id":"s"}"#).is_none());
}

#[test]
fn without_a_running_app_nothing_is_printed() {
    let dir = tempfile::tempdir().expect("dir");
    let mut output = Vec::new();
    run_client(dir.path(), &mut permission_event().as_bytes(), &mut output);
    assert!(output.is_empty());
    std::fs::write(dir.path().join(ADDRESS_FILE), "not json").expect("write");
    run_client(dir.path(), &mut permission_event().as_bytes(), &mut output);
    assert!(output.is_empty());
}

#[test]
fn an_event_too_large_is_dropped_before_anything_is_sent() {
    let dir = tempfile::tempdir().expect("dir");
    let big = format!(
        "{{\"hook_event_name\":\"Stop\",\"pad\":\"{}\"}}",
        "x".repeat(MAX_EVENT)
    );
    let mut output = Vec::new();
    run_client(dir.path(), &mut big.as_bytes(), &mut output);
    assert!(output.is_empty());
}

#[test]
fn a_running_app_answers_a_permission_request_and_sees_no_prompt() {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .expect("runtime");
    let dir = tempfile::tempdir().expect("dir");
    let seen = Arc::new(Mutex::new(Vec::new()));
    let hook = runtime
        .block_on(CodexHook::start(
            dir.path(),
            allow_handler(Arc::clone(&seen)),
        ))
        .expect("hook");
    assert!(dir.path().join(ADDRESS_FILE).exists());

    let mut output = Vec::new();
    run_client(dir.path(), &mut permission_event().as_bytes(), &mut output);
    let line = String::from_utf8(output).expect("utf8");
    assert_eq!(
        line.trim_end(),
        r#"{"hookSpecificOutput":{"decision":{"behavior":"allow","message":""},"hookEventName":"PermissionRequest"}}"#
    );
    let bodies = seen.lock().expect("seen");
    assert_eq!(bodies.len(), 1);
    let received = String::from_utf8_lossy(&bodies[0]).to_string();
    assert!(!received.contains(PROMPT) && !received.contains(MESSAGE));

    drop(hook);
    assert!(
        !dir.path().join(ADDRESS_FILE).exists(),
        "the address file is removed at the end"
    );
}

#[test]
fn a_silent_app_or_a_wrong_secret_prints_nothing() {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .expect("runtime");
    let dir = tempfile::tempdir().expect("dir");
    let hook = runtime
        .block_on(CodexHook::start(dir.path(), silent_handler()))
        .expect("hook");
    let mut output = Vec::new();
    run_client(dir.path(), &mut permission_event().as_bytes(), &mut output);
    assert!(output.is_empty());

    let wrong = format!(r#"{{"port":{},"secret":"wrong-SENTINEL"}}"#, hook.port());
    std::fs::write(dir.path().join(ADDRESS_FILE), wrong).expect("write");
    run_client(dir.path(), &mut permission_event().as_bytes(), &mut output);
    assert!(output.is_empty());
}

#[test]
fn a_closed_port_or_no_address_file_ends_within_fifty_milliseconds() {
    let dir = tempfile::tempdir().expect("dir");
    let mut output = Vec::new();
    let started = Instant::now();
    run_client(dir.path(), &mut permission_event().as_bytes(), &mut output);
    assert!(
        started.elapsed() < Duration::from_millis(50),
        "no address file"
    );
    assert!(output.is_empty());

    let closed = std::net::TcpListener::bind(("127.0.0.1", 0))
        .expect("bind")
        .local_addr()
        .expect("addr")
        .port();
    std::fs::write(
        dir.path().join(ADDRESS_FILE),
        format!(r#"{{"port":{closed},"secret":"s-SENTINEL"}}"#),
    )
    .expect("write");
    let started = Instant::now();
    run_client(dir.path(), &mut permission_event().as_bytes(), &mut output);
    assert!(
        started.elapsed() < Duration::from_millis(50),
        "a closed port"
    );
    assert!(output.is_empty());
}

#[test]
fn the_tool_response_is_not_handed_over() {
    let body = json!({
        "hook_event_name": "PostToolUse",
        "session_id": "s-1",
        "tool_response": {"stdout": "tool-output-SENTINEL-6f2a"},
    })
    .to_string();
    let (event, name) = event_fields(body.as_bytes()).expect("event");
    assert_eq!(name, "PostToolUse");
    assert!(!event.to_string().contains("SENTINEL"));
}
