//! The values and rows of the GitHub tiles that show a project's runs, releases and workflows,
//! and of the pull requests, the inbox and the reviews. Invented projects and titles only.

use std::collections::BTreeMap;

use deck_protocol::{InfoKind, InfoTone};

use super::{inbox, pulls, release, reviews_with_rows, workflow};
use crate::connections::github::parse::{Checks, Graph, InboxItem, Pr};
use crate::connections::github::projects::ProjectReading;
use crate::connections::github::runs::{Job, Jobs, Release, Run};
use crate::infos::values::{GithubState, GithubView};

const PROJECT: &str = "acme/drawer-shop";
/// 2026-12-28 10:30 UTC.
const NOW: u64 = 1_798_452_000_000 + 30 * 60_000;
const MINUTE: u64 = 60_000;

fn run(
    id: u64,
    name: &str,
    file: &str,
    branch: &str,
    status: &str,
    conclusion: &str,
    started_min_ago: u64,
) -> Run {
    Run {
        id,
        name: name.into(),
        path: format!(".github/workflows/{file}"),
        event: "push".into(),
        head_branch: branch.into(),
        status: status.into(),
        conclusion: conclusion.into(),
        run_number: id % 1000,
        started_ms: NOW - started_min_ago * MINUTE,
        updated_ms: NOW - (started_min_ago.saturating_sub(4)) * MINUTE,
        title: format!("Publish {branch}"),
    }
}

fn job(name: &str, status: &str, conclusion: &str) -> Job {
    Job {
        name: name.into(),
        status: status.into(),
        conclusion: conclusion.into(),
    }
}

fn jobs(list: Vec<Job>) -> Jobs {
    Jobs {
        total: list.len() as u64,
        jobs: list,
    }
}

/// A project read now, with the given runs, the jobs of runs by id, and a release.
fn reading(
    runs: Vec<Run>,
    job_lists: Vec<(u64, Jobs)>,
    release: Option<Release>,
    read_at: u64,
) -> ProjectReading {
    ProjectReading {
        project: PROJECT.into(),
        read_at_ms: read_at,
        runs,
        jobs: job_lists.into_iter().collect::<BTreeMap<_, _>>(),
        approvals: BTreeMap::new(),
        release,
    }
}

fn view(reading: ProjectReading) -> GithubView {
    GithubView {
        state: GithubState::SignedIn,
        reading: None,
        projects: Vec::new(),
        runs: BTreeMap::from([(PROJECT.to_string(), reading)]),
        gone: Vec::new(),
    }
}

fn release_before() -> Option<Release> {
    Some(Release {
        tag: "v0.2.9".into(),
        published_ms: NOW - 60 * MINUTE,
    })
}

fn passed_run() -> (Run, Jobs) {
    let passed = run(
        8999,
        "Release",
        "release.yml",
        "0.2.9",
        "completed",
        "success",
        300,
    );
    let list = jobs(vec![
        job("build", "completed", "success"),
        job("test", "completed", "success"),
        job("sign", "completed", "success"),
        job("publish", "completed", "success"),
        job("notify", "completed", "success"),
    ]);
    (passed, list)
}

#[test]
fn a_release_that_builds_says_of_how_many_steps_the_last_passed_run_had() {
    let (passed, passed_jobs) = passed_run();
    let current = run(
        9002,
        "Release",
        "release.yml",
        "v0.3.0",
        "in_progress",
        "",
        4,
    );
    let current_jobs = jobs(vec![
        job("build", "completed", "success"),
        job("sign", "in_progress", ""),
    ]);
    let reading = reading(
        vec![current, passed],
        vec![(9002, current_jobs), (8999, passed_jobs)],
        release_before(),
        NOW,
    );
    let value = release(&view(reading), PROJECT, NOW, 0).expect("a reading");
    assert_eq!(value.value, "0.3.0");
    assert_eq!(value.line, "Building, 1 of 5");
    assert_eq!(value.tone, InfoTone::Running as i32);
    assert!((value.meter.unwrap() - 0.2).abs() < 1e-9);
    assert_eq!(value.rows_title, "drawer-shop 0.3.0");
    let rows: Vec<(&str, &str, i32)> = value
        .rows
        .iter()
        .map(|row| (row.title.as_str(), row.line.as_str(), row.tone))
        .collect();
    assert_eq!(
        rows,
        vec![
            ("build", "Passed", InfoTone::Good as i32),
            ("sign", "Running", InfoTone::Running as i32),
            ("test", "Not yet", InfoTone::Later as i32),
            ("publish", "Not yet", InfoTone::Later as i32),
            ("notify", "Not yet", InfoTone::Later as i32),
        ]
    );
    assert!(value.opens);
}

