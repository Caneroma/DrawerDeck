//! The reading of one project with a fake `gh` in a temp folder, from invented names: a release
//! that waits, a finished run of the same workflow, a missing release, a gone project, a broken
//! answer and the rate limit. The real `gh` is never run.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use super::{
    MOST_PROJECTS, PROJECT_EVERY, RUN_EVERY, ReadError, due, interval, read_project, round_of,
};
use crate::connections::github::Github;
use crate::connections::github::runs::Phase;
use crate::connections::github::state::Problem;

const RUNS: &str = r#"{"workflow_runs": [
  {"id": 9001, "name": "Release", "path": ".github/workflows/release.yml", "event": "push",
   "head_branch": "v0.3.0", "status": "waiting", "conclusion": "", "run_number": 41,
   "run_started_at": "2026-12-28T10:00:00Z", "updated_at": "2026-12-28T10:05:00Z",
   "display_title": "Publish 0.3.0"},
  {"id": 8999, "name": "Release", "path": ".github/workflows/release.yml", "event": "push",
   "head_branch": "0.2.9", "status": "completed", "conclusion": "success", "run_number": 40,
   "run_started_at": "2026-12-27T10:00:00Z", "updated_at": "2026-12-27T10:20:00Z",
   "display_title": "Release 0.2.9"}]}"#;
const RELEASE: &str = r#"{"tag_name": "v0.2.9", "published_at": "2026-12-27T10:21:00Z"}"#;
const JOBS: &str = r#"{"total_count": 2, "jobs": [
  {"name": "build", "status": "completed", "conclusion": "success"},
  {"name": "sign", "status": "queued", "conclusion": null}]}"#;
const PENDING: &str =
    r#"[{"environment": {"name": "production"}, "current_user_can_approve": true}]"#;

/// A fake `gh` whose answers are the files of `dir`: `<key>.json` is the answer and
/// `<key>.err` (when there) makes the call fail with that text. Every call is logged.
#[cfg(unix)]
fn fake_gh(dir: &Path) -> PathBuf {
    let d = dir.display();
    let script = format!(
        "#!/bin/sh\n\
         echo \"$*\" >> \"{d}/calls.log\"\n\
         case \"$*\" in\n\
           \"api repos/acme/site/actions/runs?per_page=30 --jq\"*) key=runs ;;\n\
           \"api repos/acme/site/releases/latest --jq\"*) key=release ;;\n\
           \"api repos/acme/site/actions/runs/9001/jobs --jq\"*) key=jobs ;;\n\
           \"api repos/acme/site/actions/runs/8999/jobs --jq\"*) key=jobs-old ;;\n\
           \"api repos/acme/site/actions/runs/9001/pending_deployments --jq\"*) key=pending ;;\n\
           *) cat \"{d}/unfiltered.json\" ;;\n\
         esac\n\
         if [ -f \"{d}/$key.err\" ]; then cat \"{d}/$key.err\" >&2; exit 1; fi\n\
         cat \"{d}/$key.json\"\n"
    );
    let path = dir.join("gh");
    crate::connections::github::test_program::write_program(&path, &script);
    path
}

/// A folder with the fixtures of a project that has a release waiting.
#[cfg(unix)]
fn project_dir() -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("a temp folder");
    for (name, text) in [
        ("runs.json", RUNS),
        ("release.json", RELEASE),
        ("jobs.json", JOBS),
        ("jobs-old.json", JOBS),
        ("pending.json", PENDING),
    ] {
        std::fs::write(dir.path().join(name), text).expect("written");
    }
    dir
}

fn calls(dir: &Path) -> Vec<String> {
    std::fs::read_to_string(dir.join("calls.log"))
        .unwrap_or_default()
        .lines()
        .map(str::to_string)
        .collect()
}

