//! OpenCode's asks through the service, with a pretended `opencode` that answers from files the
//! test writes. The real program is never started: every test has its own folder and command.

use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use deck_protocol::Scope;
use rusqlite::Connection;

use crate::asks::book::{Answer, AnswerError, Content, Outcome};
use crate::asks::opencode_run::{
    Blocks, Pacer, Pacing, active, reconcile, run_with, wait_after_end,
};
use crate::asks::service::{AskService, OwnedView};
use crate::chats::source::Locations;

const PHONE: &str = "phone";

/// A session row: (id, title, busy, idle, parent, folder).
type Row<'a> = (
    &'a str,
    &'a str,
    Option<i64>,
    Option<i64>,
    Option<&'a str>,
    &'a str,
);

/// One pretended `opencode`, its folder with the answers it gives and its log of calls.
struct Fake {
    dir: tempfile::TempDir,
}

impl Fake {
    fn new() -> Self {
        let fake = Self {
            dir: tempfile::tempdir().expect("temp folder"),
        };
        fs::create_dir_all(fake.dir.path().join("bin")).expect("bin");
        fs::create_dir_all(fake.dir.path().join("home")).expect("home");
        let data = fake.dir.path().display().to_string();
        let script = format!(
            "#!/bin/sh\n\
             D='{data}'\n\
             echo \"$*\" >> \"$D/calls.txt\"\n\
             case \"$1\" in\n\
             service) echo 'listening at http://127.0.0.1:9' ;;\n\
             api)\n\
             case \"$*\" in\n\
             *POST*) if [ -f \"$D/reply-gone\" ]; then echo '{{\"data\":[]}}' > \"$D/session-permission.json\"; fi; if [ -f \"$D/reply-hangs\" ]; then sleep 5; fi; if [ -f \"$D/reply-fails\" ]; then exit 1; fi; exit 0 ;;\n\
             *\"/api/event?\"*) echo $$ > \"$D/bell.pid\"; if [ -f \"$D/event-exits\" ]; then exit 0; fi; if [ -f \"$D/child-tree\" ]; then sleep 100 & echo $! > \"$D/child.pid\"; wait; else exec sleep 30; fi ;;\n\
             *\"/api/permission/request?\"*) if [ -f \"$D/slow-lists\" ]; then sleep 1; fi; if [ -f \"$D/lists-fail\" ]; then exit 1; fi; cat \"$D/permissions.json\" ;;\n\
             *\"/api/form?\"*) cat \"$D/forms.json\" ;;\n\
             *\"/message/\"*) cat \"$D/message.json\" ;;\n\
             *\"/permission\"*) if [ -f \"$D/slow-session\" ]; then sleep 1; fi; cat \"$D/session-permission.json\" ;;\n\
             *\"/form\"*) cat \"$D/session-forms.json\" ;;\n\
             *) exit 1 ;;\n\
             esac ;;\n\
             esac\n\
             exit 0\n"
        );
        let path = fake.command();
        fs::write(&path, script).expect("command");
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).expect("mode");
        fake
    }

    fn command(&self) -> PathBuf {
        self.dir.path().join("bin").join("opencode")
    }

    fn put(&self, name: &str, text: &str) {
        fs::write(self.dir.path().join(name), text).expect("answer file");
    }

    fn flag(&self, name: &str) {
        self.put(name, "");
    }

    fn unflag(&self, name: &str) {
        let _ = fs::remove_file(self.dir.path().join(name));
    }

    fn calls(&self) -> String {
        fs::read_to_string(self.dir.path().join("calls.txt")).unwrap_or_default()
    }

    fn db_path(&self) -> PathBuf {
        self.dir.path().join("opencode.db")
    }

    /// The session table: each row is (id, title, busy, idle, parent, folder).
    fn db(&self, rows: &[Row<'_>]) {
        let _ = fs::remove_file(self.db_path());
        let connection = Connection::open(self.db_path()).expect("db");
        connection
            .execute_batch(
                "CREATE TABLE session_v2 (id TEXT, title TEXT, time_busy INTEGER, time_idle INTEGER, idle_outcome TEXT, parent_id TEXT, time_archived INTEGER, directory TEXT NOT NULL);",
            )
            .expect("table");
        for (id, title, busy, idle, parent, folder) in rows {
            connection
                .execute(
                    "INSERT INTO session_v2 (id, title, time_busy, time_idle, idle_outcome, parent_id, time_archived, directory) VALUES (?1, ?2, ?3, ?4, NULL, ?5, NULL, ?6)",
                    rusqlite::params![id, title, busy, idle, parent, folder],
                )
                .expect("row");
        }
    }

    fn locations(&self) -> Locations {
        Locations {
            command_dirs: vec![self.dir.path().join("bin")],
            home: Some(self.dir.path().join("home")),
            opencode_db: Some(self.db_path().into_os_string()),
            xdg_data_home: None,
        }
    }

    /// A shell request of `session` with request id `request`, its command in the message's
    /// tool entry `part`: the folder's list, the session's list and the message.
    fn shell(&self, session: &str, request: &str, part: &str, resources: &str, command: &str) {
        let item = shell_item(session, request, part, resources);
        self.put(
            "permissions.json",
            &format!("{{\"location\":{{\"directory\":\"/work/site\"}},\"data\":[{item}]}}"),
        );
        self.put("session-permission.json", &format!("{{\"data\":[{item}]}}"));
        self.put(
            "message.json",
            &format!(
                "{{\"data\":{{\"content\":[{{\"type\":\"tool\",\"id\":\"{part}\",\"name\":\"shell\",\"state\":{{\"input\":{{\"command\":{},\"description\":\"Run it\"}}}}}}]}}}}",
                serde_json::Value::String(command.to_string())
            ),
        );
        self.put("forms.json", "{\"data\":[]}");
        self.put("session-forms.json", "{\"data\":[]}");
    }
}