#[test]
fn a_release_without_a_passed_run_to_count_from_says_building_and_no_number() {
    let current = run(
        9002,
        "Release",
        "release.yml",
        "v0.3.0",
        "in_progress",
        "",
        4,
    );
    let reading = reading(
        vec![current],
        vec![(9002, jobs(vec![job("build", "in_progress", "")]))],
        release_before(),
        NOW,
    );
    let value = release(&view(reading), PROJECT, NOW, 0).expect("a reading");
    assert_eq!(value.line, "Building");
    assert_eq!(value.meter, None);
}

#[test]
fn a_release_that_waits_says_so_and_only_the_account_that_may_approve_is_asked_to_approve() {
    let (passed, passed_jobs) = passed_run();
    let waiting = run(9003, "Release", "release.yml", "v0.3.0", "waiting", "", 2);
    let mut reading = reading(
        vec![waiting, passed],
        vec![(8999, passed_jobs)],
        release_before(),
        NOW,
    );
    reading.approvals.insert(9003, true);
    let value = release(&view(reading.clone()), PROJECT, NOW, 0).expect("a reading");
    assert_eq!(value.line, "Waits for your approval");
    assert_eq!(value.tone, InfoTone::Waits as i32);
    assert_eq!(value.rows_hint, "Approve it on GitHub.");
    reading.approvals.insert(9003, false);
    let not_mine = release(&view(reading), PROJECT, NOW, 0).expect("a reading");
    assert_eq!(not_mine.line, "Waits for approval");
    assert_eq!(not_mine.rows_hint, "");
}

#[test]
fn a_failed_release_names_the_job_that_failed_and_a_public_one_says_how_long_ago() {
    let failed = run(
        9004,
        "Release",
        "release.yml",
        "v0.3.0",
        "completed",
        "failure",
        6,
    );
    let failed_jobs = jobs(vec![
        job("build", "completed", "success"),
        job("sign", "completed", "failure"),
    ]);
    let value = release(
        &view(reading(
            vec![failed],
            vec![(9004, failed_jobs)],
            release_before(),
            NOW,
        )),
        PROJECT,
        NOW,
        0,
    )
    .expect("a reading");
    assert_eq!(value.line, "Failed: sign");
    assert_eq!(value.tone, InfoTone::Failed as i32);

    let public = run(
        9005,
        "Release",
        "release.yml",
        "v0.3.0",
        "completed",
        "success",
        6,
    );
    let value = release(
        &view(reading(vec![public], Vec::new(), release_before(), NOW)),
        PROJECT,
        NOW,
        0,
    )
    .expect("a reading");
    assert_eq!(value.line, "Public, 1 h ago");
    assert_eq!(value.tone, InfoTone::Good as i32);
}

#[test]
fn a_run_older_than_the_latest_release_does_not_count_and_the_release_is_shown() {
    let old = run(
        8500,
        "Release",
        "release.yml",
        "0.2.8",
        "completed",
        "failure",
        9000,
    );
    let value = release(
        &view(reading(vec![old], Vec::new(), release_before(), NOW)),
        PROJECT,
        NOW,
        0,
    )
    .expect("a reading");
    assert_eq!(value.value, "0.2.9");
    assert_eq!(value.line, "Public, 1 h ago");
    assert_eq!(value.tone, InfoTone::Good as i32);
    assert!(value.rows.is_empty());
}

#[test]
fn no_release_at_all_says_no_release_yet_and_a_project_that_is_gone_says_not_found() {
    let value = release(
        &view(reading(Vec::new(), Vec::new(), None, NOW)),
        PROJECT,
        NOW,
        0,
    )
    .expect("a reading");
    assert_eq!(value.value, "");
    assert_eq!(value.line, "No release yet");
    assert_eq!(value.tone, InfoTone::Later as i32);
    let gone = GithubView {
        runs: BTreeMap::new(),
        gone: vec![PROJECT.to_string()],
        ..view(reading(Vec::new(), Vec::new(), None, NOW))
    };
    assert_eq!(
        release(&gone, PROJECT, NOW, 0).expect("a reading").line,
        "Not found"
    );
    let unread = GithubView {
        runs: BTreeMap::new(),
        ..view(reading(Vec::new(), Vec::new(), None, NOW))
    };
    assert_eq!(release(&unread, PROJECT, NOW, 0), None);
}

