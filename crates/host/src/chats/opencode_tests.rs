//! OpenCode with made-up databases and made-up commands in a temporary folder. The
//! real PATH and home folder are never used: every test gives its own locations.

use std::fs;
use std::path::PathBuf;

use deck_protocol::ChatState;
use rusqlite::Connection;

use super::*;
use crate::chats::source::{ChatSource, Locations};

/// One row of the session table: id's title, busy, idle, outcome, parent, archived.
type SessionRow<'a> = (
    &'a str,
    Option<i64>,
    Option<i64>,
    Option<&'a str>,
    Option<&'a str>,
    Option<i64>,
);

struct Fixture {
    _dir: tempfile::TempDir,
    home: PathBuf,
    bin: PathBuf,
}

fn fixture() -> Fixture {
    let dir = tempfile::tempdir().expect("temp folder");
    let home = dir.path().join("home");
    let bin = dir.path().join("bin");
    fs::create_dir_all(&home).expect("home");
    fs::create_dir_all(&bin).expect("bin");
    Fixture {
        _dir: dir,
        home,
        bin,
    }
}

impl Fixture {
    fn locations(&self) -> Locations {
        Locations {
            command_dirs: vec![self.bin.clone()],
            home: Some(self.home.clone()),
            opencode_db: None,
            xdg_data_home: None,
        }
    }

    fn db_path(&self) -> PathBuf {
        self.home
            .join(".local")
            .join("share")
            .join("opencode")
            .join("opencode.db")
    }

    fn make_db(&self, rows: &[SessionRow<'_>]) {
        let path = self.db_path();
        fs::create_dir_all(path.parent().expect("parent")).expect("data folder");
        let connection = Connection::open(&path).expect("db");
        connection
            .execute_batch(
                "CREATE TABLE session_v2 (id TEXT, title TEXT, time_busy INTEGER, time_idle INTEGER, idle_outcome TEXT, parent_id TEXT, time_archived INTEGER, body TEXT);",
            )
            .expect("table");
        for (index, (title, busy, idle, outcome, parent, archived)) in rows.iter().enumerate() {
            connection
                .execute(
                    "INSERT INTO session_v2 (id, title, time_busy, time_idle, idle_outcome, parent_id, time_archived, body) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'a private message')",
                    rusqlite::params![format!("ses-{index}"), title, busy, idle, outcome, parent, archived],
                )
                .expect("row");
        }
    }

    /// A made-up `opencode`: `service` prints `status`, `api` prints `list`; every call is logged in `calls.txt`.
    fn command(&self, status: &str, list: &str) {
        let log = self.bin.parent().expect("dir").join("calls.txt");
        let script = format!(
            "#!/bin/sh\necho \"$*\" >> '{}'\ncase \"$1\" in\nservice) cat <<'EOF_STATUS'\n{}\nEOF_STATUS\n;;\napi) cat <<'EOF_LIST'\n{}\nEOF_LIST\n;;\nesac\nexit 0\n",
            log.display(),
            status,
            list
        );
        let path = self.bin.join("opencode");
        fs::write(&path, script).expect("command");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).expect("mode");
        }
    }

    fn calls(&self) -> String {
        fs::read_to_string(self.bin.parent().expect("dir").join("calls.txt")).unwrap_or_default()
    }
}

fn read(source: &OpenCodeSource) -> Option<Vec<Seen>> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime")
        .block_on(source.read())
}

fn state_of(seen: &[Seen], title: &str) -> Option<Option<ChatState>> {
    seen.iter()
        .find(|chat| chat.title == title)
        .map(|chat| chat.state)
}

#[test]
fn only_the_named_session_columns_are_asked_for() {
    assert_eq!(
        SESSION_COLUMNS,
        ["id", "title", "time_busy", "time_idle", "idle_outcome"]
    );
    assert!(!SESSION_COLUMNS.contains(&"body"));
    let query = session_query();
    assert!(query.contains("parent_id IS NULL AND time_archived IS NULL"));
    assert!(query.contains("LIMIT 200"));
}

