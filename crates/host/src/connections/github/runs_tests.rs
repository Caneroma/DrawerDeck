//! The readers of the actions, releases and workflows of GitHub, from invented fixtures in the
//! shapes `gh api` answers with.

use super::*;

const RUNS: &str = r#"{"total_count": 3, "workflow_runs": [
  {"id": 9001, "name": "Release", "path": ".github/workflows/release.yml", "event": "push",
   "head_branch": "v0.3.0", "status": "waiting", "conclusion": null, "run_number": 41,
   "run_started_at": "2026-12-28T10:00:00Z", "updated_at": "2026-12-28T10:05:00Z",
   "display_title": "Publish 0.3.0"},
  {"id": 9000, "name": "CI", "path": ".github/workflows/ci.yml", "event": "push",
   "head_branch": "main", "status": "completed", "conclusion": "failure", "run_number": 118,
   "run_started_at": "2026-12-28T09:00:00Z", "updated_at": "2026-12-28T09:12:00Z",
   "display_title": "Fix the parser"},
  {"id": 8999, "name": "Release", "path": ".github/workflows/release.yml", "event": "release",
   "head_branch": "0.2.9", "status": "completed", "conclusion": "success", "run_number": 40,
   "run_started_at": "2026-12-27T10:00:00Z", "updated_at": "2026-12-27T10:20:00Z",
   "display_title": "Release 0.2.9"}
]}"#;

#[test]
fn runs_keep_their_ids_states_times_and_titles() {
    let runs = parse_runs(RUNS).expect("the runs read");
    assert_eq!(runs.len(), 3);
    let first = &runs[0];
    assert_eq!(first.id, 9001);
    assert_eq!(first.name, "Release");
    assert_eq!(first.path, ".github/workflows/release.yml");
    assert_eq!(first.status, "waiting");
    assert_eq!(first.conclusion, "");
    assert_eq!(first.head_branch, "v0.3.0");
    assert_eq!(first.run_number, 41);
    assert_eq!(first.title, "Publish 0.3.0");
    assert_eq!(
        first.started_ms,
        parse_time("2026-12-28T10:00:00Z").unwrap()
    );
    assert_eq!(runs[1].conclusion, "failure");
}

#[test]
fn a_run_with_a_missing_id_is_left_out_and_a_broken_answer_is_an_error() {
    let text = r#"{"workflow_runs": [{"name": "x"}, {"id": 5, "name": "Ok", "status": "queued"}]}"#;
    let runs = parse_runs(text).expect("the good one reads");
    assert_eq!(runs.iter().map(|run| run.id).collect::<Vec<_>>(), vec![5]);
    assert_eq!(parse_runs("not json"), Err(ParseError::Shape));
    assert_eq!(parse_runs(r#"{"other": []}"#), Err(ParseError::Shape));
}

#[test]
fn jobs_keep_their_order_and_the_total_count() {
    let text = r#"{"total_count": 3, "jobs": [
      {"name": "build", "status": "completed", "conclusion": "success"},
      {"name": "sign", "status": "completed", "conclusion": "failure"},
      {"name": "publish", "status": "queued", "conclusion": null}]}"#;
    let jobs = parse_jobs(text).expect("the jobs read");
    assert_eq!(jobs.total, 3);
    assert_eq!(
        jobs.jobs
            .iter()
            .map(|job| (job.name.as_str(), job.status.as_str()))
            .collect::<Vec<_>>(),
        vec![
            ("build", "completed"),
            ("sign", "completed"),
            ("publish", "queued")
        ]
    );
    assert_eq!(jobs.jobs[1].conclusion, "failure");
    assert_eq!(parse_jobs("[]"), Err(ParseError::Shape));
}

#[test]
fn approval_is_asked_of_the_pending_deployments_by_the_account() {
    let may = r#"[{"environment": {"name": "production"}, "current_user_can_approve": true}]"#;
    let may_not = r#"[{"environment": {"name": "production"}, "current_user_can_approve": false}]"#;
    assert_eq!(parse_approval(may), Ok(true));
    assert_eq!(parse_approval(may_not), Ok(false));
    assert_eq!(parse_approval("[]"), Ok(false));
    assert_eq!(parse_approval("{}"), Err(ParseError::Shape));
}

