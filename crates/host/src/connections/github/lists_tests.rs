//! The two lists the window offers for the GitHub tiles: the projects of the account and the
//! workflows of one project. Invented names; a fake `gh` in a temp folder, never the real one.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use super::{MOST_PROJECTS, fresh, parse_project_list};
use crate::connections::github::Github;
use crate::connections::github::parse::ParseError;
use crate::connections::github::state::Problem;
use crate::connections::github::test_program::write_program;

const REPOS: &str = r#"{"data": {"viewer": {"repositories": {"nodes": [
  {"nameWithOwner": "acme/drawer-shop", "isArchived": false,
   "latestRelease": {"tagName": "v0.2.9", "publishedAt": "2026-12-27T10:21:00Z"}},
  {"nameWithOwner": "acme/old-site", "isArchived": true, "latestRelease": null},
  {"nameWithOwner": "river/notes", "isArchived": false, "latestRelease": null}]}}}}"#;

#[test]
fn the_projects_keep_their_order_and_their_latest_release_and_archived_ones_are_left_out() {
    let list = parse_project_list(REPOS).expect("the list reads");
    let names: Vec<&str> = list.iter().map(|entry| entry.project.as_str()).collect();
    assert_eq!(names, vec!["acme/drawer-shop", "river/notes"]);
    assert_eq!(list[0].release_tag.as_deref(), Some("v0.2.9"));
    assert_eq!(list[0].release_ms, Some(1_798_366_860_000));
    assert_eq!(list[1].release_tag, None);
    assert_eq!(
        parse_project_list(r#"{"data": {}}"#),
        Err(ParseError::Shape)
    );
    assert_eq!(parse_project_list("not json"), Err(ParseError::Shape));
}

#[test]
fn at_most_sixty_projects_are_kept() {
    let nodes: Vec<String> = (0..70)
        .map(|n| format!(r#"{{"nameWithOwner": "acme/site-{n}", "isArchived": false, "latestRelease": null}}"#))
        .collect();
    let text = format!(
        r#"{{"data": {{"viewer": {{"repositories": {{"nodes": [{}]}}}}}}}}"#,
        nodes.join(",")
    );
    let list = parse_project_list(&text).expect("the list reads");
    assert_eq!(list.len(), MOST_PROJECTS);
    assert_eq!(MOST_PROJECTS, 60);
}

#[test]
fn a_list_is_kept_for_five_minutes_and_asked_again_after() {
    let start = Instant::now();
    assert!(fresh(start, start + Duration::from_secs(299)));
    assert!(!fresh(start, start + Duration::from_secs(300)));
}

/// A fake `gh` that answers the question for the projects and the workflows of one project,
/// and logs each call.
#[cfg(unix)]
fn fake_gh(dir: &Path) -> PathBuf {
    let d = dir.display();
    let script = format!(
        "#!/bin/sh\n\
         echo \"$*\" >> \"{d}/calls.log\"\n\
         case \"$*\" in\n\
           \"api graphql\"*) cat \"{d}/repos.json\" ;;\n\
           \"api repos/acme/drawer-shop/actions/workflows --jq\"*) cat \"{d}/workflows.json\" ;;\n\
           *) echo 'unexpected call' >&2; exit 2 ;;\n\
         esac\n"
    );
    let path = dir.join("gh");
    write_program(&path, &script);
    path
}

#[cfg(unix)]
fn calls(dir: &Path) -> usize {
    std::fs::read_to_string(dir.join("calls.log"))
        .unwrap_or_default()
        .lines()
        .count()
}

#[cfg(unix)]
#[tokio::test]
async fn the_lists_are_asked_once_and_kept_and_a_workflow_list_takes_only_the_person_s_files() {
    let dir = tempfile::tempdir().expect("a temp folder");
    std::fs::write(dir.path().join("repos.json"), REPOS).unwrap();
    std::fs::write(
        dir.path().join("workflows.json"),
        r#"{"workflows": [
          {"name": "CI", "path": ".github/workflows/ci.yml", "state": "active"},
          {"name": "Mirror", "path": "other/mirror.yml", "state": "active"}]}"#,
    )
    .unwrap();
    let github = Github::new(Some(fake_gh(dir.path())));
    let projects = github.project_list().await.expect("the projects");
    assert_eq!(projects.len(), 2);
    assert_eq!(github.project_list().await.expect("kept").len(), 2);
    assert_eq!(
        calls(dir.path()),
        1,
        "a second ask within five minutes is answered from the kept list"
    );

    let workflows = github
        .workflow_list("acme/drawer-shop")
        .await
        .expect("the workflows");
    assert_eq!(
        workflows
            .iter()
            .map(|w| w.file.as_str())
            .collect::<Vec<_>>(),
        vec!["ci.yml"]
    );
    assert_eq!(calls(dir.path()), 2);
    assert_eq!(
        github.workflow_list("acme/drawer shop").await,
        Err(Problem::Failed),
        "a name that is not owner/name is not asked"
    );
    assert_eq!(calls(dir.path()), 2);
}
