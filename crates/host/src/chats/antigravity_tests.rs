//! Antigravity with made-up summary databases in a temporary folder.

use std::fs;
use std::path::PathBuf;

use deck_protocol::ChatState;
use rusqlite::Connection;

use super::*;
use crate::chats::source::{ChatSource, Locations};

/// One row of the summary table: title, status, not_fully_idle, killed, parent.
type SummaryRow<'a> = (Option<&'a str>, Option<&'a str>, i64, i64, Option<&'a str>);

struct Fixture {
    _dir: tempfile::TempDir,
    home: PathBuf,
}

fn fixture() -> Fixture {
    let dir = tempfile::tempdir().expect("temp folder");
    let home = dir.path().join("home");
    fs::create_dir_all(&home).expect("home");
    Fixture { _dir: dir, home }
}

impl Fixture {
    fn locations(&self) -> Locations {
        Locations {
            command_dirs: Vec::new(),
            home: Some(self.home.clone()),
            opencode_db: None,
            xdg_data_home: None,
        }
    }

    fn db_path(&self) -> PathBuf {
        self.home
            .join(".gemini")
            .join("antigravity-cli")
            .join("conversation_summaries.db")
    }

    /// Rows of (title, status, not_fully_idle, killed, parent).
    fn make_db(&self, rows: &[SummaryRow<'_>]) {
        fs::create_dir_all(self.db_path().parent().expect("parent")).expect("folder");
        let connection = Connection::open(self.db_path()).expect("db");
        connection
            .execute_batch(
                "CREATE TABLE conversation_summaries (title TEXT, status TEXT, not_fully_idle INTEGER, killed INTEGER, last_modified_time TEXT, parent_conversation_id TEXT, conversation_id TEXT, summary_text TEXT);",
            )
            .expect("table");
        for (index, (title, status, not_fully_idle, killed, parent)) in rows.iter().enumerate() {
            let conversation = format!("conv-{index}");
            connection
                .execute(
                    "INSERT INTO conversation_summaries (title, status, not_fully_idle, killed, last_modified_time, parent_conversation_id, conversation_id, summary_text) VALUES (?1, ?2, ?3, ?4, 'now', ?5, ?6, 'a private summary')",
                    rusqlite::params![title, status, not_fully_idle, killed, parent, conversation],
                )
                .expect("row");
        }
    }
}

fn read(source: &AntigravitySource) -> Option<Vec<Seen>> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime")
        .block_on(source.read())
}

#[test]
fn only_the_named_summary_columns_are_asked_for() {
    assert_eq!(
        SUMMARY_COLUMNS,
        [
            "title",
            "status",
            "not_fully_idle",
            "killed",
            "parent_conversation_id",
            "conversation_id"
        ]
    );
    assert!(!SUMMARY_COLUMNS.contains(&"summary_text"));
}

#[test]
fn idle_is_done_unless_it_is_still_busy_and_killed_is_stopped() {
    let idle = IDLE_STATUS;
    let make = |status: &str, not_fully_idle: bool, killed: bool| Summary {
        title: Some("t".into()),
        status: Some(status.into()),
        not_fully_idle,
        killed,
        has_parent: false,
        id: Some("c".into()),
    };
    assert_eq!(classify(&make(idle, false, false)), Some(ChatState::Done));
    assert_eq!(classify(&make(idle, true, false)), Some(ChatState::Working));
    assert_eq!(classify(&make(idle, false, true)), Some(ChatState::Stopped));
}

#[test]
fn an_unknown_status_is_working_only_together_with_not_fully_idle() {
    let make = |not_fully_idle: bool| Summary {
        title: Some("t".into()),
        status: Some("CASCADE_RUN_STATUS_SOMETHING_NEW".into()),
        not_fully_idle,
        killed: false,
        has_parent: false,
        id: Some("c".into()),
    };
    assert_eq!(classify(&make(true)), Some(ChatState::Working));
    assert_eq!(classify(&make(false)), None);
}

#[test]
fn asks_you_is_never_shown_for_antigravity() {
    let all = [
        (true, false, "CASCADE_RUN_STATUS_IDLE"),
        (false, true, "CASCADE_RUN_STATUS_WAITING_FOR_USER"),
        (true, false, "CASCADE_RUN_STATUS_WAITING_FOR_USER"),
    ];
    for (not_fully_idle, killed, status) in all {
        let summary = Summary {
            title: Some("t".into()),
            status: Some(status.into()),
            not_fully_idle,
            killed,
            has_parent: false,
            id: Some("c".into()),
        };
        assert_ne!(classify(&summary), Some(ChatState::NeedsYou));
    }
}

