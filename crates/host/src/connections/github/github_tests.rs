//! GitHub's lifecycle with a fake `gh` in a temp folder: a cleared matter stays cleared, a
//! settled one is settled at the next look, switching off or signing out settles every
//! alert, a sign-in that worked makes the next look due, a changed choice counts from the
//! last reading, a failed answer with data is used, and the sign-in state is only checked
//! at most every 30 seconds. The real `gh` is never run.

use std::path::{Path, PathBuf};
use std::time::Duration;

use super::state::Status;
use super::tick;
use crate::alerts::book::Alert;
use crate::alerts::service::{AlertService, Rights};
use crate::chats::ChatService;
use crate::connections::GITHUB;
use crate::connections::github::test_program::write_program;
use crate::connections::store::ConnectionsStore;
use crate::macros::{MacroRegistry, MacroService, MacroSettings};

const STATUS: &str = r#"{"hosts":{"github.com":[{"active":true,"host":"github.com","login":"example-user","state":"success"}]}}"#;
const SIGNED_OUT: &str = r#"{"hosts":{}}"#;
const NOTHING: &str = r#"{"data":{"reviews":{"nodes":[]},"mine":{"nodes":[]}}}"#;
const REVIEW: &str = r#"{"data":{"reviews":{"nodes":[{"number":12,"title":"Add a page","repository":{"nameWithOwner":"acme/site"}}]},"mine":{"nodes":[]}}}"#;
const FAILING: &str = r#"{"data":{"reviews":{"nodes":[]},"mine":{"nodes":[{"number":7,"title":"Failing","repository":{"nameWithOwner":"acme/site"},"commits":{"nodes":[{"commit":{"statusCheckRollup":{"state":"FAILURE"}}}]}}]}}}"#;
const NO_MENTIONS: &str = "[]";

/// A fake `gh`: its answers are the files of `dir`; `graph.exit` makes the question end with
/// that code; every call is written to `calls.log`, the words only.
#[cfg(unix)]
fn fake_gh(dir: &Path) -> PathBuf {
    let d = dir.display();
    let script = format!(
        "#!/bin/sh\n\
         echo \"$*\" >> \"{d}/calls.log\"\n\
         case \"$*\" in\n\
           \"auth status --json hosts\") cat \"{d}/status.json\" ;;\n\
           \"api graphql\"*) cat \"{d}/graph.json\"; if [ -f \"{d}/graph.exit\" ]; then exit $(cat \"{d}/graph.exit\"); fi ;;\n\
           \"api notifications\") cat \"{d}/notifications.json\" ;;\n\
           \"auth login\"*) echo '! First copy your one-time code: ABCD-1234' >&2; read line; exit 0 ;;\n\
           *) echo 'unexpected call' >&2; exit 2 ;;\n\
         esac\n"
    );
    let path = dir.join("gh");
    write_program(&path, &script);
    path
}

fn answers(dir: &Path, status: &str, graph: &str, mentions: &str) {
    std::fs::write(dir.join("status.json"), status).expect("status");
    std::fs::write(dir.join("graph.json"), graph).expect("graph");
    std::fs::write(dir.join("notifications.json"), mentions).expect("mentions");
}

fn service(gh: PathBuf) -> AlertService {
    let macros = MacroService::new(MacroRegistry::empty(), MacroSettings::default());
    AlertService::start_with_github(
        macros,
        ChatService::pretend(),
        ConnectionsStore::load(None),
        Some(gh),
    )
}

fn github_alerts(alerts: &AlertService) -> Vec<Alert> {
    alerts
        .visible("phone", Rights::default())
        .into_iter()
        .filter(|a| a.source == "GitHub")
        .collect()
}

fn phone_list() -> Vec<String> {
    vec!["phone".to_string()]
}

#[cfg(unix)]
#[tokio::test]
async fn a_cleared_matter_is_not_raised_again_when_the_device_comes_back() {
    let dir = tempfile::tempdir().expect("temp dir");
    answers(dir.path(), STATUS, FAILING, NO_MENTIONS);
    let alerts = service(fake_gh(dir.path()));
    alerts
        .set_connection(GITHUB, true, &phone_list())
        .expect("on");
    let watch = alerts.watch("phone", Rights::default());
    alerts.look_github_now().await;
    assert_eq!(github_alerts(&alerts).len(), 1);

    alerts.clear(&[], "phone", Rights::default());
    assert!(github_alerts(&alerts).is_empty());
    drop(watch);

    let _watch = alerts.watch("phone", Rights::default());
    alerts.look_github_now().await;
    assert!(
        github_alerts(&alerts).is_empty(),
        "what the person cleared stays cleared"
    );
}