#[cfg(unix)]
#[tokio::test]
async fn a_project_reads_its_runs_release_jobs_and_approval() {
    let dir = project_dir();
    let program = fake_gh(dir.path());
    let reading = read_project(&program, "acme/site", 1_000)
        .await
        .expect("read");
    assert_eq!(reading.project, "acme/site");
    assert_eq!(reading.read_at_ms, 1_000);
    assert_eq!(reading.runs.len(), 2);
    assert_eq!(reading.runs[0].phase(), Phase::Waiting);
    assert_eq!(
        reading.release.as_ref().map(|r| r.tag.as_str()),
        Some("v0.2.9")
    );
    assert_eq!(reading.approvals.get(&9001), Some(&true));
    assert_eq!(reading.jobs_of(9001).map(|jobs| jobs.total), Some(2));
    assert_eq!(reading.jobs_of(8999).map(|jobs| jobs.total), Some(2));
    assert!(reading.busy());
    assert_eq!(
        calls(dir.path()).len(),
        5,
        "runs, release, two job lists and one approval, nothing more"
    );
}

#[cfg(unix)]
#[tokio::test]
async fn a_project_with_no_release_has_none_and_a_failed_jobs_list_is_skipped() {
    let dir = project_dir();
    std::fs::write(dir.path().join("release.err"), "gh: Not Found (HTTP 404)").unwrap();
    std::fs::remove_file(dir.path().join("jobs-old.json")).unwrap();
    let program = fake_gh(dir.path());
    let reading = read_project(&program, "acme/site", 0).await.expect("read");
    assert_eq!(reading.release, None);
    assert_eq!(reading.jobs_of(8999), None);
    assert!(reading.jobs_of(9001).is_some());
}

#[cfg(unix)]
#[tokio::test]
async fn a_gone_project_is_gone_and_a_broken_answer_fails() {
    let dir = project_dir();
    std::fs::write(dir.path().join("runs.err"), "gh: Not Found (HTTP 404)").unwrap();
    let program = fake_gh(dir.path());
    assert_eq!(
        read_project(&program, "acme/site", 0).await,
        Err(ReadError::Gone)
    );

    let broken = project_dir();
    std::fs::write(broken.path().join("runs.json"), "{ not json").unwrap();
    let program = fake_gh(broken.path());
    assert_eq!(
        read_project(&program, "acme/site", 0).await,
        Err(ReadError::Failed(Problem::Failed))
    );
}

#[cfg(unix)]
#[tokio::test]
async fn the_rate_limit_says_too_often_and_nothing_is_read_for_a_name_that_is_not_one() {
    let dir = project_dir();
    std::fs::write(dir.path().join("runs.err"), "API rate limit exceeded").unwrap();
    let program = fake_gh(dir.path());
    assert_eq!(
        read_project(&program, "acme/site", 0).await,
        Err(ReadError::Failed(Problem::TooOften))
    );
    let other = project_dir();
    let program = fake_gh(other.path());
    assert_eq!(
        read_project(&program, "acme site", 0).await,
        Err(ReadError::Failed(Problem::Failed))
    );
    assert!(calls(other.path()).is_empty(), "a bad name asks nothing");
}

#[test]
fn a_project_is_due_every_thirty_seconds_while_a_run_goes_and_every_three_minutes_otherwise() {
    let start = Instant::now();
    let busy = interval(true, false);
    assert_eq!(busy, RUN_EVERY);
    assert!(due(None, busy, start));
    assert!(!due(Some(start), busy, start + Duration::from_secs(29)));
    assert!(due(Some(start), busy, start + RUN_EVERY));
    assert!(!due(
        Some(start),
        interval(false, false),
        start + Duration::from_secs(120)
    ));
    assert!(due(
        Some(start),
        interval(false, false),
        start + PROJECT_EVERY
    ));
    // After a failed read the next one waits three minutes, also while a run was going.
    assert_eq!(interval(true, true), PROJECT_EVERY);
    assert!(!due(
        Some(start),
        interval(true, true),
        start + Duration::from_secs(60)
    ));
}