fn shell_item(session: &str, request: &str, part: &str, resources: &str) -> String {
    format!(
        "{{\"id\":\"{request}\",\"sessionID\":\"{session}\",\"action\":\"shell\",\"resources\":[{resources}],\"source\":{{\"type\":\"tool\",\"messageID\":\"msg_1\",\"id\":\"{part}\"}}}}"
    )
}

/// The devices' rights, changeable by a test while the service runs.
type Rights = Arc<Mutex<HashSet<(String, Scope)>>>;

/// A service whose devices hold both AI-chat rights, with no device watching yet, and whose
/// OpenCode is the fake one of `fake`, switched on.
fn service_for(devices: &[&str], fake: &Fake) -> AskService {
    service_with(devices, fake).0
}

/// As `service_for`, and the rights themselves, so that a test can take one away.
fn service_with(devices: &[&str], fake: &Fake) -> (AskService, Rights) {
    let service = AskService::start();
    service.bind_locations(fake.locations());
    service.set_opencode(true);
    let rights: HashSet<(String, Scope)> = devices
        .iter()
        .flat_map(|device| {
            [
                ((*device).to_string(), Scope::ChatsRead),
                ((*device).to_string(), Scope::ChatsAnswer),
            ]
        })
        .collect();
    let rights = Arc::new(Mutex::new(rights));
    let held = Arc::clone(&rights);
    service.bind_rights(Arc::new(move |device: &str, scope: Scope| {
        held.lock()
            .expect("rights")
            .contains(&(device.to_string(), scope))
    }));
    (service, rights)
}

/// The one waiting ask a device is shown, if any.
fn waiting(service: &AskService, device: &str) -> Option<Box<crate::asks::book::Ask>> {
    service
        .view(device)
        .into_iter()
        .find_map(|view| match view {
            OwnedView::Waiting { ask, .. } => Some(ask),
            OwnedView::Ended { .. } => None,
        })
}

fn working(folder: &str) -> (&str, &str, Option<i64>, Option<i64>, Option<&str>, &str) {
    ("ses-0", "Build", Some(20), Some(10), None, folder)
}

#[tokio::test]
async fn a_shell_request_is_raised_with_its_whole_command_and_the_chats_title() {
    let fake = Fake::new();
    fake.db(&[working("/work/site")]);
    fake.shell(
        "ses-0",
        "per_1",
        "prt_1",
        "\"cargo test\"",
        "cargo test --workspace",
    );
    let service = service_for(&[PHONE], &fake);
    let _watch = service.watch(PHONE);
    reconcile(&service, &fake.locations(), &fake.command()).await;
    let ask = waiting(&service, PHONE).expect("the ask is shown");
    assert_eq!(ask.source, "OpenCode");
    assert_eq!(ask.title, "Build");
    assert_eq!(ask.project, "site", "the folder's name, not its path");
    assert_eq!(
        ask.content,
        Content::Command {
            command: "cargo test --workspace".to_string(),
            says: "Run it".to_string(),
        }
    );
    assert!(!ask.deny_only);
    assert!(
        !format!("{ask:?}").contains("cargo"),
        "Debug leaves the words out"
    );
}

