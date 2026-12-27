//! The asks as the PC runs them, with paired devices made up: every way out of a waiting ask
//! ends in silence, and only a device that was shown the ask and has both rights can allow it.
//! Time is paused where the ask's time matters; the clock of the list is the real one.

use std::collections::HashSet;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use deck_protocol::Scope;
use tokio::sync::oneshot;

use crate::asks::ASK_TIME_MS;
use crate::asks::book::{Answer, AnswerError, Outcome};
use crate::asks::service::{AskService, Holds, OwnedView};

fn bash(command: &str) -> Vec<u8> {
    format!(
        r#"{{"hook_event_name":"PermissionRequest","session_id":"s-1","tool_name":"Bash","cwd":"/home/u/site","tool_input":{{"command":"{command}"}}}}"#
    )
    .into_bytes()
}

/// A service whose devices hold the rights in `rights`, changeable by the test.
fn service(rights: Arc<Mutex<HashSet<(String, Scope)>>>) -> AskService {
    let service = AskService::start();
    let holds: Holds = Arc::new(move |device: &str, scope: Scope| {
        rights
            .lock()
            .expect("rights")
            .contains(&(device.to_string(), scope))
    });
    service.bind_rights(holds);
    service
}

fn both(devices: &[&str]) -> Arc<Mutex<HashSet<(String, Scope)>>> {
    let set = devices
        .iter()
        .flat_map(|d| {
            [
                (d.to_string(), Scope::ChatsRead),
                (d.to_string(), Scope::ChatsAnswer),
            ]
        })
        .collect();
    Arc::new(Mutex::new(set))
}

/// Asks in the background: the hook's wait, with the way to close its connection.
fn ask_now(
    service: &AskService,
    body: Vec<u8>,
) -> (tokio::task::JoinHandle<Option<String>>, oneshot::Sender<()>) {
    let (closed_tx, closed_rx) = oneshot::channel();
    let svc = service.clone();
    (
        tokio::spawn(async move { svc.ask(body, closed_rx).await }),
        closed_tx,
    )
}

async fn settle() {
    for _ in 0..10 {
        tokio::task::yield_now().await;
    }
}

fn waiting_ids(service: &AskService, device: &str) -> Vec<String> {
    service
        .view(device)
        .into_iter()
        .filter_map(|view| match view {
            OwnedView::Waiting { ask, .. } => Some(ask.id),
            OwnedView::Ended { .. } => None,
        })
        .collect()
}

#[tokio::test]
async fn no_device_watching_means_silence_at_once_and_nothing_is_raised() {
    let service = service(both(&["phone"]));
    let reply = service.ask(bash("ls"), oneshot::channel().1).await;
    assert_eq!(reply, None);
    assert!(service.view("phone").is_empty());
}

