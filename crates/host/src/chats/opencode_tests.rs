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

    /// Rows of the session table in the folder `/work/site`; the row n is `ses-n`.
    fn make_db(&self, rows: &[SessionRow<'_>]) {
        let folder: Vec<(SessionRow<'_>, &str)> =
            rows.iter().map(|row| (*row, "/work/site")).collect();
        self.make_db_with_folders(&folder);
    }

    /// Rows of the session table, each with its folder (`directory`); the row n is `ses-n`.
    fn make_db_with_folders(&self, rows: &[(SessionRow<'_>, &str)]) {
        let path = self.db_path();
        let _ = fs::remove_file(&path);
        fs::create_dir_all(path.parent().expect("parent")).expect("data folder");
        let connection = Connection::open(&path).expect("db");
        connection
            .execute_batch(
                "CREATE TABLE session_v2 (id TEXT, title TEXT, time_busy INTEGER, time_idle INTEGER, idle_outcome TEXT, parent_id TEXT, time_archived INTEGER, directory TEXT NOT NULL, body TEXT);",
            )
            .expect("table");
        for (index, ((title, busy, idle, outcome, parent, archived), folder)) in
            rows.iter().enumerate()
        {
            connection
                .execute(
                    "INSERT INTO session_v2 (id, title, time_busy, time_idle, idle_outcome, parent_id, time_archived, directory, body) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 'a private message')",
                    rusqlite::params![format!("ses-{index}"), title, busy, idle, outcome, parent, archived, folder],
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

    /// A made-up `opencode` whose body is written by the test: it sees the call's arguments
    /// as `$1` (`service` or `api`), `$2` (the operation) and `$*`; every call is logged.
    fn script(&self, body: &str) {
        let log = self.bin.parent().expect("dir").join("calls.txt");
        let script = format!("#!/bin/sh\necho \"$*\" >> '{}'\n{}\n", log.display(), body);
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
        [
            "id",
            "title",
            "time_busy",
            "time_idle",
            "idle_outcome",
            "directory",
            "parent_id"
        ]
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
        calls.matches("/api/permission/request").count(),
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

const SERVICE_UP: &str = "echo 'listening at http://127.0.0.1:9'";

/// A made-up program: the service runs; the folder's permission list and form list answer with
/// the given bodies, and anything else answers nothing.
fn lists(fixture: &Fixture, permissions: &str, forms: &str) {
    fixture.script(&format!(
        "case \"$1\" in service) {SERVICE_UP} ;; api) case \"$*\" in *api/permission/request*) echo '{permissions}' ;; *api/form?*) echo '{forms}' ;; *) echo '{{}}' ;; esac ;; esac"
    ));
}

fn count(calls: &str, needle: &str) -> usize {
    calls.matches(needle).count()
}

#[test]
fn the_permission_list_of_a_folder_is_read_in_both_its_forms() {
    let bare = fixture();
    bare.make_db(&[("Bare", Some(20), Some(10), None, None, None)]);
    lists(&bare, "[{\"sessionID\":\"ses-0\"}]", "{\"data\":[]}");
    let seen = read(&OpenCodeSource::new(bare.locations())).expect("a read");
    assert_eq!(state_of(&seen, "Bare"), Some(Some(ChatState::NeedsYou)));

    let wrapped = fixture();
    wrapped.make_db(&[("Wrapped", Some(20), Some(10), None, None, None)]);
    lists(
        &wrapped,
        "{\"location\":{\"directory\":\"/work/site\"},\"data\":[{\"sessionID\":\"ses-0\"}]}",
        "{\"data\":[]}",
    );
    let seen = read(&OpenCodeSource::new(wrapped.locations())).expect("a read");
    assert_eq!(state_of(&seen, "Wrapped"), Some(Some(ChatState::NeedsYou)));
}

#[test]
fn a_folder_is_asked_once_for_all_its_chats() {
    let fixture = fixture();
    fixture.make_db(&[
        ("Newest", Some(30), Some(10), None, None, None),
        ("Older", Some(20), Some(10), None, None, None),
    ]);
    lists(
        &fixture,
        "{\"data\":[{\"sessionID\":\"ses-1\"}]}",
        "{\"data\":[]}",
    );
    let seen = read(&OpenCodeSource::new(fixture.locations())).expect("a read");
    assert_eq!(state_of(&seen, "Newest"), Some(Some(ChatState::Working)));
    assert_eq!(state_of(&seen, "Older"), Some(Some(ChatState::NeedsYou)));
    let calls = fixture.calls();
    assert_eq!(
        count(&calls, "/api/permission/request"),
        1,
        "calls: {calls}"
    );
    assert_eq!(count(&calls, "/api/form?"), 1, "calls: {calls}");
    assert!(
        calls.contains("location[directory]=%2Fwork%2Fsite"),
        "calls: {calls}"
    );
}

#[test]
fn a_helper_chat_that_waits_shows_its_ask_on_the_chat_without_a_parent() {
    let fixture = fixture();
    fixture.make_db(&[
        ("Parent", Some(20), Some(10), None, None, None),
        ("Helper", None, None, None, Some("ses-0"), None),
        (
            "Helper of the helper",
            None,
            None,
            None,
            Some("ses-1"),
            None,
        ),
    ]);
    lists(
        &fixture,
        "{\"data\":[{\"sessionID\":\"ses-1\"}]}",
        "{\"data\":[]}",
    );
    let seen = read(&OpenCodeSource::new(fixture.locations())).expect("a read");
    assert_eq!(state_of(&seen, "Parent"), Some(Some(ChatState::NeedsYou)));
    assert_eq!(state_of(&seen, "Helper"), None, "a helper is not listed");

    lists(
        &fixture,
        "{\"data\":[{\"sessionID\":\"ses-2\"}]}",
        "{\"data\":[]}",
    );
    let seen = read(&OpenCodeSource::new(fixture.locations())).expect("a read");
    assert_eq!(
        state_of(&seen, "Parent"),
        Some(Some(ChatState::NeedsYou)),
        "a helper of a helper is followed up to the chat without a parent"
    );
}

#[test]
fn an_ask_whose_chat_is_not_found_is_left_out_and_an_id_with_a_slash_is_not_used() {
    let fixture = fixture();
    fixture.make_db(&[("Working", Some(20), Some(10), None, None, None)]);
    lists(
        &fixture,
        "{\"data\":[{\"sessionID\":\"ses-99\"},{\"sessionID\":\"ses/1\"}]}",
        "{\"data\":[]}",
    );
    let seen = read(&OpenCodeSource::new(fixture.locations())).expect("a read");
    assert_eq!(state_of(&seen, "Working"), Some(Some(ChatState::Working)));
    assert!(!fixture.calls().contains("ses/1"));
}

#[test]
fn a_folder_with_a_space_an_ampersand_and_an_umlaut_is_percent_encoded() {
    let fixture = fixture();
    fixture.make_db_with_folders(&[(
        ("Odd folder", Some(20), Some(10), None, None, None),
        "/home/u/My Folder & ü",
    )]);
    lists(
        &fixture,
        "{\"data\":[{\"sessionID\":\"ses-0\"}]}",
        "{\"data\":[]}",
    );
    let seen = read(&OpenCodeSource::new(fixture.locations())).expect("a read");
    assert_eq!(
        state_of(&seen, "Odd folder"),
        Some(Some(ChatState::NeedsYou))
    );
    assert!(
        fixture
            .calls()
            .contains("location[directory]=%2Fhome%2Fu%2FMy%20Folder%20%26%20%C3%BC"),
        "calls: {}",
        fixture.calls()
    );
}

#[test]
fn at_most_three_folders_are_asked_latest_first() {
    let fixture = fixture();
    fixture.make_db_with_folders(&[
        (("One", Some(40), Some(10), None, None, None), "/d0"),
        (("Two", Some(30), Some(10), None, None, None), "/d1"),
        (("Three", Some(20), Some(10), None, None, None), "/d2"),
        (("Four", Some(10), Some(10), None, None, None), "/d3"),
    ]);
    lists(&fixture, "{\"data\":[]}", "{\"data\":[]}");
    read(&OpenCodeSource::new(fixture.locations())).expect("a read");
    let calls = fixture.calls();
    assert_eq!(
        count(&calls, "/api/permission/request"),
        3,
        "calls: {calls}"
    );
    assert!(!calls.contains("%2Fd3"), "calls: {calls}");
}

#[test]
fn a_waiting_question_counts_as_asking_you_by_its_session() {
    let fixture = fixture();
    fixture.make_db(&[("Question", Some(20), Some(10), None, None, None)]);
    lists(
        &fixture,
        "{\"data\":[]}",
        "{\"data\":[{\"id\":\"frm_1\",\"sessionID\":\"ses-0\",\"title\":\"Q\",\"metadata\":{\"kind\":\"question\"},\"fields\":[]}]}",
    );
    let seen = read(&OpenCodeSource::new(fixture.locations())).expect("a read");
    assert_eq!(state_of(&seen, "Question"), Some(Some(ChatState::NeedsYou)));
}

#[test]
fn a_failing_command_or_a_chat_that_does_not_work_asks_nothing_and_starts_nothing() {
    let fixture = fixture();
    fixture.make_db(&[
        ("Failing", Some(20), Some(10), None, None, None),
        ("Done", Some(10), Some(20), Some("succeeded"), None, None),
    ]);
    fixture.script(&format!(
        "case \"$1\" in service) {SERVICE_UP} ;; api) echo '[{{\"sessionID\":\"ses-0\"}}]'; exit 1 ;; esac"
    ));
    let seen = read(&OpenCodeSource::new(fixture.locations())).expect("a read");
    assert_eq!(state_of(&seen, "Failing"), Some(Some(ChatState::Working)));
    let calls = fixture.calls();
    assert!(calls.contains("/api/permission/request"), "calls: {calls}");
    assert!(
        !calls.contains("serve") && !calls.contains("start"),
        "calls: {calls}"
    );
}

#[test]
fn a_slow_command_keeps_the_read_under_its_limit_because_the_lists_run_side_by_side() {
    let fixture = fixture();
    fixture.make_db(&[("Slow", Some(20), Some(10), None, None, None)]);
    fixture.script(&format!(
        "case \"$1\" in service) {SERVICE_UP} ;; api) sleep 5 ;; esac"
    ));
    let began = std::time::Instant::now();
    read(&OpenCodeSource::new(fixture.locations())).expect("a read");
    assert!(
        began.elapsed() < std::time::Duration::from_secs(4),
        "took {:?}",
        began.elapsed()
    );
}

#[test]
fn a_waiting_folder_is_asked_once_within_four_seconds_and_shown_once() {
    let fixture = fixture();
    fixture.make_db(&[("Asking", Some(20), Some(10), None, None, None)]);
    lists(
        &fixture,
        "{\"data\":[{\"sessionID\":\"ses-0\"}]}",
        "{\"data\":[]}",
    );
    let source = OpenCodeSource::new(fixture.locations());
    for _ in 0..3 {
        let seen = read(&source).expect("a read");
        assert_eq!(state_of(&seen, "Asking"), Some(Some(ChatState::NeedsYou)));
    }
    assert_eq!(count(&fixture.calls(), "/api/permission/request"), 1);
}

#[test]
fn the_folders_kept_are_only_those_of_the_last_read_and_the_folder_stays_out_of_debug() {
    let fixture = fixture();
    fixture.make_db_with_folders(&[(("A", Some(20), Some(10), None, None, None), "/a")]);
    lists(&fixture, "{\"data\":[]}", "{\"data\":[]}");
    let source = OpenCodeSource::new(fixture.locations());
    read(&source).expect("a read");
    fixture.make_db_with_folders(&[(("B", Some(20), Some(10), None, None, None), "/b")]);
    read(&source).expect("a read");
    let kept: Vec<String> = lock(&source.checks).folders.keys().cloned().collect();
    assert_eq!(kept, vec!["/b".to_string()]);
    let sessions = read_sessions(&fixture.db_path()).expect("sessions");
    assert!(!format!("{sessions:?}").contains("/b"));
}

#[test]
fn parse_asks_takes_the_session_of_each_request_in_either_form() {
    let bare = parse_asks(b"[{\"sessionID\":\"a\"},{\"sessionID\":\"b\"}]");
    let wrapped =
        parse_asks(b"{\"location\":{\"directory\":\"x\"},\"data\":[{\"sessionID\":\"a\"}]}");
    assert_eq!(bare.len(), 2);
    assert_eq!(wrapped.len(), 1);
    assert!(wrapped.contains("a"));
    assert!(parse_asks(b"{\"data\":\"no list\"}").is_empty());
}

#[test]
fn a_table_without_the_folder_column_still_lists_its_chats_and_asks_nothing_for_them() {
    let fixture = fixture();
    let path = fixture.db_path();
    fs::create_dir_all(path.parent().expect("parent")).expect("data folder");
    let connection = Connection::open(&path).expect("db");
    connection
        .execute_batch(
            "CREATE TABLE session_v2 (id TEXT, title TEXT, time_busy INTEGER, time_idle INTEGER, idle_outcome TEXT, parent_id TEXT, time_archived INTEGER);
             INSERT INTO session_v2 VALUES ('ses-0', 'Old shape', 20, 10, NULL, NULL, NULL);",
        )
        .expect("table");
    drop(connection);
    lists(&fixture, "[{\"sessionID\":\"ses-0\"}]", "{\"data\":[]}");
    let seen = read(&OpenCodeSource::new(fixture.locations())).expect("a read, not a missing list");
    assert_eq!(state_of(&seen, "Old shape"), Some(Some(ChatState::Working)));
    assert!(
        !fixture.calls().contains("/api/permission/request"),
        "no folder is known, so no folder is asked: {}",
        fixture.calls()
    );
}