#[test]
fn an_old_reading_keeps_its_words_and_says_from_when() {
    let current = run(
        9002,
        "Release",
        "release.yml",
        "v0.3.0",
        "in_progress",
        "",
        4,
    );
    let value = release(
        &view(reading(
            vec![current],
            Vec::new(),
            release_before(),
            NOW - 11 * MINUTE,
        )),
        PROJECT,
        NOW,
        0,
    )
    .expect("a reading");
    assert_eq!(value.kind, InfoKind::Old as i32);
    assert_eq!(value.line, "From 10:19");
}

#[test]
fn a_workflow_says_its_newest_run_and_lists_the_last_five() {
    let runs: Vec<Run> = (0..6)
        .map(|n| {
            run(
                400 + n,
                "CI",
                "ci.yml",
                "main",
                if n == 0 { "in_progress" } else { "completed" },
                if n == 0 { "" } else { "success" },
                4 + n * 10,
            )
        })
        .collect();
    let value = workflow(
        &view(reading(runs, Vec::new(), None, NOW)),
        PROJECT,
        Some("ci.yml"),
        NOW,
        0,
    )
    .expect("a reading");
    assert_eq!(value.value, "Running, 4 min");
    assert_eq!(value.line, "CI");
    assert_eq!(value.tone, InfoTone::Running as i32);
    assert_eq!(value.rows.len(), 5);
    assert_eq!(value.rows[0].title, "#400 Publish main");
    assert_eq!(value.rows[0].line, "Running, 4 min");
    assert_eq!(value.rows[1].line, "Passed, 10 min ago");
}

#[test]
fn a_workflow_that_failed_names_its_job_and_one_file_is_not_another() {
    let failed = run(501, "Lint", "lint.yml", "main", "completed", "failure", 20);
    let view = view(reading(
        vec![failed],
        vec![(501, jobs(vec![job("lint", "completed", "failure")]))],
        None,
        NOW,
    ));
    let value = workflow(&view, PROJECT, Some("lint.yml"), NOW, 0).expect("a reading");
    assert_eq!(value.value, "Failed: lint");
    assert_eq!(value.tone, InfoTone::Failed as i32);
    let other = workflow(&view, PROJECT, Some("ci.yml"), NOW, 0).expect("a reading");
    assert_eq!(other.value, "No run yet");
}

fn pr(repo: &str, number: u64, checks: Checks) -> Pr {
    Pr {
        repo: repo.into(),
        number,
        title: format!("Fix {number}"),
        checks,
    }
}

fn graph_view(graph: Graph, projects: Vec<String>) -> GithubView {
    GithubView {
        state: GithubState::SignedIn,
        reading: Some((graph, NOW)),
        projects,
        runs: BTreeMap::new(),
        gone: Vec::new(),
    }
}

#[test]
fn my_pull_requests_count_their_checks_and_a_failed_one_is_red() {
    let graph = Graph {
        reviews: Vec::new(),
        mine: vec![
            pr(PROJECT, 1, Checks::Passed),
            pr(PROJECT, 2, Checks::Failed),
            pr(PROJECT, 3, Checks::Pending),
            pr("acme/other", 4, Checks::Passed),
        ],
        inbox: Vec::new(),
    };
    let value =
        pulls(&graph_view(graph.clone(), vec![PROJECT.into()]), NOW, 0, 2).expect("a reading");
    assert_eq!(value.value, "3 open");
    assert_eq!(value.line, "1 passed, 1 failed, 1 running");
    assert_eq!(value.tone, InfoTone::Failed as i32);
    let rows: Vec<(&str, &str)> = value
        .rows
        .iter()
        .map(|row| (row.title.as_str(), row.line.as_str()))
        .collect();
    assert_eq!(
        rows,
        vec![
            ("Fix 1", "drawer-shop, checks pass"),
            ("Fix 2", "drawer-shop, check failed"),
            ("Fix 3", "drawer-shop, checks running"),
        ]
    );
    assert_eq!(value.rows_title, "Pull requests");
    let none = pulls(&graph_view(Graph::default(), Vec::new()), NOW, 0, 2).expect("a reading");
    assert_eq!(none.value, "None open");
}

