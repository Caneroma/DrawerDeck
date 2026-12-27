//! The script of an info tile, run for real with short `sh` scripts. The clock is a
//! fixed one and the schedule is given `Instant`s, so no test waits for a minute.

use std::time::Duration;

use deck_protocol::{InfoKind, InfoValue};
use tokio::time::Instant;

use super::{ScriptKey, ScriptRuns, Wanted};
use crate::macros::script::Interpreter;

const NOW_MS: u64 = 1_798_372_800_000;

fn runs() -> ScriptRuns {
    ScriptRuns::new(Box::new(|| NOW_MS), Duration::from_secs(10))
}

fn wanted(id: &str, text: &str, every: u64, warn_over: Option<u32>) -> Wanted {
    Wanted {
        id: id.to_string(),
        key: ScriptKey::new(
            Interpreter::Sh,
            text.to_string(),
            Duration::from_secs(every),
        ),
        warn_over,
    }
}

/// Waits until the run of `id` has ended, or fails the test.
async fn settle(runs: &ScriptRuns, id: &str) {
    for _ in 0..800 {
        let running = runs
            .shared
            .board
            .lock()
            .unwrap()
            .slots
            .get(id)
            .is_some_and(|slot| slot.stop.is_some());
        if !running {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("the run of {id} did not end");
}

fn generation(runs: &ScriptRuns, id: &str) -> u64 {
    runs.shared.board.lock().unwrap().slots[id].generation
}

fn value(runs: &ScriptRuns, id: &str) -> Option<InfoValue> {
    runs.values(0).remove(id)
}

/// A later instant: the schedule is counted from the start of the last run.
fn after(start: Instant, secs: u64) -> Instant {
    start + Duration::from_secs(secs)
}

#[tokio::test]
async fn a_good_run_shows_its_last_line_and_warns_over_its_first_number() {
    let runs = runs();
    let now = Instant::now();
    runs.sync(
        &[wanted("mail", "echo one; echo '3 new mails'", 60, Some(2))],
        now,
    );
    settle(&runs, "mail").await;
    let shown = value(&runs, "mail").expect("a value");
    assert_eq!(shown.value, "3 new mails");
    assert_eq!(shown.kind, InfoKind::Ok as i32);
    assert!(shown.warn);
    assert_eq!(shown.at_ms, NOW_MS);
}

#[tokio::test]
async fn a_run_with_no_line_or_a_bad_end_is_no_answer_with_the_time_of_the_try() {
    let runs = runs();
    let now = Instant::now();
    runs.sync(
        &[
            wanted("empty", "true", 60, None),
            wanted("bad", "echo 9; exit 1", 60, None),
        ],
        now,
    );
    settle(&runs, "empty").await;
    settle(&runs, "bad").await;
    for id in ["empty", "bad"] {
        let shown = value(&runs, id).expect("a value");
        assert_eq!(shown.value, "", "{id}");
        assert_eq!(shown.kind, InfoKind::NoAnswer as i32, "{id}");
        assert_eq!(shown.line, "Last try 12:00", "{id}");
    }
}

#[tokio::test]
async fn a_failed_try_after_a_good_one_keeps_that_value_as_old() {
    let mark = std::env::temp_dir().join(format!("deck-info-{}", uuid::Uuid::new_v4()));
    let text = format!(
        "if [ -e '{0}' ]; then exit 1; fi; touch '{0}'; echo '-2.5 C'",
        mark.display()
    );
    let runs = runs();
    let start = Instant::now();
    runs.sync(&[wanted("temp", &text, 10, Some(0))], start);
    settle(&runs, "temp").await;
    assert_eq!(value(&runs, "temp").unwrap().kind, InfoKind::Ok as i32);

    runs.sync(&[wanted("temp", &text, 10, Some(0))], after(start, 10));
    settle(&runs, "temp").await;
    let shown = value(&runs, "temp").expect("a value");
    assert_eq!(shown.value, "-2.5 C");
    assert_eq!(shown.kind, InfoKind::Old as i32);
    assert_eq!(shown.line, "From 12:00");
    assert!(!shown.warn, "-2.5 is not over 0");
    let _ = std::fs::remove_file(mark);
}

#[tokio::test]
async fn a_run_waits_for_its_interval_and_never_starts_twice() {
    let runs = runs();
    let start = Instant::now();
    runs.sync(&[wanted("tick", "echo 1", 10, None)], start);
    assert_eq!(generation(&runs, "tick"), 1);
    // Still running: a look asks nothing new.
    runs.sync(&[wanted("tick", "echo 1", 10, None)], after(start, 1));
    assert_eq!(generation(&runs, "tick"), 1);
    settle(&runs, "tick").await;
    // Not yet 10 seconds from the start of the last run.
    runs.sync(&[wanted("tick", "echo 1", 10, None)], after(start, 9));
    assert_eq!(generation(&runs, "tick"), 1);
    runs.sync(&[wanted("tick", "echo 1", 10, None)], after(start, 10));
    assert_eq!(generation(&runs, "tick"), 2);
    settle(&runs, "tick").await;
}

#[tokio::test]
async fn three_failures_in_a_row_wait_five_minutes_until_a_run_works() {
    let runs = runs();
    let start = Instant::now();
    let text = "exit 1";
    let mut at = 0;
    for expected in 1..=3 {
        runs.sync(&[wanted("bad", text, 10, None)], after(start, at));
        assert_eq!(generation(&runs, "bad"), expected);
        settle(&runs, "bad").await;
        at += 10;
    }
    // After three failures the next try is 5 minutes after the last start, not 10 seconds.
    runs.sync(&[wanted("bad", text, 10, None)], after(start, at));
    assert_eq!(generation(&runs, "bad"), 3);
    runs.sync(&[wanted("bad", text, 10, None)], after(start, 20 + 299));
    assert_eq!(generation(&runs, "bad"), 3);
    runs.sync(&[wanted("bad", text, 10, None)], after(start, 20 + 300));
    assert_eq!(generation(&runs, "bad"), 4);
    settle(&runs, "bad").await;
}

#[tokio::test]
async fn at_most_four_scripts_run_at_once_and_each_tile_gets_its_turn() {
    let runs = runs();
    let tiles: Vec<Wanted> = (0..6)
        .map(|n| wanted(&format!("t{n}"), "sleep 0.3; echo done", 60, None))
        .collect();
    runs.sync(&tiles, Instant::now());
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(runs.shared.permits.available_permits(), 0);
    for n in 0..6 {
        settle(&runs, &format!("t{n}")).await;
        assert_eq!(value(&runs, &format!("t{n}")).unwrap().value, "done");
    }
    assert_eq!(runs.shared.permits.available_permits(), 4);
}

#[tokio::test]
async fn a_script_that_takes_too_long_is_ended_and_is_a_failure() {
    let runs = ScriptRuns::new(Box::new(|| NOW_MS), Duration::from_millis(300));
    runs.sync(&[wanted("slow", "sleep 30", 60, None)], Instant::now());
    tokio::time::timeout(Duration::from_secs(8), settle(&runs, "slow"))
        .await
        .expect("the run is ended at its limit");
    assert_eq!(
        value(&runs, "slow").unwrap().kind,
        InfoKind::NoAnswer as i32
    );
}

#[tokio::test]
async fn a_changed_script_starts_anew_and_forgets_the_old_value() {
    let runs = runs();
    let start = Instant::now();
    runs.sync(&[wanted("calc", "echo 1", 60, None)], start);
    settle(&runs, "calc").await;
    assert_eq!(value(&runs, "calc").unwrap().value, "1");

    runs.sync(&[wanted("calc", "echo 2", 60, None)], after(start, 1));
    assert!(value(&runs, "calc").is_none(), "the old value is forgotten");
    settle(&runs, "calc").await;
    assert_eq!(value(&runs, "calc").unwrap().value, "2");
}

#[tokio::test]
async fn a_changed_every_starts_anew_at_once() {
    let runs = runs();
    let start = Instant::now();
    runs.sync(&[wanted("calc", "echo 1", 300, None)], start);
    settle(&runs, "calc").await;
    runs.sync(&[wanted("calc", "echo 1", 10, None)], after(start, 1));
    assert_eq!(generation(&runs, "calc"), 2);
    settle(&runs, "calc").await;
}

#[tokio::test]
async fn a_deleted_tile_is_ended_and_forgotten() {
    let runs = ScriptRuns::new(Box::new(|| NOW_MS), Duration::from_secs(30));
    runs.sync(&[wanted("gone", "sleep 30", 60, None)], Instant::now());
    runs.sync(&[], Instant::now());
    assert!(runs.shared.board.lock().unwrap().slots.is_empty());
    assert!(value(&runs, "gone").is_none());
}

#[tokio::test]
async fn stopping_all_ends_the_running_scripts() {
    let runs = ScriptRuns::new(Box::new(|| NOW_MS), Duration::from_secs(30));
    runs.sync(&[wanted("long", "sleep 30", 60, None)], Instant::now());
    runs.stop_all();
    tokio::time::timeout(Duration::from_secs(8), settle(&runs, "long"))
        .await
        .expect("the run ends when it is stopped");
    assert!(value(&runs, "long").is_none(), "a stopped run is no try");
}

#[tokio::test]
async fn the_text_of_a_script_is_in_no_debug_output() {
    let secret = "SECRET=4711; echo ok";
    let key = ScriptKey::new(Interpreter::Sh, secret.to_string(), Duration::from_secs(60));
    assert!(!format!("{key:?}").contains("SECRET"));
    let runs = runs();
    runs.sync(
        &[Wanted {
            id: "x".into(),
            key,
            warn_over: None,
        }],
        Instant::now(),
    );
    settle(&runs, "x").await;
    assert_eq!(value(&runs, "x").unwrap().value, "ok");
    assert!(!format!("{:?}", value(&runs, "x")).contains("SECRET"));
}

#[tokio::test]
async fn a_run_stopped_when_watching_ends_is_due_again_at_once() {
    let runs = ScriptRuns::new(Box::new(|| NOW_MS), Duration::from_secs(30));
    let start = Instant::now();
    runs.sync(&[wanted("slow", "sleep 30", 300, None)], start);
    assert_eq!(generation(&runs, "slow"), 1);
    runs.stop_all();
    settle(&runs, "slow").await;
    // The next watcher, a few seconds later: the stopped run is not waited for.
    runs.sync(&[wanted("slow", "sleep 30", 300, None)], after(start, 3));
    assert_eq!(
        generation(&runs, "slow"),
        2,
        "a stopped run is started again at once"
    );
    runs.stop_all();
    settle(&runs, "slow").await;
}
