//! `gh` is run with an explicit argument list, a cleaned environment, and a time and a size
//! limit. These tests use a fake `gh` in a temp folder: a shell script, never the real tool.

#[cfg(unix)]
use std::path::{Path, PathBuf};
#[cfg(unix)]
use std::time::Duration;

#[cfg(unix)]
use super::{CliError, find_in, run_with};
#[cfg(unix)]
use crate::connections::github::test_program::write_program;

#[cfg(unix)]
fn fake(dir: &Path, body: &str) -> PathBuf {
    let path = dir.join("gh");
    write_program(&path, &format!("#!/bin/sh\n{body}\n"));
    path
}

#[cfg(unix)]
#[tokio::test]
async fn the_answer_comes_back_and_the_tool_runs_without_prompts_or_colour() {
    let dir = tempfile::tempdir().expect("temp dir");
    let gh = fake(dir.path(), r#"echo "$GH_PROMPT_DISABLED $NO_COLOR $*""#);
    let text = run_with(&gh, &["api", "user"], Duration::from_secs(5), 1024)
        .await
        .expect("runs");
    assert_eq!(text.trim(), "1 1 api user");
}

#[cfg(unix)]
#[tokio::test]
async fn a_failure_is_an_exit_with_its_code_and_its_text_stays_in_the_error() {
    let dir = tempfile::tempdir().expect("temp dir");
    let gh = fake(dir.path(), r#"echo "not logged in" >&2; exit 4"#);
    match run_with(&gh, &["auth", "status"], Duration::from_secs(5), 1024).await {
        Err(CliError::Exit { code, stderr, .. }) => {
            assert_eq!(code, Some(4));
            assert!(stderr.contains("not logged in"));
        }
        other => panic!("expected an exit, got {other:?}"),
    }
}

#[cfg(unix)]
#[tokio::test]
async fn an_answer_over_the_size_limit_is_stopped() {
    let dir = tempfile::tempdir().expect("temp dir");
    let gh = fake(dir.path(), "head -c 5000 /dev/zero | tr '\\0' 'a'");
    assert_eq!(
        run_with(&gh, &["api"], Duration::from_secs(5), 1000).await,
        Err(CliError::TooLarge)
    );
}

#[cfg(unix)]
#[tokio::test]
async fn a_tool_that_takes_too_long_is_killed() {
    let dir = tempfile::tempdir().expect("temp dir");
    let gh = fake(dir.path(), "sleep 30");
    let started = std::time::Instant::now();
    assert_eq!(
        run_with(&gh, &["api"], Duration::from_millis(300), 1024).await,
        Err(CliError::TimedOut)
    );
    assert!(
        started.elapsed() < Duration::from_secs(10),
        "killed, not waited for"
    );
}

#[cfg(unix)]
#[test]
fn the_tool_is_found_on_the_path_and_only_as_a_file() {
    use std::os::unix::fs::PermissionsExt;
    let one = tempfile::tempdir().expect("temp dir");
    let two = tempfile::tempdir().expect("temp dir");
    let found = fake(two.path(), "true");
    let path = std::env::join_paths([one.path(), two.path()]).expect("joined");
    assert_eq!(find_in(Some(&path)), Some(found.clone()));
    std::fs::set_permissions(&found, std::fs::Permissions::from_mode(0o644)).expect("mode");
    assert_eq!(
        find_in(Some(&path)),
        None,
        "a file that cannot run is not the tool"
    );
    assert_eq!(find_in(None), None);
}

#[cfg(unix)]
#[tokio::test]
async fn a_long_error_text_does_not_hold_the_call_until_its_time_is_over() {
    let dir = tempfile::tempdir().expect("temp dir");
    let gh = fake(
        dir.path(),
        "head -c 200000 /dev/zero | tr '\\0' 'e' >&2\nexit 1",
    );
    let started = std::time::Instant::now();
    let outcome = run_with(&gh, &["api"], Duration::from_secs(8), 1024).await;
    assert!(matches!(outcome, Err(CliError::Exit { .. })), "{outcome:?}");
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "the tool ends, not the time limit"
    );
}

#[cfg(unix)]
#[tokio::test]
async fn the_answer_kept_beside_a_failure_is_never_shown_in_debug() {
    let dir = tempfile::tempdir().expect("temp dir");
    let gh = fake(dir.path(), r#"echo '{"data":{"secret-marker":1}}'; exit 1"#);
    let outcome = run_with(&gh, &["api"], Duration::from_secs(5), 1024).await;
    let debug = format!("{outcome:?}");
    assert!(!debug.contains("secret-marker"), "{debug}");
    match outcome {
        Err(CliError::Exit { stdout, .. }) => assert!(stdout.0.contains("secret-marker")),
        other => panic!("expected an exit, got {other:?}"),
    }
}