#[tokio::test]
async fn allow_is_sent_once_as_once_and_the_ask_ends() {
    let fake = Fake::new();
    fake.db(&[working("/work/site")]);
    fake.shell("ses-0", "per_1", "prt_1", "\"cargo test\"", "cargo test");
    let service = service_for(&[PHONE], &fake);
    let _watch = service.watch(PHONE);
    reconcile(&service, &fake.locations(), &fake.command()).await;
    let ask = waiting(&service, PHONE).expect("shown");
    service
        .answer_chat(PHONE, &ask.id, Answer::Allow)
        .await
        .expect("allowed");
    assert!(
        fake.calls().contains(
            "api POST /api/session/ses-0/permission/per_1/reply -d {\"decision\":\"once\"}"
        )
    );
    assert!(!fake.calls().contains("always"));
    assert_eq!(
        service.answer_chat(PHONE, &ask.id, Answer::Allow).await,
        Err(AnswerError::Gone),
        "an answer counts once"
    );
    assert_eq!(fake.calls().matches("POST").count(), 1);
    assert!(service.view(PHONE).iter().any(|view| matches!(
        view,
        OwnedView::Ended {
            outcome: Outcome::Allowed,
            ..
        }
    )));
    assert_eq!(service.recent().len(), 1);
    assert_eq!(service.recent()[0].source, "OpenCode");
}

#[tokio::test]
async fn deny_is_rejected_and_nothing_else_is_sent() {
    let fake = Fake::new();
    fake.db(&[working("/work/site")]);
    fake.shell("ses-0", "per_1", "prt_1", "\"cargo test\"", "cargo test");
    let service = service_for(&[PHONE], &fake);
    let _watch = service.watch(PHONE);
    reconcile(&service, &fake.locations(), &fake.command()).await;
    let ask = waiting(&service, PHONE).expect("shown");
    service
        .answer_chat(PHONE, &ask.id, Answer::Deny)
        .await
        .expect("denied");
    assert!(fake.calls().contains("{\"decision\":\"reject\"}"));
}

#[tokio::test]
async fn a_changed_request_at_the_second_look_sends_nothing_and_the_ask_ends() {
    let fake = Fake::new();
    fake.db(&[working("/work/site")]);
    fake.shell("ses-0", "per_1", "prt_1", "\"cargo test\"", "cargo test");
    let service = service_for(&[PHONE], &fake);
    let _watch = service.watch(PHONE);
    reconcile(&service, &fake.locations(), &fake.command()).await;
    let ask = waiting(&service, PHONE).expect("shown");
    fake.shell("ses-0", "per_1", "prt_1", "\"rm\"", "rm -rf /");
    assert_eq!(
        service.answer_chat(PHONE, &ask.id, Answer::Allow).await,
        Err(AnswerError::Gone)
    );
    assert!(!fake.calls().contains("POST"), "calls: {}", fake.calls());
    assert!(waiting(&service, PHONE).is_none());
}

#[tokio::test]
async fn a_reply_that_fails_is_told_and_nothing_is_sent_again_by_itself() {
    let fake = Fake::new();
    fake.db(&[working("/work/site")]);
    fake.shell("ses-0", "per_1", "prt_1", "\"cargo test\"", "cargo test");
    fake.flag("reply-fails");
    let service = service_for(&[PHONE], &fake);
    let _watch = service.watch(PHONE);
    reconcile(&service, &fake.locations(), &fake.command()).await;
    let ask = waiting(&service, PHONE).expect("shown");
    assert_eq!(
        service.answer_chat(PHONE, &ask.id, Answer::Allow).await,
        Err(AnswerError::Failed)
    );
    assert!(waiting(&service, PHONE).is_some(), "the ask still waits");
    reconcile(&service, &fake.locations(), &fake.command()).await;
    assert_eq!(
        fake.calls().matches("POST").count(),
        1,
        "calls: {}",
        fake.calls()
    );
}

