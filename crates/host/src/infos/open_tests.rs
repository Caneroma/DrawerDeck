//! The page an info tile opens on the PC, and the turn of the opener for each device. The
//! addresses are made from the checked project and the numbers of the runs only; the opener is
//! a stand-in program here, never a browser.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use super::{OpenTurns, address};
use crate::connections::github::projects::ProjectReading;
use crate::connections::github::runs::{Release, Run};
use crate::infos::values::{GithubState, GithubView};
use crate::macros::info::{InfoSpec, Shows};

fn spec(shows: Shows, project: Option<&str>, workflow: Option<&str>) -> InfoSpec {
    InfoSpec {
        shows,
        path: None,
        provider: None,
        period: None,
        date: None,
        zone: None,
        warn_over: None,
        interpreter: None,
        script: None,
        every: None,
        project: project.map(str::to_string),
        workflow: workflow.map(str::to_string),
    }
}

fn run(id: u64, path: &str, branch: &str, status: &str) -> Run {
    Run {
        id,
        name: "Release".into(),
        path: format!(".github/workflows/{path}"),
        event: "push".into(),
        head_branch: branch.into(),
        status: status.into(),
        conclusion: String::new(),
        run_number: 1,
        started_ms: 1_000,
        updated_ms: 1_000,
        title: "Publish".into(),
    }
}

fn view_with(runs: Vec<Run>, release: Option<Release>) -> GithubView {
    let reading = ProjectReading {
        project: "acme/drawer-shop".into(),
        read_at_ms: 1_000,
        runs,
        jobs: BTreeMap::new(),
        approvals: BTreeMap::new(),
        release,
    };
    GithubView {
        state: GithubState::SignedIn,
        runs: BTreeMap::from([("acme/drawer-shop".to_string(), reading)]),
        ..GithubView::default()
    }
}

#[test]
fn a_release_opens_its_counting_run_or_the_releases_page() {
    let view = view_with(
        vec![run(9002, "release.yml", "v0.3.0", "in_progress")],
        None,
    );
    let release = spec(Shows::Release, Some("acme/drawer-shop"), None);
    assert_eq!(
        address(&release, &view).as_deref(),
        Some("https://github.com/acme/drawer-shop/actions/runs/9002")
    );
    let none = view_with(Vec::new(), None);
    assert_eq!(
        address(&release, &none).as_deref(),
        Some("https://github.com/acme/drawer-shop/releases")
    );
}

#[test]
fn a_workflow_opens_its_newest_run_of_the_file_or_the_actions_page() {
    let view = view_with(
        vec![
            run(501, "lint.yml", "main", "completed"),
            run(502, "ci.yml", "main", "completed"),
        ],
        None,
    );
    let ci = spec(Shows::Workflow, Some("acme/drawer-shop"), Some("ci.yml"));
    assert_eq!(
        address(&ci, &view).as_deref(),
        Some("https://github.com/acme/drawer-shop/actions/runs/502")
    );
    let other = spec(Shows::Workflow, Some("acme/drawer-shop"), Some("docs.yml"));
    assert_eq!(
        address(&other, &view).as_deref(),
        Some("https://github.com/acme/drawer-shop/actions")
    );
}

#[test]
fn the_account_pages_and_the_tiles_without_a_page() {
    let view = view_with(Vec::new(), None);
    assert_eq!(
        address(&spec(Shows::Pulls, None, None), &view).as_deref(),
        Some("https://github.com/pulls")
    );
    assert_eq!(
        address(&spec(Shows::Reviews, None, None), &view).as_deref(),
        Some("https://github.com/pulls")
    );
    assert_eq!(
        address(&spec(Shows::Inbox, None, None), &view).as_deref(),
        Some("https://github.com/notifications")
    );
    assert_eq!(address(&spec(Shows::Disk, None, None), &view), None);
    assert_eq!(address(&spec(Shows::Meeting, None, None), &view), None);
}

#[test]
fn an_address_holds_only_the_checked_project_and_the_numbers() {
    let view = view_with(
        vec![run(9002, "release.yml", "v0.3.0", "in_progress")],
        None,
    );
    let hostile = spec(Shows::Release, Some("acme/drawer-shop/../x"), None);
    assert_eq!(address(&hostile, &view), None);
    let spaced = spec(Shows::Release, Some("acme/drawer shop"), None);
    assert_eq!(address(&spaced, &view), None);
}

#[test]
fn each_device_opens_at_most_once_in_two_seconds() {
    let turns = OpenTurns::default();
    let start = Instant::now();
    assert!(turns.take("phone", start));
    assert!(!turns.take("phone", start + Duration::from_secs(1)));
    assert!(turns.take("tablet", start + Duration::from_secs(1)));
    assert!(turns.take("phone", start + Duration::from_secs(2)));
}

/// A stand-in opener: `true` opens nothing and succeeds, `false` fails, a missing program fails.
struct Opener(&'static str);

impl crate::macros::MacroActions for Opener {
    fn press_chord(
        &self,
        _modifiers: &[deck_protocol::Modifier],
        _key: &str,
    ) -> Result<(), crate::input::InputError> {
        Ok(())
    }

    fn open_url_command(&self, _url: &str) -> (String, Vec<String>) {
        (self.0.to_string(), Vec::new())
    }
}

#[tokio::test]
async fn the_page_counts_as_opened_only_when_the_opener_hands_over_with_success() {
    assert!(
        crate::macros::service::open_website(&Opener("true"), "https://github.com/pulls").await
    );
    assert!(
        !crate::macros::service::open_website(&Opener("false"), "https://github.com/pulls").await
    );
    assert!(
        !crate::macros::service::open_website(
            &Opener("/nonexistent/opener"),
            "https://github.com/pulls"
        )
        .await
    );
}