#[test]
fn working_is_busy_later_than_idle_and_the_outcome_gives_the_rest() {
    let fixture = fixture();
    fixture.make_db(&[
        ("Busy now", Some(20), Some(10), None, None, None),
        (
            "Idle, won",
            Some(10),
            Some(20),
            Some("succeeded"),
            None,
            None,
        ),
        (
            "Idle, broke",
            Some(10),
            Some(20),
            Some("failed"),
            None,
            None,
        ),
        (
            "Idle, stopped",
            Some(10),
            Some(20),
            Some("interrupted"),
            None,
            None,
        ),
        ("Never ran", None, None, None, None, None),
        (
            "Unknown outcome",
            Some(10),
            Some(20),
            Some("odd"),
            None,
            None,
        ),
    ]);
    let source = OpenCodeSource::new(fixture.locations());
    let seen = read(&source).expect("a read");
    assert_eq!(state_of(&seen, "Busy now"), Some(Some(ChatState::Working)));
    assert_eq!(state_of(&seen, "Idle, won"), Some(Some(ChatState::Done)));
    assert_eq!(
        state_of(&seen, "Idle, broke"),
        Some(Some(ChatState::Failed))
    );
    assert_eq!(
        state_of(&seen, "Idle, stopped"),
        Some(Some(ChatState::Stopped))
    );
    assert_eq!(state_of(&seen, "Never ran"), Some(None));
    assert_eq!(state_of(&seen, "Unknown outcome"), Some(None));
}

#[test]
fn helpers_and_archived_chats_are_not_shown() {
    let fixture = fixture();
    fixture.make_db(&[
        ("Helper", Some(20), None, None, Some("ses-0"), None),
        ("Archived", Some(20), None, None, None, Some(5)),
        ("Shown", Some(20), None, None, None, None),
    ]);
    let seen = read(&OpenCodeSource::new(fixture.locations())).expect("a read");
    let titles: Vec<&str> = seen.iter().map(|chat| chat.title.as_str()).collect();
    assert_eq!(titles, ["Shown"]);
}

#[test]
fn a_missing_database_or_table_gives_nothing() {
    let fixture = fixture();
    assert_eq!(read(&OpenCodeSource::new(fixture.locations())), None);
    fs::create_dir_all(fixture.db_path().parent().expect("parent")).expect("folder");
    Connection::open(fixture.db_path()).expect("empty db");
    assert_eq!(read(&OpenCodeSource::new(fixture.locations())), None);
}

#[test]
fn a_file_that_is_not_a_database_gives_nothing_and_is_not_changed() {
    let fixture = fixture();
    fs::create_dir_all(fixture.db_path().parent().expect("parent")).expect("folder");
    fs::write(fixture.db_path(), b"this is not sqlite at all").expect("file");
    assert_eq!(read(&OpenCodeSource::new(fixture.locations())), None);
    assert_eq!(
        fs::read(fixture.db_path()).expect("still there"),
        b"this is not sqlite at all"
    );
}

#[test]
fn the_database_is_opened_read_only() {
    let fixture = fixture();
    fixture.make_db(&[("Shown", Some(20), None, None, None, None)]);
    let before = fs::read(fixture.db_path()).expect("bytes");
    let _ = read(&OpenCodeSource::new(fixture.locations()));
    assert_eq!(fs::read(fixture.db_path()).expect("bytes"), before);
    let flags = rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY;
    let connection = Connection::open_with_flags(fixture.db_path(), flags).expect("read only");
    assert!(connection.execute("DELETE FROM session_v2", []).is_err());
}