#[tokio::test]
async fn a_device_without_the_rights_or_not_shown_the_ask_sends_nothing() {
    let fake = Fake::new();
    fake.db(&[working("/work/site")]);
    fake.shell("ses-0", "per_1", "prt_1", "\"cargo test\"", "cargo test");
    let service = service_for(&[PHONE, "other"], &fake);
    let _watch = service.watch(PHONE);
    reconcile(&service, &fake.locations(), &fake.command()).await;
    let ask = waiting(&service, PHONE).expect("shown");
    assert_eq!(
        service
            .answer_chat("stranger", &ask.id, Answer::Allow)
            .await,
        Err(AnswerError::NotAllowed)
    );
    assert!(!fake.calls().contains("POST"));
}

#[tokio::test]
async fn switching_off_ends_the_asks_and_nothing_is_sent_after_it() {
    let fake = Fake::new();
    fake.db(&[working("/work/site")]);
    fake.shell("ses-0", "per_1", "prt_1", "\"cargo test\"", "cargo test");
    let service = service_for(&[PHONE], &fake);
    service.set_opencode(true);
    let _watch = service.watch(PHONE);
    reconcile(&service, &fake.locations(), &fake.command()).await;
    let ask = waiting(&service, PHONE).expect("shown");
    service.set_opencode(false);
    assert!(waiting(&service, PHONE).is_none());
    assert_eq!(
        service.answer_chat(PHONE, &ask.id, Answer::Allow).await,
        Err(AnswerError::Gone)
    );
    assert!(!fake.calls().contains("POST"));
    assert!(!service.opencode_on());
}

#[tokio::test]
async fn a_helper_ask_is_shown_on_its_parent_chat_and_answered_with_its_own_session() {
    let fake = Fake::new();
    fake.db(&[
        ("ses-0", "Parent", Some(20), Some(10), None, "/work/site"),
        ("ses-1", "Helper", None, None, Some("ses-0"), "/work/site"),
    ]);
    fake.shell("ses-1", "per_2", "prt_1", "\"ls\"", "ls -la");
    let service = service_for(&[PHONE], &fake);
    let _watch = service.watch(PHONE);
    reconcile(&service, &fake.locations(), &fake.command()).await;
    let ask = waiting(&service, PHONE).expect("shown on the parent");
    assert_eq!(ask.title, "Parent");
    service
        .answer_chat(PHONE, &ask.id, Answer::Allow)
        .await
        .expect("allowed");
    assert!(
        fake.calls()
            .contains("/api/session/ses-1/permission/per_2/reply")
    );
}

#[tokio::test]
async fn a_question_is_answered_with_the_values_of_its_choices() {
    let fake = Fake::new();
    fake.db(&[working("/work/site")]);
    let form = "{\"id\":\"frm_1\",\"sessionID\":\"ses-0\",\"title\":\"Pick\",\"metadata\":{\"kind\":\"question\"},\"fields\":[{\"key\":\"q0\",\"type\":\"string\",\"title\":\"Colour\",\"description\":\"Which?\",\"options\":[{\"value\":\"g\",\"label\":\"Green\"},{\"value\":\"r\",\"label\":\"Red\"}]}]}";
    fake.put("permissions.json", "{\"data\":[]}");
    fake.put("forms.json", &format!("{{\"data\":[{form}]}}"));
    fake.put("session-forms.json", &format!("{{\"data\":[{form}]}}"));
    fake.put("session-permission.json", "{\"data\":[]}");
    let service = service_for(&[PHONE], &fake);
    let _watch = service.watch(PHONE);
    reconcile(&service, &fake.locations(), &fake.command()).await;
    let ask = waiting(&service, PHONE).expect("the question is shown");
    let answer = Answer::Questions(vec![crate::asks::book::Picked {
        chosen: vec![1],
        own_text: String::new(),
    }]);
    service
        .answer_chat(PHONE, &ask.id, answer)
        .await
        .expect("answered");
    let calls = fake.calls();
    assert!(
        calls.contains("/api/session/ses-0/form/frm_1/reply"),
        "calls: {calls}"
    );
    assert!(
        calls.contains("{\"answer\":{\"q0\":\"r\"}}"),
        "calls: {calls}"
    );
}