#[cfg(unix)]
#[tokio::test]
async fn a_review_done_while_nobody_watched_is_settled_at_the_next_look() {
    let dir = tempfile::tempdir().expect("temp dir");
    answers(dir.path(), STATUS, REVIEW, NO_MENTIONS);
    let alerts = service(fake_gh(dir.path()));
    alerts
        .set_connection(GITHUB, true, &phone_list())
        .expect("on");
    let watch = alerts.watch("phone", Rights::default());
    alerts.look_github_now().await;
    assert_eq!(github_alerts(&alerts).len(), 1, "the review waits");
    drop(watch);

    answers(dir.path(), STATUS, NOTHING, NO_MENTIONS);
    let _watch = alerts.watch("phone", Rights::default());
    alerts.look_github_now().await;
    assert!(
        github_alerts(&alerts).is_empty(),
        "the review done at GitHub is settled, not left amber"
    );
}

#[cfg(unix)]
#[tokio::test]
async fn switching_off_settles_every_alert_and_switching_on_starts_anew() {
    let dir = tempfile::tempdir().expect("temp dir");
    answers(dir.path(), STATUS, FAILING, NO_MENTIONS);
    let alerts = service(fake_gh(dir.path()));
    alerts
        .set_connection(GITHUB, true, &phone_list())
        .expect("on");
    let _watch = alerts.watch("phone", Rights::default());
    alerts.look_github_now().await;
    assert_eq!(github_alerts(&alerts).len(), 1);

    alerts.set_connection(GITHUB, false, &[]).expect("off");
    alerts.github_tick().await;
    alerts
        .set_connection(GITHUB, true, &phone_list())
        .expect("on again");
    assert!(
        github_alerts(&alerts).is_empty(),
        "what was settled by switching off is not back on switching on"
    );
    alerts.look_github_now().await;
    assert_eq!(github_alerts(&alerts).len(), 1, "the next look starts anew");
}

#[cfg(unix)]
#[tokio::test]
async fn signing_out_settles_every_alert() {
    let dir = tempfile::tempdir().expect("temp dir");
    answers(dir.path(), STATUS, FAILING, NO_MENTIONS);
    let alerts = service(fake_gh(dir.path()));
    alerts
        .set_connection(GITHUB, true, &phone_list())
        .expect("on");
    let _watch = alerts.watch("phone", Rights::default());
    alerts.look_github_now().await;
    assert_eq!(github_alerts(&alerts).len(), 1);

    answers(dir.path(), SIGNED_OUT, FAILING, NO_MENTIONS);
    alerts.look_github_now().await;
    assert!(github_alerts(&alerts).is_empty());
    assert_eq!(alerts.github_status(), Status::NotSignedIn);
}