#[test]
fn asks_come_only_while_the_service_runs_and_only_for_working_chats() {
    let fixture = fixture();
    fixture.make_db(&[
        ("Asking", Some(20), Some(10), None, None, None),
        ("Working", Some(30), Some(10), None, None, None),
    ]);
    // The session id of "Asking" is ses-0.
    fixture.command(
        "no address here",
        "[{\"sessionID\":\"ses-0\",\"permission\":\"x\"}]",
    );
    let source = OpenCodeSource::new(fixture.locations());
    let seen = read(&source).expect("a read");
    assert_eq!(state_of(&seen, "Working"), Some(Some(ChatState::Working)));
    assert_eq!(
        state_of(&seen, "Asking"),
        Some(Some(ChatState::Working)),
        "the service does not print an address"
    );
    assert!(
        !fixture.calls().contains("permission"),
        "no ask is made without an address"
    );

    fixture.command(
        "listening at http://127.0.0.1:9",
        "[{\"sessionID\":\"ses-0\",\"permission\":\"x\"}]",
    );
    // The status is asked once a minute, so the service is seen again only by a new source.
    let source = OpenCodeSource::new(fixture.locations());
    let seen = read(&source).expect("a read");
    assert_eq!(state_of(&seen, "Asking"), Some(Some(ChatState::NeedsYou)));
    assert_eq!(state_of(&seen, "Working"), Some(Some(ChatState::Working)));
}

#[test]
fn no_ask_is_made_when_no_chat_works() {
    let fixture = fixture();
    fixture.make_db(&[("Done", Some(10), Some(20), Some("succeeded"), None, None)]);
    fixture.command("listening at http://127.0.0.1:9", "[]");
    let seen = read(&OpenCodeSource::new(fixture.locations())).expect("a read");
    assert_eq!(state_of(&seen, "Done"), Some(Some(ChatState::Done)));
    assert_eq!(
        fixture.calls(),
        "",
        "neither the status nor the list is asked for"
    );
}

#[test]
fn the_service_is_never_started_and_an_unknown_answer_asks_nothing() {
    let fixture = fixture();
    fixture.make_db(&[("Busy", Some(20), None, None, None, None)]);
    fixture.command("not an address", "[]");
    let seen = read(&OpenCodeSource::new(fixture.locations())).expect("a read");
    assert_eq!(state_of(&seen, "Busy"), Some(Some(ChatState::Working)));
    let calls = fixture.calls();
    assert!(calls.contains("service status"));
    assert!(!calls.contains("service start") && !calls.contains("serve"));
}

#[test]
fn a_failing_command_or_a_list_that_is_not_understood_asks_nothing() {
    assert!(
        parse_asks(b"{\"sessionID\":\"x\"}").is_empty(),
        "not a list"
    );
    assert!(parse_asks(b"[1, \"x\", {\"other\":\"y\"}]").is_empty());
    assert_eq!(
        parse_asks(b"[{\"sessionID\":\"a\",\"title\":\"secret\"}]").len(),
        1
    );
    assert!(!prints_address(b""));
    assert!(prints_address(b"listening at http://127.0.0.1:1234\n"));
}

#[test]
fn the_program_is_installed_by_its_command_or_its_data_folder_only() {
    let fixture = fixture();
    let source = OpenCodeSource::new(fixture.locations());
    assert!(!source.installed());
    fs::create_dir_all(fixture.home.join(".local/share/opencode")).expect("folder");
    assert!(source.installed());
}

#[test]
fn a_database_of_five_hundred_old_chats_reads_quickly() {
    let fixture = fixture();
    let titles: Vec<String> = (0..500).map(|n| format!("Old {n}")).collect();
    let rows: Vec<SessionRow<'_>> = titles
        .iter()
        .map(|title| {
            (
                title.as_str(),
                Some(10),
                Some(20),
                Some("succeeded"),
                None,
                None,
            )
        })
        .collect();
    fixture.make_db(&rows);
    let began = std::time::Instant::now();
    let seen = read(&OpenCodeSource::new(fixture.locations())).expect("a read");
    assert_eq!(seen.len(), 200, "only the 200 latest are read");
    assert!(
        began.elapsed() < std::time::Duration::from_secs(2),
        "took {:?}",
        began.elapsed()
    );
}