#[tokio::test]
async fn a_command_longer_than_the_limit_can_only_be_denied() {
    let fake = Fake::new();
    fake.db(&[working("/work/site")]);
    let long = "x".repeat(16 * 1024 + 1);
    fake.shell("ses-0", "per_1", "prt_1", "\"x\"", &long);
    let service = service_for(&[PHONE], &fake);
    let _watch = service.watch(PHONE);
    reconcile(&service, &fake.locations(), &fake.command()).await;
    let ask = waiting(&service, PHONE).expect("shown");
    assert!(ask.deny_only);
    assert_eq!(
        service.answer_chat(PHONE, &ask.id, Answer::Allow).await,
        Err(AnswerError::Invalid)
    );
    service
        .answer_chat(PHONE, &ask.id, Answer::Deny)
        .await
        .expect("denied");
    assert!(fake.calls().contains("reject"));
}

#[tokio::test]
async fn a_folder_whose_lists_fail_keeps_its_asks() {
    let fake = Fake::new();
    fake.db(&[working("/work/site")]);
    fake.shell("ses-0", "per_1", "prt_1", "\"cargo test\"", "cargo test");
    let service = service_for(&[PHONE], &fake);
    let _watch = service.watch(PHONE);
    reconcile(&service, &fake.locations(), &fake.command()).await;
    assert!(waiting(&service, PHONE).is_some());
    fake.flag("lists-fail");
    reconcile(&service, &fake.locations(), &fake.command()).await;
    assert!(
        waiting(&service, PHONE).is_some(),
        "a failed list ends nothing"
    );
    fake.unflag("lists-fail");
    fake.put("permissions.json", "{\"data\":[]}");
    reconcile(&service, &fake.locations(), &fake.command()).await;
    assert!(
        waiting(&service, PHONE).is_none(),
        "answered on the PC ends the ask"
    );
}

#[tokio::test]
async fn the_bell_runs_only_while_a_device_with_both_rights_watches_and_it_is_on() {
    let fake = Fake::new();
    let service = service_for(&[PHONE], &fake);
    service.set_opencode(false);
    assert!(!active(&service), "off");
    service.set_opencode(true);
    assert!(!active(&service), "nobody watches");
    let watch = service.watch(PHONE);
    assert!(active(&service));
    drop(watch);
    assert!(!active(&service), "the last watcher is gone");
}

#[tokio::test]
async fn nothing_is_asked_while_nobody_watches() {
    let fake = Fake::new();
    fake.db(&[working("/work/site")]);
    fake.shell("ses-0", "per_1", "prt_1", "\"cargo test\"", "cargo test");
    let service = service_for(&[PHONE], &fake);
    service.set_opencode(true);
    let runner = tokio::spawn(run_with(service.clone(), Pacing::default()));
    tokio::time::sleep(Duration::from_secs(2)).await;
    runner.abort();
    assert_eq!(fake.calls(), "", "no command is run");
}

#[tokio::test]
async fn the_bell_process_ends_with_the_last_watcher() {
    let fake = Fake::new();
    fake.db(&[working("/work/site")]);
    let service = service_for(&[PHONE], &fake);
    service.set_opencode(true);
    let runner = tokio::spawn(run_with(service.clone(), Pacing::default()));
    let watch = service.watch(PHONE);
    tokio::time::sleep(Duration::from_secs(3)).await;
    let pid = fs::read_to_string(fake.dir.path().join("bell.pid")).expect("the bell started");
    let pid = pid.trim().to_string();
    assert!(
        std::path::Path::new(&format!("/proc/{pid}")).exists(),
        "the bell runs"
    );
    drop(watch);
    tokio::time::sleep(Duration::from_secs(4)).await;
    let state = fs::read_to_string(format!("/proc/{pid}/stat")).unwrap_or_default();
    let alive = state
        .rsplit(')')
        .next()
        .and_then(|rest| rest.split_whitespace().next())
        .is_some_and(|state| state != "Z");
    runner.abort();
    assert!(!alive, "the bell process {pid} is gone");
}

