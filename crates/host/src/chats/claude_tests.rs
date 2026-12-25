//! Claude Code's answer, made up. Nothing is run here.

use std::time::Duration;

use tokio::time::Instant;

use deck_protocol::ChatState;

use super::*;
use crate::chats::tracker::Tracker;

const P: &str = "Claude Code";

/// One read of `claude agents --json` with a session `s1` in `status`, applied at `at` seconds.
fn read_status(tracker: &mut Tracker, status: &str, start: Instant, at: u64) {
    let answer =
        format!(r#"[{{"sessionId":"s1","name":"Fix","kind":"interactive","status":"{status}"}}]"#);
    let seen = parse_agents(answer.as_bytes()).expect("a list");
    tracker.apply(P, &seen, start + Duration::from_secs(at), at * 1000);
}

fn shown(tracker: &Tracker) -> Option<ChatState> {
    tracker.views().first().map(|view| view.state)
}

#[test]
fn interactive_sessions_are_working_when_busy_and_asking_when_waiting() {
    let answer = br#"[
        {"sessionId":"s1","name":"Tidy","kind":"interactive","pid":1,"status":"busy","startedAt":1},
        {"sessionId":"s2","name":"Plan","kind":"interactive","pid":2,"status":"waiting","waitingFor":"x"},
        {"sessionId":"s3","name":"Quiet","kind":"interactive","pid":3,"status":"idle"}
    ]"#;
    let seen = parse_agents(answer).expect("a list");
    assert_eq!(seen.len(), 3);
    assert_eq!(seen[0].state, Some(ChatState::Working));
    assert_eq!(seen[1].state, Some(ChatState::NeedsYou));
    assert_eq!(
        seen[2].state,
        Some(ChatState::Done),
        "an idle interactive session is a chat that is done"
    );
}

#[test]
fn background_sessions_use_their_own_state() {
    let answer = br#"[
        {"sessionId":"b1","name":"A","kind":"background","status":"busy","state":"working"},
        {"sessionId":"b2","name":"B","kind":"background","status":"idle","state":"blocked"},
        {"sessionId":"b3","name":"C","kind":"background","state":"done"},
        {"sessionId":"b4","name":"D","kind":"background","state":"failed"},
        {"sessionId":"b5","name":"E","kind":"background","state":"stopped"},
        {"sessionId":"b6","name":"F","kind":"background","state":"something-new"}
    ]"#;
    let states: Vec<Option<ChatState>> = parse_agents(answer)
        .expect("a list")
        .into_iter()
        .map(|seen| seen.state)
        .collect();
    assert_eq!(
        states,
        [
            Some(ChatState::Working),
            Some(ChatState::NeedsYou),
            Some(ChatState::Done),
            Some(ChatState::Failed),
            Some(ChatState::Stopped),
            None,
        ]
    );
}

#[test]
fn an_answer_that_is_not_a_list_gives_nothing() {
    assert_eq!(parse_agents(b"{}"), None);
    assert_eq!(parse_agents(b"not json"), None);
    assert_eq!(parse_agents(b""), None);
}

#[test]
fn an_entry_without_an_id_or_a_name_is_left_out() {
    let answer = br#"[
        {"name":"No id","status":"busy"},
        {"sessionId":"","name":"Empty id","status":"busy"},
        {"sessionId":"s9","status":"busy"},
        {"sessionId":"s10","name":"Kept","status":"busy"},
        "text"
    ]"#;
    let seen = parse_agents(answer).expect("a list");
    assert_eq!(seen.len(), 1);
    assert_eq!(seen[0].title, "Kept");
}

#[test]
fn a_chat_that_worked_and_went_idle_is_done_after_two_seconds() {
    let start = Instant::now();
    let mut tracker = Tracker::default();
    read_status(&mut tracker, "busy", start, 0);
    assert_eq!(shown(&tracker), Some(ChatState::Working));
    read_status(&mut tracker, "idle", start, 1);
    assert_eq!(
        shown(&tracker),
        Some(ChatState::Working),
        "held for two seconds first"
    );
    read_status(&mut tracker, "idle", start, 3);
    assert_eq!(shown(&tracker), Some(ChatState::Done));
}

#[test]
fn a_waiting_chat_that_goes_idle_is_done() {
    let start = Instant::now();
    let mut tracker = Tracker::default();
    read_status(&mut tracker, "waiting", start, 0);
    assert_eq!(shown(&tracker), Some(ChatState::NeedsYou));
    read_status(&mut tracker, "idle", start, 1);
    read_status(&mut tracker, "idle", start, 3);
    assert_eq!(shown(&tracker), Some(ChatState::Done));
}

#[test]
fn an_idle_chat_at_the_first_look_is_not_shown() {
    let start = Instant::now();
    let mut tracker = Tracker::default();
    read_status(&mut tracker, "idle", start, 0);
    read_status(&mut tracker, "idle", start, 10);
    assert_eq!(shown(&tracker), None);
}

#[test]
fn an_idle_chat_that_works_again_is_working() {
    let start = Instant::now();
    let mut tracker = Tracker::default();
    read_status(&mut tracker, "busy", start, 0);
    read_status(&mut tracker, "idle", start, 1);
    read_status(&mut tracker, "idle", start, 3);
    assert_eq!(shown(&tracker), Some(ChatState::Done));
    read_status(&mut tracker, "busy", start, 4);
    assert_eq!(shown(&tracker), Some(ChatState::Working));
}

#[test]
fn a_status_that_is_not_known_stays_without_a_state() {
    let answer = br#"[{"sessionId":"s1","name":"Fix","status":"hibernating"}]"#;
    let seen = parse_agents(answer).expect("a list");
    assert_eq!(seen[0].state, None);
}