#[tokio::test]
async fn a_device_that_is_watching_gets_the_ask_and_its_allow_is_the_decision() {
    let service = service(both(&["phone"]));
    let _watch = service.watch("phone");
    let (task, _closed) = ask_now(&service, bash("cargo test"));
    settle().await;
    let id = waiting_ids(&service, "phone")
        .pop()
        .expect("shown to the phone");
    service
        .answer("phone", &id, Answer::Allow)
        .expect("allowed");
    let reply = task.await.expect("joined").expect("a decision");
    assert!(reply.contains(r#""behavior":"allow""#), "{reply}");
}

#[tokio::test(start_paused = true)]
async fn the_time_over_is_silence_and_the_ask_is_gone_after() {
    let service = service(both(&["phone"]));
    let _watch = service.watch("phone");
    let (task, _closed) = ask_now(&service, bash("ls"));
    settle().await;
    let id = waiting_ids(&service, "phone").pop().expect("shown");
    tokio::time::sleep(Duration::from_millis(ASK_TIME_MS + 1)).await;
    assert_eq!(task.await.expect("joined"), None, "silence, not an allow");
    assert_eq!(
        service.answer("phone", &id, Answer::Allow),
        Err(AnswerError::Gone),
        "an ask whose time is over cannot be allowed"
    );
}

#[tokio::test]
async fn a_connection_lost_in_the_middle_is_silence_as_answered_elsewhere() {
    let service = service(both(&["phone"]));
    let _watch = service.watch("phone");
    let (task, closed) = ask_now(&service, bash("ls"));
    settle().await;
    let id = waiting_ids(&service, "phone").pop().expect("shown");
    let _ = closed.send(());
    assert_eq!(task.await.expect("joined"), None);
    assert_eq!(
        service.answer("phone", &id, Answer::Allow),
        Err(AnswerError::Gone)
    );
    let shown = service.view("phone");
    assert!(
        shown.iter().any(|v| matches!(
            v,
            OwnedView::Ended {
                outcome: Outcome::Elsewhere,
                ..
            }
        )),
        "the device is told it was answered on the PC"
    );
}

#[tokio::test]
async fn leaving_the_app_is_silence_and_nothing_is_allowed_after() {
    let service = service(both(&["phone"]));
    let _watch = service.watch("phone");
    let (task, _closed) = ask_now(&service, bash("ls"));
    settle().await;
    let id = waiting_ids(&service, "phone").pop().expect("shown");
    service.close();
    assert_eq!(task.await.expect("joined"), None);
    assert_eq!(
        service.answer("phone", &id, Answer::Allow),
        Err(AnswerError::Gone)
    );
}

#[tokio::test]
async fn a_wrong_id_and_a_second_answer_find_nothing() {
    let service = service(both(&["phone"]));
    let _watch = service.watch("phone");
    let (task, _closed) = ask_now(&service, bash("ls"));
    settle().await;
    let id = waiting_ids(&service, "phone").pop().expect("shown");
    assert_eq!(
        service.answer("phone", "not-the-id", Answer::Allow),
        Err(AnswerError::Gone)
    );
    service
        .answer("phone", &id, Answer::Deny)
        .expect("first answer");
    assert_eq!(
        service.answer("phone", &id, Answer::Allow),
        Err(AnswerError::Gone)
    );
    let reply = task.await.expect("joined").expect("the deny");
    assert!(
        reply.contains(r#""behavior":"deny""#) && !reply.contains("allow"),
        "{reply}"
    );
}

#[tokio::test]
async fn a_device_whose_scope_was_taken_meanwhile_may_not_allow_and_the_ask_keeps_waiting() {
    let rights = both(&["phone", "tablet"]);
    let service = service(rights.clone());
    let _phone = service.watch("phone");
    let _tablet = service.watch("tablet");
    let (task, _closed) = ask_now(&service, bash("ls"));
    settle().await;
    let id = waiting_ids(&service, "phone").pop().expect("shown");
    rights
        .lock()
        .expect("rights")
        .retain(|(device, _)| device != "phone");
    assert_eq!(
        service.answer("phone", &id, Answer::Allow),
        Err(AnswerError::NotAllowed),
        "the phone was shown the ask, but its right is gone"
    );
    assert_eq!(
        waiting_ids(&service, "tablet"),
        [id.as_str()],
        "the ask still waits"
    );
    service
        .answer("tablet", &id, Answer::Deny)
        .expect("the tablet still has its right");
    let reply = task.await.expect("joined").expect("the deny");
    assert!(reply.contains(r#""behavior":"deny""#));
}

#[tokio::test]
async fn an_ask_is_never_shown_to_a_device_that_did_not_watch_when_it_was_raised() {
    let service = service(both(&["phone", "tablet"]));
    let _phone = service.watch("phone");
    let (task, _closed) = ask_now(&service, bash("ls"));
    settle().await;
    let id = waiting_ids(&service, "phone").pop().expect("shown");
    assert_eq!(
        service.answer("tablet", &id, Answer::Allow),
        Err(AnswerError::NotAllowed)
    );
    assert!(waiting_ids(&service, "tablet").is_empty());
    service.close();
    assert_eq!(task.await.expect("joined"), None);
}

#[tokio::test]
async fn a_malformed_request_raises_nothing_and_gives_no_decision() {
    let service = service(both(&["phone"]));
    let _watch = service.watch("phone");
    assert_eq!(
        service
            .ask(b"{not json".to_vec(), oneshot::channel().1)
            .await,
        None
    );
    assert!(service.view("phone").is_empty());
}

#[tokio::test]
async fn an_allow_is_refused_for_an_ask_that_left_something_out() {
    let service = service(both(&["phone"]));
    let _watch = service.watch("phone");
    let lines: String = (0..700).map(|n| format!("row {n}\\n")).collect();
    let body = format!(
        r#"{{"hook_event_name":"PermissionRequest","tool_name":"Write","cwd":"/home/u/site","tool_input":{{"file_path":"big.txt","content":"{lines}"}}}}"#
    )
    .into_bytes();
    let (task, _closed) = ask_now(&service, body);
    settle().await;
    let id = waiting_ids(&service, "phone").pop().expect("shown");
    assert_eq!(
        service.answer("phone", &id, Answer::Allow),
        Err(AnswerError::Invalid)
    );
    service
        .answer("phone", &id, Answer::Deny)
        .expect("a deny is always possible");
    assert!(task.await.expect("joined").expect("deny").contains("deny"));
}

#[tokio::test]
async fn the_last_five_answers_are_kept_for_the_window_and_only_in_memory() {
    let service = service(both(&["phone"]));
    let _watch = service.watch("phone");
    for _ in 0..6 {
        let (task, _closed) = ask_now(&service, bash("echo marker-text"));
        settle().await;
        let id = waiting_ids(&service, "phone").pop().expect("shown");
        service
            .answer("phone", &id, Answer::Allow)
            .expect("allowed");
        task.await.expect("joined");
    }
    let recent = service.recent();
    assert_eq!(recent.len(), 5);
    assert!(
        recent
            .iter()
            .all(|r| r.outcome == Outcome::Allowed && r.device == "phone")
    );
    assert_eq!(recent[0].first_line, "echo marker-text");
    assert!(
        recent.iter().all(|r| r.source == "Claude"),
        "each answer names the program it came from"
    );
}

#[tokio::test]
async fn a_second_ask_while_one_waits_is_one_more_matter_not_a_replacement() {
    let service = service(both(&["phone"]));
    let _watch = service.watch("phone");
    let (first, _c1) = ask_now(&service, bash("one"));
    let (second, _c2) = ask_now(&service, bash("two"));
    settle().await;
    assert_eq!(waiting_ids(&service, "phone").len(), 2);
    service.close();
    assert_eq!(first.await.expect("joined"), None);
    assert_eq!(second.await.expect("joined"), None);
}

#[tokio::test]
async fn the_answer_never_reaches_a_device_that_was_not_shown_the_list_when_it_was_raised_even_with_rights()
 {
    let service = service(both(&["phone", "watch"]));
    let _phone = service.watch("phone");
    let (task, _closed) = ask_now(&service, bash("ls"));
    settle().await;
    let id = waiting_ids(&service, "phone").pop().expect("shown");
    let _watch = service.watch("watch");
    assert_eq!(
        service.answer("watch", &id, Answer::Allow),
        Err(AnswerError::NotAllowed)
    );
    service.close();
    task.await.expect("joined");
}

#[tokio::test]
async fn the_answer_wins_when_it_comes_together_with_the_connection_closing() {
    for _ in 0..50 {
        let service = service(both(&["phone"]));
        let _watch = service.watch("phone");
        let (task, closed) = ask_now(&service, bash("ls"));
        settle().await;
        let id = waiting_ids(&service, "phone").pop().expect("shown");
        service
            .answer("phone", &id, Answer::Allow)
            .expect("allowed");
        let _ = closed.send(());
        let reply = task.await.expect("joined");
        assert!(
            reply
                .as_deref()
                .is_some_and(|r| r.contains(r#""behavior":"allow""#)),
            "the answer that was given is the decision, never silence: {reply:?}"
        );
    }
}

#[tokio::test]
async fn a_device_that_opens_its_page_while_an_ask_waits_is_shown_it_when_the_list_is_sent() {
    let rights = both(&["phone", "tablet"]);
    let service = service(rights);
    let _phone = service.watch("phone");
    let (task, _closed) = ask_now(&service, bash("ls"));
    settle().await;
    let id = waiting_ids(&service, "phone").pop().expect("shown");
    let _tablet = service.watch("tablet");
    assert!(
        waiting_ids(&service, "tablet").is_empty(),
        "not shown before its list is sent"
    );
    assert_eq!(
        service.answer("tablet", &id, Answer::Allow),
        Err(AnswerError::NotAllowed)
    );
    service.admit("tablet");
    assert_eq!(waiting_ids(&service, "tablet"), [id.as_str()]);
    service
        .answer("tablet", &id, Answer::Deny)
        .expect("now shown, it may answer");
    assert!(task.await.expect("joined").is_some());
}

#[tokio::test]
async fn the_title_is_the_chat_the_request_names_when_the_service_knows_it() {
    let service = service(both(&["phone"]));
    service.bind_titles(Arc::new(|session: &str| {
        (session == "s-1").then(|| "Plan the trip".to_string())
    }));
    let _watch = service.watch("phone");
    let (task, _closed) = ask_now(&service, bash("ls"));
    settle().await;
    let shown = service
        .view("phone")
        .into_iter()
        .find_map(|view| match view {
            OwnedView::Waiting { ask, .. } => Some(ask.title),
            OwnedView::Ended { .. } => None,
        })
        .expect("shown");
    assert_eq!(shown, "Plan the trip");
    service.close();
    task.await.expect("joined");
}

#[tokio::test]
async fn a_request_for_a_chat_the_service_does_not_know_has_no_title() {
    let service = service(both(&["phone"]));
    service.bind_titles(Arc::new(|_: &str| None));
    let _watch = service.watch("phone");
    let (task, _closed) = ask_now(&service, bash("ls"));
    settle().await;
    let title = match service.view("phone").pop() {
        Some(OwnedView::Waiting { ask, .. }) => ask.title,
        _ => panic!("shown"),
    };
    assert_eq!(title, "");
    service.close();
    task.await.expect("joined");
}

#[tokio::test]
async fn a_device_whose_right_is_taken_is_no_longer_shown_the_waiting_ask() {
    let rights = both(&["phone", "tablet"]);
    let service = service(rights.clone());
    let _phone = service.watch("phone");
    let _tablet = service.watch("tablet");
    let (_task, _closed) = ask_now(&service, bash("ls"));
    settle().await;
    assert_eq!(waiting_ids(&service, "phone").len(), 1);
    rights
        .lock()
        .expect("rights")
        .retain(|(device, _)| device != "phone");
    assert!(
        waiting_ids(&service, "phone").is_empty(),
        "its list no longer holds the ask"
    );
    assert_eq!(
        waiting_ids(&service, "tablet").len(),
        1,
        "the tablet still does"
    );
}

#[tokio::test]
async fn an_ask_ends_at_once_in_silence_when_no_device_left_can_answer_it() {
    let rights = both(&["phone"]);
    let service = service(rights.clone());
    let _phone = service.watch("phone");
    let (task, _closed) = ask_now(&service, bash("ls"));
    settle().await;
    assert_eq!(waiting_ids(&service, "phone").len(), 1);
    rights.lock().expect("rights").clear();
    service.expire();
    let reply = tokio::time::timeout(Duration::from_secs(2), task)
        .await
        .expect("ended at once, not after the time of the ask")
        .expect("joined");
    assert_eq!(reply, None, "silence");
}

#[tokio::test(start_paused = true)]
async fn an_ask_ends_in_silence_three_seconds_after_the_last_watching_device_closes_its_page() {
    let service = service(both(&["phone"]));
    let watch = service.watch("phone");
    let (task, _closed) = ask_now(&service, bash("ls"));
    settle().await;
    drop(watch);
    tokio::time::sleep(Duration::from_secs(2)).await;
    service.expire();
    assert!(
        !task.is_finished(),
        "two seconds without a page are not yet three"
    );
    tokio::time::sleep(Duration::from_millis(1100)).await;
    service.expire();
    settle().await;
    assert!(task.is_finished(), "ended once the three seconds are over");
    assert_eq!(task.await.expect("joined"), None, "silence");
}

#[tokio::test(start_paused = true)]
async fn a_page_that_reloads_within_three_seconds_gets_the_ask_back_and_it_waits_on() {
    let service = service(both(&["phone"]));
    let watch = service.watch("phone");
    let (task, _closed) = ask_now(&service, bash("ls"));
    settle().await;
    let id = waiting_ids(&service, "phone").pop().expect("shown");
    drop(watch);
    tokio::time::sleep(Duration::from_secs(2)).await;
    let _again = service.watch("phone");
    tokio::time::sleep(Duration::from_secs(5)).await;
    service.expire();
    assert!(!task.is_finished(), "the page came back in time");
    assert_eq!(waiting_ids(&service, "phone"), [id.as_str()]);
    service
        .answer("phone", &id, Answer::Deny)
        .expect("answered");
    assert!(task.await.expect("joined").is_some());
}

fn request_with(tool: &str, tool_input: &str) -> Vec<u8> {
    format!(
        r#"{{"hook_event_name":"PermissionRequest","session_id":"s-1","tool_name":"{tool}","cwd":"/home/u/site","tool_input":{tool_input}}}"#
    )
    .into_bytes()
}

#[tokio::test]
async fn a_command_in_the_tool_form_is_listed_by_its_command_not_by_its_tool_name() {
    let service = service(both(&["phone"]));
    let _watch = service.watch("phone");
    let body = request_with(
        "Bash",
        r#"{"command":"cargo test --workspace","timeout":600000}"#,
    );
    let (task, _closed) = ask_now(&service, body);
    settle().await;
    let id = waiting_ids(&service, "phone").pop().expect("shown");
    service
        .answer("phone", &id, Answer::Allow)
        .expect("allowed");
    task.await.expect("joined");
    assert_eq!(service.recent()[0].first_line, "cargo test --workspace");
}

#[tokio::test]
async fn another_tool_is_listed_by_its_name_and_the_first_line_of_its_input() {
    let service = service(both(&["phone"]));
    let _watch = service.watch("phone");
    let body = request_with("WebFetch", r#"{"url":"https://example.invalid/a\nmore"}"#);
    let (task, _closed) = ask_now(&service, body);
    settle().await;
    let id = waiting_ids(&service, "phone").pop().expect("shown");
    service
        .answer("phone", &id, Answer::Allow)
        .expect("allowed");
    task.await.expect("joined");
    assert_eq!(
        service.recent()[0].first_line,
        "WebFetch: url: https://example.invalid/a"
    );
}

#[tokio::test]
async fn a_question_is_listed_with_its_answer_and_one_own_text_is_cut_to_one_line() {
    use crate::asks::book::Picked;
    let service = service(both(&["phone"]));
    let _watch = service.watch("phone");
    let body = request_with(
        "AskUserQuestion",
        r#"{"questions":[{"question":"Which color for the button?","header":"Color","multiSelect":false,"options":[{"label":"Red","description":"warm"},{"label":"Green","description":"cool"}]}]}"#,
    );
    let (task, _closed) = ask_now(&service, body);
    settle().await;
    let id = waiting_ids(&service, "phone").pop().expect("shown");
    service
        .answer(
            "phone",
            &id,
            Answer::Questions(vec![Picked {
                chosen: vec![1],
                own_text: String::new(),
            }]),
        )
        .expect("answered");
    task.await.expect("joined");
    assert_eq!(
        service.recent()[0].first_line,
        "Which color for the button? Green"
    );
}

#[tokio::test]
async fn a_question_answered_in_its_own_words_is_listed_with_those_words() {
    use crate::asks::book::Picked;
    let service = service(both(&["phone"]));
    let _watch = service.watch("phone");
    let body = request_with(
        "AskUserQuestion",
        r#"{"questions":[{"question":"Why?","header":"Why","multiSelect":false,"options":[{"label":"A","description":"a"},{"label":"B","description":"b"}]}]}"#,
    );
    let (task, _closed) = ask_now(&service, body);
    settle().await;
    let id = waiting_ids(&service, "phone").pop().expect("shown");
    service
        .answer(
            "phone",
            &id,
            Answer::Questions(vec![Picked {
                chosen: vec![],
                own_text: "Because\nit is late".to_string(),
            }]),
        )
        .expect("answered");
    task.await.expect("joined");
    assert_eq!(service.recent()[0].first_line, "Why? Because");
}