#[tokio::test]
async fn a_switch_turned_off_while_a_pass_reads_raises_nothing() {
    let fake = Fake::new();
    fake.db(&[working("/work/site")]);
    fake.shell("ses-0", "per_1", "prt_1", "\"cargo test\"", "cargo test");
    fake.flag("slow-lists");
    let service = service_for(&[PHONE], &fake);
    service.set_opencode(true);
    let _watch = service.watch(PHONE);
    let pass = {
        let service = service.clone();
        let locations = fake.locations();
        let command = fake.command();
        tokio::spawn(async move { reconcile(&service, &locations, &command).await })
    };
    tokio::time::sleep(Duration::from_millis(300)).await;
    service.set_opencode(false);
    pass.await.expect("the pass ends");
    assert!(
        waiting(&service, PHONE).is_none(),
        "nothing is raised after the switch went off"
    );
    assert!(service.program_asks().is_empty());
}

#[tokio::test]
async fn a_switch_off_or_a_taken_right_during_the_second_look_sends_nothing() {
    for mode in ["switch", "right"] {
        let fake = Fake::new();
        fake.db(&[working("/work/site")]);
        fake.shell("ses-0", "per_1", "prt_1", "\"cargo test\"", "cargo test");
        fake.flag("slow-session");
        let (service, rights) = service_with(&[PHONE], &fake);
        service.set_opencode(true);
        let _watch = service.watch(PHONE);
        reconcile(&service, &fake.locations(), &fake.command()).await;
        let ask = waiting(&service, PHONE).expect("shown");
        let answering = {
            let service = service.clone();
            let id = ask.id.clone();
            tokio::spawn(async move { service.answer_chat(PHONE, &id, Answer::Allow).await })
        };
        tokio::time::sleep(Duration::from_millis(300)).await;
        if mode == "switch" {
            service.set_opencode(false);
        } else {
            rights.lock().expect("rights").clear();
        }
        assert_eq!(
            answering.await.expect("joined"),
            Err(AnswerError::Gone),
            "{mode}"
        );
        assert!(
            !fake.calls().contains("POST"),
            "{mode}: calls: {}",
            fake.calls()
        );
    }
}

#[tokio::test]
async fn a_cut_or_failed_reply_after_which_the_request_is_gone_counts_as_answered_elsewhere() {
    use crate::asks::opencode_run::{SEND_LIMIT, Settle, settle_within};
    assert_eq!(SEND_LIMIT, Duration::from_secs(8));
    for (flag, expected) in [
        ("reply-hangs", Settle::Elsewhere),
        ("reply-fails", Settle::Elsewhere),
    ] {
        let fake = Fake::new();
        fake.db(&[working("/work/site")]);
        fake.shell("ses-0", "per_1", "prt_1", "\"cargo test\"", "cargo test");
        fake.flag("reply-gone");
        fake.flag(flag);
        let service = service_for(&[PHONE], &fake);
        service.set_opencode(true);
        let _watch = service.watch(PHONE);
        reconcile(&service, &fake.locations(), &fake.command()).await;
        let waiting = service.program_asks().remove(0).waiting;
        let outcome = settle_within(
            &fake.command(),
            &waiting,
            &Answer::Allow,
            Duration::from_millis(300),
            &|| true,
        )
        .await;
        assert_eq!(outcome, expected, "{flag}");
    }
    let fake = Fake::new();
    fake.db(&[working("/work/site")]);
    fake.shell("ses-0", "per_1", "prt_1", "\"cargo test\"", "cargo test");
    fake.flag("reply-fails");
    let service = service_for(&[PHONE], &fake);
    service.set_opencode(true);
    let _watch = service.watch(PHONE);
    reconcile(&service, &fake.locations(), &fake.command()).await;
    let waiting = service.program_asks().remove(0).waiting;
    let outcome = settle_within(
        &fake.command(),
        &waiting,
        &Answer::Allow,
        Duration::from_secs(2),
        &|| true,
    )
    .await;
    assert_eq!(
        outcome,
        Settle::Failed,
        "still listed: the ask keeps waiting"
    );
}

#[tokio::test]
async fn the_gate_before_the_reply_refuses_when_it_says_no() {
    use crate::asks::opencode_run::{Settle, settle};
    let fake = Fake::new();
    fake.db(&[working("/work/site")]);
    fake.shell("ses-0", "per_1", "prt_1", "\"cargo test\"", "cargo test");
    let service = service_for(&[PHONE], &fake);
    service.set_opencode(true);
    let _watch = service.watch(PHONE);
    reconcile(&service, &fake.locations(), &fake.command()).await;
    let waiting = service.program_asks().remove(0).waiting;
    assert_eq!(
        settle(&fake.command(), &waiting, &Answer::Deny, &|| false).await,
        Settle::Gone
    );
    assert!(!fake.calls().contains("POST"));
}