#[test]
fn a_round_reads_each_project_once_and_at_most_eight() {
    let many: Vec<String> = (0..12).map(|n| format!("acme/site-{n}")).collect();
    let round = round_of(&many);
    assert_eq!(round.len(), MOST_PROJECTS);
    assert_eq!(round[0], "acme/site-0");
    let twice = vec![
        "acme/a".to_string(),
        "acme/a".to_string(),
        "acme/b".to_string(),
    ];
    assert_eq!(
        round_of(&twice),
        vec!["acme/a".to_string(), "acme/b".to_string()]
    );
}

#[cfg(unix)]
#[tokio::test]
async fn a_round_keeps_each_reading_and_a_gone_project_has_none() {
    use crate::connections::github::Github;
    let dir = project_dir();
    let github = Github::new(Some(fake_gh(dir.path())));
    let projects = vec!["acme/site".to_string()];
    github.look_projects(&projects, 5_000).await;
    let readings = github.project_readings();
    assert_eq!(readings.get("acme/site").map(|r| r.read_at_ms), Some(5_000));
    assert_eq!(calls(dir.path()).len(), 5);
    // Read a moment ago and busy: nothing is asked again before 30 seconds.
    github.look_projects(&projects, 6_000).await;
    assert_eq!(calls(dir.path()).len(), 5);

    std::fs::write(dir.path().join("runs.err"), "gh: Not Found (HTTP 404)").unwrap();
    let gone = Github::new(Some(fake_gh(dir.path())));
    gone.look_projects(&projects, 7_000).await;
    assert!(gone.project_readings().is_empty());
}

/// A run list as large as GitHub's answer for a busy project: about 370 KB without the filter.
#[cfg(unix)]
fn real_size_runs() -> String {
    let pad = "x".repeat(400);
    let runs: Vec<String> = (0..900)
        .map(|n| format!(r#"{{"id": {n}, "name": "CI", "pad": "{pad}"}}"#))
        .collect();
    format!(r#"{{"workflow_runs": [{}]}}"#, runs.join(","))
}

#[cfg(unix)]
#[tokio::test]
async fn the_question_asks_only_the_fields_read_so_a_real_size_list_is_not_too_large() {
    let dir = project_dir();
    std::fs::write(dir.path().join("unfiltered.json"), real_size_runs()).unwrap();
    let program = fake_gh(dir.path());
    // Without the filter the answer is over the call's limit: that is what the question avoids.
    let unfiltered = crate::connections::github::cli::run(
        &program,
        &["api", "repos/acme/site/actions/runs?per_page=30"],
    )
    .await;
    assert_eq!(
        unfiltered
            .err()
            .map(|error| matches!(error, crate::connections::github::cli::CliError::TooLarge)),
        Some(true)
    );
    // The reader's question carries the filter, and its answer reads.
    let reading = read_project(&program, "acme/site", 0).await.expect("read");
    assert_eq!(reading.runs.len(), 2);
    let unfiltered = calls(dir.path())
        .iter()
        .filter(|call| !call.contains("--jq"))
        .count();
    assert_eq!(
        unfiltered, 1,
        "only the deliberate unfiltered question has no filter"
    );
}

#[cfg(unix)]
#[tokio::test]
async fn a_limit_ends_the_round_and_a_failed_read_waits_three_minutes() {
    let dir = project_dir();
    std::fs::write(dir.path().join("runs.err"), "API rate limit exceeded").unwrap();
    let github = Github::new(Some(fake_gh(dir.path())));
    let projects = ["acme/site".to_string(), "acme/other".to_string()];
    github.look_projects(&projects, 0).await;
    assert_eq!(
        calls(dir.path()).len(),
        1,
        "the round ends at the limit: the other project is not asked"
    );
    // The failed project is due again only after three minutes: an immediate look asks only the
    // project that was never read, and that one is asked now.
    github.look_projects(&projects, 0).await;
    let asked = calls(dir.path());
    assert_eq!(asked.len(), 2);
    assert!(asked[1].contains("acme/other"), "{asked:?}");
}