#[test]
fn helpers_and_untitled_rows_are_left_out_and_equal_titles_are_told_apart() {
    let fixture = fixture();
    fixture.make_db(&[
        (Some("Same"), Some("CASCADE_RUN_STATUS_IDLE"), 0, 0, None),
        (Some("Same"), Some("CASCADE_RUN_STATUS_IDLE"), 1, 0, None),
        (
            Some("Helper"),
            Some("CASCADE_RUN_STATUS_IDLE"),
            1,
            0,
            Some("parent-1"),
        ),
        (None, Some("CASCADE_RUN_STATUS_IDLE"), 1, 0, None),
        (Some(""), Some("CASCADE_RUN_STATUS_IDLE"), 1, 0, None),
    ]);
    let seen = read(&AntigravitySource::new(fixture.locations())).expect("a read");
    let shown: Vec<(&str, Option<ChatState>)> = seen
        .iter()
        .map(|chat| (chat.title.as_str(), chat.state))
        .collect();
    assert_eq!(
        shown,
        [
            ("Same", Some(ChatState::Done)),
            ("Same", Some(ChatState::Working))
        ]
    );
    assert_ne!(seen[0].key, seen[1].key);
}

#[test]
fn a_missing_database_gives_nothing_and_a_broken_one_gives_nothing() {
    let fixture = fixture();
    assert_eq!(read(&AntigravitySource::new(fixture.locations())), None);
    fs::create_dir_all(fixture.db_path().parent().expect("parent")).expect("folder");
    fs::write(fixture.db_path(), b"garbage").expect("file");
    assert_eq!(read(&AntigravitySource::new(fixture.locations())), None);
}

#[test]
fn the_summary_database_is_opened_read_only() {
    let fixture = fixture();
    fixture.make_db(&[(Some("Done"), Some("CASCADE_RUN_STATUS_IDLE"), 0, 0, None)]);
    let before = fs::read(fixture.db_path()).expect("bytes");
    let _ = read(&AntigravitySource::new(fixture.locations()));
    assert_eq!(fs::read(fixture.db_path()).expect("bytes"), before);
    let flags = rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY;
    let connection = Connection::open_with_flags(fixture.db_path(), flags).expect("read only");
    assert!(
        connection
            .execute("DELETE FROM conversation_summaries", [])
            .is_err()
    );
}

#[test]
fn five_hundred_old_summaries_read_quickly() {
    let fixture = fixture();
    let titles: Vec<String> = (0..500).map(|n| format!("Old {n}")).collect();
    let rows: Vec<SummaryRow<'_>> = titles
        .iter()
        .map(|title| {
            (
                Some(title.as_str()),
                Some("CASCADE_RUN_STATUS_IDLE"),
                0,
                0,
                None,
            )
        })
        .collect();
    fixture.make_db(&rows);
    let began = std::time::Instant::now();
    let seen = read(&AntigravitySource::new(fixture.locations())).expect("a read");
    assert_eq!(seen.len(), 500);
    assert!(
        began.elapsed() < std::time::Duration::from_secs(2),
        "took {:?}",
        began.elapsed()
    );
}

#[test]
fn the_chat_is_told_apart_by_its_conversation_id_so_a_new_title_or_order_keeps_it() {
    let summary = |id: &str, title: &str| Summary {
        title: Some(title.into()),
        status: Some(IDLE_STATUS.into()),
        not_fully_idle: true,
        killed: false,
        has_parent: false,
        id: Some(id.into()),
    };
    let before = [summary("c1", "Same"), summary("c2", "Same")];
    // Same chat c1 now comes second and carries another title: under a title key it would be another chat.
    let after = [summary("c2", "Same"), summary("c1", "Renamed")];
    let first = classify_all(&before);
    let second = classify_all(&after);
    assert_eq!(first[0].key, second[1].key, "conversation c1 keeps its key");
    assert_eq!(first[1].key, second[0].key, "conversation c2 keeps its key");
    assert_ne!(first[0].key, first[1].key);
}

#[test]
fn a_row_without_a_conversation_id_is_left_out() {
    let summary = Summary {
        title: Some("Untracked".into()),
        status: Some(IDLE_STATUS.into()),
        not_fully_idle: true,
        killed: false,
        has_parent: false,
        id: None,
    };
    assert!(classify_all(&[summary]).is_empty());
}