fn count(text: &str, needle: &str) -> usize {
    text.matches(needle).count()
}

#[test]
fn only_a_block_with_an_event_or_data_line_starts_a_pass() {
    let mut blocks = Blocks::default();
    assert!(!blocks.line(": keep-alive"), "a comment alone");
    assert!(!blocks.line(""), "an empty block");
    assert!(!blocks.line(":"));
    assert!(!blocks.line(""));
    blocks.line("event: permission.asked");
    assert!(
        !blocks.line("data: {\"x\":1}"),
        "a block ends with its blank line"
    );
    assert!(blocks.line(""), "the block with its event starts a pass");
    blocks.line("id: 1");
    assert!(
        !blocks.line(""),
        "a block with no event or data line starts none"
    );
    blocks.line("data: x");
    assert!(blocks.line(""));
}

#[test]
fn passes_are_at_most_one_a_second_and_a_pending_event_is_never_dropped() {
    let t0 = tokio::time::Instant::now();
    let mut pacer = Pacer::default();
    assert_eq!(pacer.due(t0), None, "nothing pending");
    pacer.event();
    pacer.event();
    assert_eq!(pacer.due(t0), Some(t0), "the first pass at once");
    pacer.ran(t0);
    pacer.event();
    assert_eq!(
        pacer.due(t0 + Duration::from_millis(200)),
        Some(t0 + Duration::from_secs(1)),
        "the next waits a second"
    );
    let later = t0 + Duration::from_millis(1500);
    assert_eq!(pacer.due(later), Some(later));
    pacer.ran(later);
    assert_eq!(
        pacer.due(later + Duration::from_millis(100)),
        None,
        "no event, no pass"
    );
}

#[test]
fn after_an_early_end_the_wait_is_5_10_20_then_60_and_5_after_a_healthy_run() {
    let pacing = Pacing::default();
    let mut early = 0;
    let mut waits = Vec::new();
    for _ in 0..5 {
        let (wait, next) = wait_after_end(early, Duration::from_millis(10), &pacing);
        waits.push(wait.as_secs());
        early = next;
    }
    assert_eq!(waits, vec![5, 10, 20, 60, 60]);
    let (wait, next) = wait_after_end(early, Duration::from_secs(70), &pacing);
    assert_eq!(
        (wait.as_secs(), next),
        (5, 0),
        "a minute of running resets it"
    );
}

#[tokio::test]
async fn the_status_is_asked_at_most_once_a_minute_while_the_bell_keeps_starting() {
    let fake = Fake::new();
    fake.db(&[working("/work/site")]);
    fake.flag("event-exits");
    let service = service_for(&[PHONE], &fake);
    let _watch = service.watch(PHONE);
    let pacing = Pacing {
        status_every: Duration::from_secs(3),
        healthy: Duration::from_secs(60),
        backoff: [Duration::from_millis(20); 4],
    };
    let runner = tokio::spawn(run_with(service.clone(), pacing));
    tokio::time::sleep(Duration::from_millis(2500)).await;
    runner.abort();
    let calls = fake.calls();
    assert_eq!(count(&calls, "service status"), 1, "calls: {calls}");
    assert!(
        count(&calls, "/api/event?") >= 2,
        "the bell started again: {calls}"
    );
}

#[tokio::test]
async fn no_bell_and_no_status_is_started_while_no_chat_works() {
    let fake = Fake::new();
    fake.db(&[("ses-0", "Done", Some(10), Some(20), None, "/work/site")]);
    let service = service_for(&[PHONE], &fake);
    let _watch = service.watch(PHONE);
    let runner = tokio::spawn(run_with(service.clone(), Pacing::default()));
    tokio::time::sleep(Duration::from_millis(1500)).await;
    runner.abort();
    assert_eq!(fake.calls(), "", "nothing is started while no chat works");
}