#[test]
fn the_inbox_counts_mentions_assignments_and_issues_of_the_chosen_projects() {
    let item = |repo: &str, title: &str, reason: &str| InboxItem {
        repo: repo.into(),
        title: title.into(),
        reason: reason.into(),
    };
    let graph = Graph {
        reviews: Vec::new(),
        mine: Vec::new(),
        inbox: vec![
            item(PROJECT, "Please look", "mention"),
            item(PROJECT, "Own it", "assign"),
            item("acme/other", "Elsewhere", "issue"),
        ],
    };
    let value =
        inbox(&graph_view(graph.clone(), vec![PROJECT.into()]), NOW, 0, 2).expect("a reading");
    assert_eq!(value.value, "2 new");
    assert_eq!(value.line, "Mentions and issues");
    assert_eq!(value.rows_title, "Issues and mentions");
    assert_eq!(value.rows.len(), 2);
    assert_eq!(value.rows[0].line, "drawer-shop, mentions you");
    assert_eq!(value.rows[1].line, "drawer-shop, assigned to you");
    let all = inbox(&graph_view(graph, Vec::new()), NOW, 0, 2).expect("a reading");
    assert_eq!(all.value, "3 new");
    let nothing = inbox(&graph_view(Graph::default(), Vec::new()), NOW, 0, 2).expect("a reading");
    assert_eq!(nothing.value, "Nothing new");
}

#[test]
fn the_inbox_on_a_one_wide_tile_shows_the_count_and_no_line() {
    let graph = Graph {
        reviews: Vec::new(),
        mine: Vec::new(),
        inbox: vec![InboxItem {
            repo: PROJECT.into(),
            title: "Please look".into(),
            reason: "mention".into(),
        }],
    };
    let value = inbox(&graph_view(graph, vec![PROJECT.into()]), NOW, 0, 1).expect("a reading");
    assert_eq!(value.value, "1 new");
    assert_eq!(value.line, "");
}

#[test]
fn the_reviews_keep_their_count_and_get_a_row_for_each_one() {
    let graph = Graph {
        reviews: vec![
            pr(PROJECT, 12, Checks::None),
            pr("acme/other", 13, Checks::None),
        ],
        mine: Vec::new(),
        inbox: Vec::new(),
    };
    let value =
        reviews_with_rows(&graph_view(graph, vec![PROJECT.into()]), NOW, 0, 2).expect("a reading");
    assert_eq!(value.value, "1");
    assert_eq!(value.rows.len(), 1);
    assert_eq!(value.rows[0].line, "drawer-shop, waits for you");
    assert_eq!(value.rows[0].tone, InfoTone::Waits as i32);
}

#[test]
fn the_reviews_wait_when_one_waits_and_are_later_when_none_does() {
    let waiting = Graph {
        reviews: vec![pr(PROJECT, 12, Checks::None)],
        mine: Vec::new(),
        inbox: Vec::new(),
    };
    let value = reviews_with_rows(&graph_view(waiting, vec![PROJECT.into()]), NOW, 0, 2)
        .expect("a reading");
    assert_eq!(value.tone, InfoTone::Waits as i32);
    let none = Graph {
        reviews: vec![pr("acme/other", 13, Checks::None)],
        mine: Vec::new(),
        inbox: Vec::new(),
    };
    let value =
        reviews_with_rows(&graph_view(none, vec![PROJECT.into()]), NOW, 0, 2).expect("a reading");
    assert_eq!(value.value, "0");
    assert_eq!(value.tone, InfoTone::Later as i32);
}

#[test]
fn a_list_holds_at_most_ten_rows() {
    let graph = Graph {
        reviews: Vec::new(),
        mine: (1..=12).map(|n| pr(PROJECT, n, Checks::Passed)).collect(),
        inbox: Vec::new(),
    };
    let value = pulls(&graph_view(graph, Vec::new()), NOW, 0, 2).expect("a reading");
    assert_eq!(value.rows.len(), 10);
    assert_eq!(value.value, "12 open");
}

#[test]
fn a_skipped_run_and_an_unversioned_one_that_ended_well_do_not_count_when_there_is_a_release() {
    let skipped = run(
        9010,
        "Release",
        "release.yml",
        "v0.3.0",
        "completed",
        "skipped",
        3,
    );
    let unversioned = run(
        9011,
        "Release",
        "release.yml",
        "main",
        "completed",
        "success",
        3,
    );
    let value = release(
        &view(reading(
            vec![skipped, unversioned],
            Vec::new(),
            release_before(),
            NOW,
        )),
        PROJECT,
        NOW,
        0,
    )
    .expect("a reading");
    assert_eq!(value.value, "0.2.9");
    assert_eq!(value.line, "Public, 1 h ago");
}