#[cfg(unix)]
#[tokio::test]
async fn a_sign_in_that_worked_makes_the_next_look_due_at_once() {
    let dir = tempfile::tempdir().expect("temp dir");
    answers(dir.path(), STATUS, NOTHING, NO_MENTIONS);
    let alerts = service(fake_gh(dir.path()));
    alerts
        .set_connection(GITHUB, true, &phone_list())
        .expect("on");
    let _watch = alerts.watch("phone", Rights::default());
    alerts.look_github_now().await;
    let github = alerts.github();
    assert!(!github.look_due(), "a look was just made");

    github.start_sign_in().expect("started");
    let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
    while alerts.github_status() != Status::SignedIn("example-user".to_string()) {
        assert!(tokio::time::Instant::now() < deadline, "the sign-in ends");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert!(
        github.look_due(),
        "after a sign-in that worked, the next look is due at once"
    );
}

#[cfg(unix)]
#[tokio::test]
async fn a_changed_choice_or_project_counts_at_once_from_the_last_reading() {
    let dir = tempfile::tempdir().expect("temp dir");
    answers(dir.path(), STATUS, REVIEW, NO_MENTIONS);
    let alerts = service(fake_gh(dir.path()));
    alerts
        .set_connection(GITHUB, true, &phone_list())
        .expect("on");
    let _watch = alerts.watch("phone", Rights::default());
    alerts.look_github_now().await;
    let looks = alerts.github().looks();
    assert_eq!(github_alerts(&alerts).len(), 1);

    alerts.set_choice(GITHUB, "review", false).expect("saved");
    assert!(
        github_alerts(&alerts).is_empty(),
        "the choice counts at once"
    );
    alerts.set_choice(GITHUB, "review", true).expect("saved");
    assert_eq!(github_alerts(&alerts).len(), 1);
    alerts
        .set_projects(GITHUB, vec!["acme/tools".to_string()])
        .expect("saved");
    assert!(
        github_alerts(&alerts).is_empty(),
        "the project list counts at once"
    );
    assert_eq!(
        alerts.github().looks(),
        looks,
        "nothing was asked of GitHub again"
    );
}

#[cfg(unix)]
#[tokio::test]
async fn an_answer_with_data_beside_a_failure_is_used_and_a_failure_without_data_keeps_the_alerts()
{
    let dir = tempfile::tempdir().expect("temp dir");
    answers(dir.path(), STATUS, REVIEW, NO_MENTIONS);
    std::fs::write(dir.path().join("graph.exit"), "1").expect("exit");
    let alerts = service(fake_gh(dir.path()));
    alerts
        .set_connection(GITHUB, true, &phone_list())
        .expect("on");
    let _watch = alerts.watch("phone", Rights::default());
    alerts.look_github_now().await;
    assert_eq!(
        github_alerts(&alerts).len(),
        1,
        "the data stands beside the organization's error"
    );
    assert_eq!(
        alerts.github_status(),
        Status::SignedIn("example-user".to_string())
    );

    std::fs::write(dir.path().join("graph.json"), "not an answer").expect("graph");
    alerts.look_github_now().await;
    assert_eq!(
        github_alerts(&alerts).len(),
        1,
        "a failure keeps the last alerts"
    );
    assert_eq!(alerts.github_status(), Status::Failed);
}

#[cfg(unix)]
#[tokio::test]
async fn the_sign_in_state_is_only_checked_by_the_status_and_at_most_every_30_seconds() {
    let dir = tempfile::tempdir().expect("temp dir");
    answers(dir.path(), STATUS, NOTHING, NO_MENTIONS);
    let alerts = service(fake_gh(dir.path()));
    assert_eq!(alerts.github_status(), Status::Unknown);
    alerts.check_github_sign_in();
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    while alerts.github_status() != Status::SignedIn("example-user".to_string()) {
        assert!(tokio::time::Instant::now() < deadline, "the check ends");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    alerts.check_github_sign_in();
    tokio::time::sleep(Duration::from_millis(200)).await;
    let calls = std::fs::read_to_string(dir.path().join("calls.log")).expect("calls");
    assert_eq!(
        calls.matches("auth status --json hosts").count(),
        1,
        "{calls}"
    );
    assert!(
        !calls.contains("api graphql") && !calls.contains("api notifications"),
        "{calls}"
    );
}

#[tokio::test]
async fn a_device_of_the_list_watching_a_tile_of_github_keeps_github_in_use() {
    let dir = tempfile::tempdir().expect("temp dir");
    answers(dir.path(), STATUS, FAILING, NO_MENTIONS);
    let alerts = service(fake_gh(dir.path()));
    alerts
        .set_connection(GITHUB, true, &phone_list())
        .expect("on");
    let github = alerts.github();
    tick(&alerts, &github).await;
    assert_eq!(github.looks(), 0, "nobody watches: nothing is asked");

    let _tiles = alerts.watch_tiles(GITHUB, "phone");
    tick(&alerts, &github).await;
    assert_eq!(
        github.looks(),
        1,
        "a tile of GitHub's kind counts as a watch"
    );
}

#[tokio::test]
async fn a_device_outside_the_list_with_a_tile_asks_nothing() {
    let dir = tempfile::tempdir().expect("temp dir");
    answers(dir.path(), STATUS, FAILING, NO_MENTIONS);
    let alerts = service(fake_gh(dir.path()));
    alerts
        .set_connection(GITHUB, true, &["tablet".to_string()])
        .expect("on");
    let _tiles = alerts.watch_tiles(GITHUB, "phone");
    let github = alerts.github();
    tick(&alerts, &github).await;
    assert_eq!(
        github.looks(),
        0,
        "a device that is not in the list asks nothing"
    );
}

#[tokio::test]
async fn a_preview_on_this_pc_keeps_github_in_use_while_it_is_on_and_asks_nothing_while_off() {
    use crate::alerts::service::PREVIEW_WATCHER;
    let dir = tempfile::tempdir().expect("temp dir");
    answers(dir.path(), STATUS, FAILING, NO_MENTIONS);
    let alerts = service(fake_gh(dir.path()));
    let github = alerts.github();
    alerts
        .set_connection(GITHUB, false, &["tablet".to_string()])
        .expect("off");
    let _preview = alerts.watch_tiles(GITHUB, PREVIEW_WATCHER);
    tick(&alerts, &github).await;
    assert_eq!(github.looks(), 0, "off: nothing is asked for a preview");

    alerts
        .set_connection(GITHUB, true, &["tablet".to_string()])
        .expect("on");
    tick(&alerts, &github).await;
    assert_eq!(github.looks(), 1, "on: the preview counts as a watch");
}