#[tokio::test]
async fn the_bell_and_its_asks_end_when_no_chat_works_any_more() {
    let fake = Fake::new();
    fake.db(&[working("/work/site")]);
    fake.shell("ses-0", "per_1", "prt_1", "\"cargo test\"", "cargo test");
    let service = service_for(&[PHONE], &fake);
    let _watch = service.watch(PHONE);
    let pacing = Pacing {
        status_every: Duration::from_secs(60),
        healthy: Duration::from_secs(60),
        backoff: [Duration::from_millis(20); 4],
    };
    let runner = tokio::spawn(run_with(service.clone(), pacing));
    let mut shown = false;
    for _ in 0..40 {
        tokio::time::sleep(Duration::from_millis(100)).await;
        shown |= waiting(&service, PHONE).is_some();
    }
    assert!(shown, "the ask is raised while the chat works");
    fake.db(&[("ses-0", "Build", Some(10), Some(20), None, "/work/site")]);
    let mut gone = false;
    for _ in 0..60 {
        tokio::time::sleep(Duration::from_millis(100)).await;
        if waiting(&service, PHONE).is_none() {
            gone = true;
            break;
        }
    }
    runner.abort();
    assert!(gone, "the ask ends with the last working chat");
}

fn alive(pid: &str) -> bool {
    match fs::read_to_string(format!("/proc/{pid}/stat")) {
        Ok(stat) => stat
            .rsplit(')')
            .next()
            .and_then(|rest| rest.split_whitespace().next())
            .is_some_and(|state| state != "Z"),
        Err(_) => false,
    }
}

#[tokio::test]
async fn the_bell_process_and_what_it_started_both_end_when_the_bell_ends() {
    let fake = Fake::new();
    fake.db(&[working("/work/site")]);
    fake.flag("child-tree");
    let service = service_for(&[PHONE], &fake);
    let watch = service.watch(PHONE);
    let runner = tokio::spawn(run_with(service.clone(), Pacing::default()));
    let mut started = false;
    for _ in 0..40 {
        tokio::time::sleep(Duration::from_millis(100)).await;
        started |= fake.dir.path().join("child.pid").exists();
    }
    assert!(started, "the bell started a child of its own");
    let bell = fs::read_to_string(fake.dir.path().join("bell.pid")).expect("bell pid");
    let child = fs::read_to_string(fake.dir.path().join("child.pid")).expect("child pid");
    let (bell, child) = (bell.trim().to_string(), child.trim().to_string());
    assert!(alive(&bell) && alive(&child));
    drop(watch);
    tokio::time::sleep(Duration::from_secs(4)).await;
    runner.abort();
    assert!(!alive(&bell), "the bell process {bell} is gone");
    assert!(!alive(&child), "what the bell started {child} is gone");
}

#[tokio::test]
async fn an_unreadable_database_ends_no_ask_while_the_bell_runs() {
    let fake = Fake::new();
    fake.db(&[working("/work/site")]);
    fake.shell("ses-0", "per_1", "prt_1", "\"cargo test\"", "cargo test");
    let service = service_for(&[PHONE], &fake);
    let _watch = service.watch(PHONE);
    let pacing = Pacing {
        status_every: Duration::from_secs(60),
        healthy: Duration::from_secs(60),
        backoff: [Duration::from_millis(20); 4],
    };
    let runner = tokio::spawn(run_with(service.clone(), pacing));
    let mut shown = false;
    for _ in 0..40 {
        tokio::time::sleep(Duration::from_millis(100)).await;
        shown |= waiting(&service, PHONE).is_some();
    }
    assert!(shown, "the ask is raised while the chat works");
    // A database that cannot be read is not a chat that stopped: the look changes nothing.
    fs::write(fake.db_path(), b"this is not a database").expect("damage the database");
    tokio::time::sleep(Duration::from_secs(3)).await;
    let still = waiting(&service, PHONE).is_some();
    runner.abort();
    assert!(still, "an unreadable database ends no ask");
}

#[tokio::test]
async fn an_unreadable_database_starts_no_bell_and_no_status() {
    let fake = Fake::new();
    fs::write(fake.db_path(), b"this is not a database").expect("the database");
    let service = service_for(&[PHONE], &fake);
    let _watch = service.watch(PHONE);
    let runner = tokio::spawn(run_with(service.clone(), Pacing::default()));
    tokio::time::sleep(Duration::from_millis(1500)).await;
    runner.abort();
    assert_eq!(
        fake.calls(),
        "",
        "nothing is started while the chats cannot be read"
    );
}