#[test]
fn a_run_that_ended_well_without_a_release_is_done_and_a_cancelled_one_is_stopped() {
    let done = run(
        9012,
        "Release",
        "release.yml",
        "main",
        "completed",
        "success",
        5,
    );
    let value = release(
        &view(reading(vec![done], Vec::new(), None, NOW)),
        PROJECT,
        NOW,
        0,
    )
    .expect("a reading");
    assert_eq!(value.value, "Release");
    assert_eq!(value.line, "Done, 1 min ago");
    let cancelled = run(
        9013,
        "Release",
        "release.yml",
        "v0.3.0",
        "completed",
        "cancelled",
        6,
    );
    let value = release(
        &view(reading(vec![cancelled], Vec::new(), release_before(), NOW)),
        PROJECT,
        NOW,
        0,
    )
    .expect("a reading");
    assert_eq!(value.line, "Stopped");
    assert_eq!(value.tone, InfoTone::Later as i32);
}

#[test]
fn the_failed_job_is_the_first_that_failed_or_timed_out_then_the_first_that_did_not_pass() {
    let failed = run(
        9014,
        "Release",
        "release.yml",
        "v0.3.0",
        "completed",
        "failure",
        6,
    );
    let listed = jobs(vec![
        job("build", "completed", "success"),
        job("test", "completed", "timed_out"),
        job("sign", "completed", "failure"),
    ]);
    let value = release(
        &view(reading(
            vec![failed],
            vec![(9014, listed)],
            release_before(),
            NOW,
        )),
        PROJECT,
        NOW,
        0,
    )
    .expect("a reading");
    assert_eq!(value.line, "Failed: test");
    let cancelled = run(
        9015,
        "Release",
        "release.yml",
        "v0.3.0",
        "completed",
        "failure",
        6,
    );
    let listed = jobs(vec![
        job("build", "completed", "success"),
        job("deploy", "completed", "cancelled"),
    ]);
    let value = release(
        &view(reading(
            vec![cancelled],
            vec![(9015, listed)],
            release_before(),
            NOW,
        )),
        PROJECT,
        NOW,
        0,
    )
    .expect("a reading");
    assert_eq!(value.line, "Failed: deploy");
}

#[test]
fn a_job_that_waits_says_for_your_approval_only_when_this_account_may_approve() {
    let waiting = run(9016, "Release", "release.yml", "v0.3.0", "waiting", "", 2);
    let listed = jobs(vec![job("publish", "waiting", "")]);
    let mut reading = reading(vec![waiting], vec![(9016, listed)], release_before(), NOW);
    let words = |reading: &ProjectReading| {
        release(&view(reading.clone()), PROJECT, NOW, 0)
            .expect("a reading")
            .rows[0]
            .line
            .clone()
    };
    assert_eq!(words(&reading), "Waits for approval");
    reading.approvals.insert(9016, true);
    assert_eq!(words(&reading), "Waits for your approval");
}

#[test]
fn on_a_one_wide_tile_pulls_show_the_count_and_the_worst_part_and_reviews_wait_for_you() {
    let graph = Graph {
        reviews: vec![pr(PROJECT, 12, Checks::None), pr(PROJECT, 13, Checks::None)],
        mine: vec![
            pr(PROJECT, 1, Checks::Passed),
            pr(PROJECT, 2, Checks::Failed),
        ],
        inbox: Vec::new(),
    };
    let view = graph_view(graph, vec![PROJECT.into()]);
    let pulls_narrow = pulls(&view, NOW, 0, 1).expect("a reading");
    assert_eq!(
        (pulls_narrow.value.as_str(), pulls_narrow.line.as_str()),
        ("2", "1 failed")
    );
    let reviews_narrow = reviews_with_rows(&view, NOW, 0, 1).expect("a reading");
    assert_eq!(
        (reviews_narrow.value.as_str(), reviews_narrow.line.as_str()),
        ("2", "wait for you")
    );
    let one = graph_view(
        Graph {
            reviews: vec![pr(PROJECT, 12, Checks::None)],
            mine: Vec::new(),
            inbox: Vec::new(),
        },
        vec![PROJECT.into()],
    );
    assert_eq!(
        reviews_with_rows(&one, NOW, 0, 1).expect("a reading").line,
        "waits for you"
    );
}