#[test]
fn the_latest_release_keeps_its_tag_and_its_time() {
    let release =
        parse_release(r#"{"tag_name": "v0.2.9", "published_at": "2026-12-27T10:21:00Z"}"#)
            .expect("the release reads");
    assert_eq!(release.tag, "v0.2.9");
    assert_eq!(
        release.published_ms,
        parse_time("2026-12-27T10:21:00Z").unwrap()
    );
    assert_eq!(
        parse_release(r#"{"tag_name": "v1"}"#),
        Err(ParseError::Shape)
    );
}

#[test]
fn only_workflows_under_github_workflows_are_the_person_s() {
    let text = r#"{"workflows": [
      {"name": "CI", "path": ".github/workflows/ci.yml", "state": "active"},
      {"name": "Mirror", "path": "other/mirror.yml", "state": "active"},
      {"name": "Pages", "path": ".github/workflows/pages.yaml", "state": "disabled_manually"}]}"#;
    let workflows = parse_workflows(text).expect("the workflows read");
    assert_eq!(
        workflows
            .iter()
            .map(|w| (w.name.as_str(), w.file.as_str(), w.state.as_str()))
            .collect::<Vec<_>>(),
        vec![
            ("CI", "ci.yml", "active"),
            ("Pages", "pages.yaml", "disabled_manually")
        ]
    );
}

#[test]
fn times_are_read_as_utc_milliseconds_and_a_bad_one_is_none() {
    assert_eq!(parse_time("1970-01-01T00:00:01Z"), Some(1_000));
    assert_eq!(parse_time("2026-12-28T10:00:00Z"), Some(1_798_452_000_000));
    assert_eq!(parse_time("2026-02-30T10:00:00Z"), None);
    assert_eq!(parse_time("yesterday"), None);
}

#[test]
fn a_version_is_read_from_the_branch_or_the_title_without_its_v() {
    assert_eq!(version_of("v1.2.3", "ignored"), "1.2.3");
    assert_eq!(version_of("1.2", "ignored"), "1.2");
    assert_eq!(version_of("main", "Publish the build"), "Publish the build");
    assert_eq!(version_of("v1.2.3-rc", "Publish"), "Publish");
    let long = "t".repeat(80);
    assert_eq!(version_of("main", &long).chars().count(), 60);
}

#[test]
fn a_release_run_is_one_whose_workflow_or_file_says_release_or_publish_or_came_from_a_release() {
    let runs = parse_runs(RUNS).unwrap();
    let flags: Vec<bool> = runs.iter().map(is_release_run).collect();
    assert_eq!(flags, vec![true, false, true]);
    let shout = parse_runs(r#"{"workflow_runs": [{"id": 1, "name": "PUBLISH docs", "path": ".github/workflows/docs.yml"}]}"#).unwrap();
    assert!(is_release_run(&shout[0]));
    let by_file = parse_runs(r#"{"workflow_runs": [{"id": 2, "name": "Build", "path": ".github/workflows/Release-build.yml"}]}"#).unwrap();
    assert!(is_release_run(&by_file[0]));
}

#[test]
fn a_run_is_going_waiting_or_done_by_its_status() {
    let runs = parse_runs(RUNS).unwrap();
    assert_eq!(runs[0].phase(), Phase::Waiting);
    assert_eq!(runs[1].phase(), Phase::Done);
    let queued = parse_runs(r#"{"workflow_runs": [{"id": 3, "status": "in_progress"}]}"#).unwrap();
    assert_eq!(queued[0].phase(), Phase::Running);
}

#[test]
fn an_alert_is_named_by_the_short_project_name_and_the_version_or_the_workflow() {
    let runs = parse_runs(RUNS).unwrap();
    assert_eq!(
        alert_name("acme/drawer-shop", &runs[0]),
        "drawer-shop 0.3.0"
    );
    let no_version = parse_runs(r#"{"workflow_runs": [{"id": 4, "name": "CI", "head_branch": "main", "display_title": "Tidy"}]}"#).unwrap();
    assert_eq!(
        alert_name("acme/drawer-shop", &no_version[0]),
        "drawer-shop CI"
    );
    assert!(is_version("v1.2"));
    assert!(!is_version("v1.2-rc"));
}