#[test]
fn the_database_path_follows_the_same_rules_as_usage() {
    let fixture = fixture();
    let custom = fixture.home.join("custom.db");
    fixture.make_db(&[("Custom", Some(20), None, None, None, None)]);
    std::fs::rename(fixture.db_path(), &custom).expect("move the database");
    let locations = Locations {
        command_dirs: Vec::new(),
        home: Some(fixture.home.clone()),
        opencode_db: Some(custom.clone().into_os_string()),
        xdg_data_home: None,
    };
    let seen = read(&OpenCodeSource::new(locations)).expect("a read from OPENCODE_DB");
    assert_eq!(state_of(&seen, "Custom"), Some(Some(ChatState::Working)));

    let xdg = fixture.home.join("xdg");
    std::fs::create_dir_all(xdg.join("opencode")).expect("xdg folder");
    std::fs::rename(&custom, xdg.join("opencode").join("opencode.db")).expect("move");
    let locations = Locations {
        command_dirs: Vec::new(),
        home: Some(fixture.home.clone()),
        opencode_db: None,
        xdg_data_home: Some(xdg.into_os_string()),
    };
    assert!(
        read(&OpenCodeSource::new(locations)).is_some(),
        "XDG_DATA_HOME is used"
    );
}

#[test]
fn only_the_two_hundred_latest_chats_without_a_parent_or_archive_are_read() {
    let fixture = fixture();
    let titles: Vec<String> = (0..250).map(|n| format!("Chat {n}")).collect();
    let mut rows: Vec<SessionRow<'_>> = titles
        .iter()
        .enumerate()
        .map(|(n, title)| {
            (
                title.as_str(),
                Some(1000 + n as i64),
                Some(0),
                None,
                None,
                None,
            )
        })
        .collect();
    rows.push((
        "Helper of the newest",
        Some(9999),
        None,
        None,
        Some("ses-0"),
        None,
    ));
    rows.push(("Archived newest", Some(9998), None, None, None, Some(1)));
    fixture.make_db(&rows);
    let seen = read(&OpenCodeSource::new(fixture.locations())).expect("a read");
    assert_eq!(seen.len(), 200);
    assert!(
        seen.iter()
            .all(|chat| chat.title != "Helper of the newest" && chat.title != "Archived newest")
    );
    assert!(seen.iter().any(|chat| chat.title == "Chat 249"));
    assert!(!seen.iter().any(|chat| chat.title == "Chat 0"));
}

#[test]
fn the_status_is_asked_once_a_minute_and_the_list_at_most_every_four_seconds() {
    let fixture = fixture();
    fixture.make_db(&[("Asking", Some(20), Some(10), None, None, None)]);
    fixture.command(
        "listening at http://127.0.0.1:9",
        "[{\"sessionID\":\"ses-0\"}]",
    );
    let source = OpenCodeSource::new(fixture.locations());
    for _ in 0..3 {
        let seen = read(&source).expect("a read");
        assert_eq!(state_of(&seen, "Asking"), Some(Some(ChatState::NeedsYou)));
    }
    let calls = fixture.calls();
    assert_eq!(calls.matches("service status").count(), 1, "calls: {calls}");
    assert_eq!(
        calls.matches("permission.request.list").count(),
        1,
        "calls: {calls}"
    );
}

#[test]
fn a_check_is_due_when_it_has_never_run_or_its_interval_has_passed() {
    let now = tokio::time::Instant::now();
    let minute = std::time::Duration::from_secs(60);
    assert!(is_due(None, now, minute));
    assert!(!is_due(
        Some(now - std::time::Duration::from_secs(30)),
        now,
        minute
    ));
    assert!(is_due(Some(now - minute), now, minute));
}
