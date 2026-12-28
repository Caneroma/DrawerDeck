//! The values and rows of the GitHub tiles that show a project's runs, releases and workflows,
//! and of the pull requests, the inbox and the reviews. Pure: the reads, the clock and the
//! offset come in as arguments. A number is only one that was read; a count of steps comes
//! from the last passed run of the same workflow, and without one the words say "Building".

use deck_protocol::{InfoKind, InfoRow, InfoTone, InfoValue};

use super::values::{
    GITHUB_OLD_AFTER_MS, GithubState, GithubView, ago, chosen, clock, no_answer, reading, reviews,
    toned,
};
use crate::connections::github::parse::{Checks, Graph, InboxItem, Pr};
use crate::connections::github::projects::ProjectReading;
use crate::connections::github::runs::{self, Job, Jobs, Phase, Run};

/// The most rows an info tile lists.
pub const MOST_ROWS: usize = 10;
/// The most runs a workflow tile lists.
const MOST_RUNS: usize = 5;
const MINUTE_MS: u64 = 60_000;

/// The newest run of a release that counts. A run counts when its workflow says release or
/// publish, or it came from a release, and it was not skipped. With a release, it must start
/// after the release or be of its version, and a run that ended well counts only with a
/// version (a release workflow that runs at every push is not a release).
pub fn release_run(reading: &ProjectReading) -> Option<&Run> {
    reading
        .runs
        .iter()
        .find(|run| counts_as_release(reading, run))
}

fn counts_as_release(reading: &ProjectReading, run: &Run) -> bool {
    if !runs::is_release_run(run) || run.conclusion == "skipped" {
        return false;
    }
    let Some(release) = &reading.release else {
        return true;
    };
    let version = runs::is_version(&run.head_branch);
    let same = version
        && runs::version_of(&run.head_branch, &run.title) == release.tag.trim_start_matches('v');
    let newer = run.started_ms > release.published_ms;
    let ended_well = run.phase() == Phase::Done && run.conclusion == "success";
    (newer || same) && (version || !ended_well)
}

/// The newest run of a workflow file; of any workflow when no file is named.
pub fn workflow_run<'a>(reading: &'a ProjectReading, file: Option<&str>) -> Option<&'a Run> {
    reading.runs.iter().find(|run| in_workflow(run, file))
}

fn in_workflow(run: &Run, file: Option<&str>) -> bool {
    file.is_none_or(|file| run.path == format!(".github/workflows/{file}"))
}

/// The last passed run of the same workflow as `run`, before it: the count of its steps.
fn passed_run<'a>(reading: &'a ProjectReading, run: &Run) -> Option<&'a Run> {
    reading.runs.iter().find(|other| {
        other.path == run.path
            && other.id != run.id
            && other.phase() == Phase::Done
            && other.conclusion == "success"
    })
}

/// What a project's tile reads: the project's reading, or the value to show instead (the
/// words of why there is none; none while nothing is read yet).
#[allow(clippy::large_enum_variant)]
enum Look<'a> {
    Read(&'a ProjectReading),
    Shown(Option<InfoValue>),
}

fn project_look<'a>(view: &'a GithubView, project: &str, now_ms: u64) -> Look<'a> {
    if view.gone.iter().any(|gone| gone == project) {
        return Look::Shown(Some(no_answer("Not found", now_ms)));
    }
    match view.state {
        GithubState::NotLookedAt => Look::Shown(None),
        GithubState::NotSignedIn => Look::Shown(Some(no_answer("Not signed in", now_ms))),
        GithubState::SignedIn | GithubState::Failed => match view.runs.get(project) {
            Some(reading) => Look::Read(reading),
            None if view.state == GithubState::Failed => {
                Look::Shown(Some(no_answer("No answer", now_ms)))
            }
            None => Look::Shown(None),
        },
    }
}

/// The value of a project's tile: old, from the time of its read, when that is long ago.
fn finish(value: InfoValue, read_at_ms: u64, now_ms: u64, offset_secs: i32) -> InfoValue {
    if now_ms.saturating_sub(read_at_ms) >= GITHUB_OLD_AFTER_MS {
        InfoValue {
            kind: InfoKind::Old as i32,
            line: format!("From {}", clock(read_at_ms, offset_secs)),
            at_ms: read_at_ms,
            ..value
        }
    } else {
        InfoValue {
            kind: InfoKind::Ok as i32,
            at_ms: read_at_ms,
            ..value
        }
    }
}

/// A value of words, read at `at_ms`.
fn words(text: &str, line: String, tone: InfoTone, at_ms: u64) -> InfoValue {
    toned(
        reading(text.to_string(), line, None, false, at_ms, InfoKind::Ok),
        tone,
    )
}

fn row(title: &str, line: &str, tone: InfoTone) -> InfoRow {
    InfoRow {
        title: title.to_string(),
        line: line.to_string(),
        tone: tone as i32,
        ..Default::default()
    }
}

/// The project's name without its owner: `drawer-shop` for `acme/drawer-shop`.
fn short(project: &str) -> &str {
    project.rsplit('/').next().unwrap_or(project)
}

/// What a job says, and its colour. A job that waits says "Waits for your approval" only when
/// this account may approve the run; otherwise "Waits for approval".
fn job_words(status: &str, conclusion: &str, may_approve: bool) -> (&'static str, InfoTone) {
    match status {
        "waiting" if may_approve => ("Waits for your approval", InfoTone::Waits),
        "waiting" => ("Waits for approval", InfoTone::Waits),
        "completed" => match conclusion {
            "success" => ("Passed", InfoTone::Good),
            "skipped" => ("Skipped", InfoTone::Later),
            _ => ("Failed", InfoTone::Failed),
        },
        _ => ("Running", InfoTone::Running),
    }
}

/// "Failed: <job>" for the first job that failed or timed out; when none did, for the first
/// job that did not pass at all. "Failed" when no job is listed.
fn failed_words(jobs: Option<&Jobs>) -> String {
    let failed = |job: &&Job| matches!(job.conclusion.as_str(), "failure" | "timed_out");
    let did_not_pass = |job: &&Job| {
        !job.conclusion.is_empty() && job.conclusion != "success" && job.conclusion != "skipped"
    };
    let failing = jobs.and_then(|jobs| {
        jobs.jobs
            .iter()
            .find(failed)
            .or_else(|| jobs.jobs.iter().find(did_not_pass))
    });
    match failing {
        Some(job) => format!("Failed: {}", job.name),
        None => "Failed".to_string(),
    }
}

/// The words of a run that is waiting for approval, by whether this account may approve it.
fn approval_words(reading: &ProjectReading, run: &Run) -> &'static str {
    if reading.approvals.get(&run.id) == Some(&true) {
        "Waits for your approval"
    } else {
        "Waits for approval"
    }
}

/// How long a run has been going: "4 min", "2 h".
fn lasted(started_ms: u64, now_ms: u64) -> String {
    let minutes = now_ms.saturating_sub(started_ms) / MINUTE_MS;
    if minutes < 60 {
        format!("{} min", minutes.max(1))
    } else {
        format!("{} h", minutes / 60)
    }
}

/// What a run says now, and its colour: going, waiting, passed, stopped or failed.
fn run_words(reading: &ProjectReading, run: &Run, now_ms: u64) -> (String, InfoTone) {
    match run.phase() {
        Phase::Running => (
            format!("Running, {}", lasted(run.started_ms, now_ms)),
            InfoTone::Running,
        ),
        Phase::Waiting => (approval_words(reading, run).to_string(), InfoTone::Waits),
        Phase::Done => match run.conclusion.as_str() {
            "success" => (
                format!("Passed, {}", ago(run.updated_ms, now_ms)),
                InfoTone::Good,
            ),
            "cancelled" => ("Stopped".to_string(), InfoTone::Later),
            "skipped" => ("Skipped".to_string(), InfoTone::Later),
            _ => (failed_words(reading.jobs_of(run.id)), InfoTone::Failed),
        },
    }
}

/// The rows of a release run: its jobs in their order, then the jobs of the last passed run
/// that are not there yet, "Not yet".
fn release_rows(reading: &ProjectReading, run: &Run) -> Vec<InfoRow> {
    let mut rows = Vec::new();
    let mut listed: Vec<&str> = Vec::new();
    let may_approve = reading.approvals.get(&run.id) == Some(&true);
    if let Some(jobs) = reading.jobs_of(run.id) {
        for job in &jobs.jobs {
            let (line, tone) = job_words(&job.status, &job.conclusion, may_approve);
            rows.push(row(&job.name, line, tone));
            listed.push(job.name.as_str());
        }
    }
    if let Some(jobs) = passed_run(reading, run).and_then(|passed| reading.jobs_of(passed.id)) {
        for job in jobs
            .jobs
            .iter()
            .filter(|job| !listed.contains(&job.name.as_str()))
        {
            rows.push(row(&job.name, "Not yet", InfoTone::Later));
        }
    }
    rows.truncate(MOST_ROWS);
    rows
}

/// The value of a release run that counts, and its rows.
fn release_words(reading: &ProjectReading, run: &Run, now_ms: u64) -> InfoValue {
    // A run without a version shows its workflow's name, never a commit's title.
    let version = if runs::is_version(&run.head_branch) {
        runs::version_of(&run.head_branch, &run.title)
    } else {
        run.name.clone()
    };
    let jobs = reading.jobs_of(run.id);
    let (line, tone, meter) = match run.phase() {
        Phase::Waiting => (
            approval_words(reading, run).to_string(),
            InfoTone::Waits,
            None,
        ),
        Phase::Running => {
            let done = jobs.map_or(0, |jobs| {
                jobs.jobs
                    .iter()
                    .filter(|job| job.status == "completed")
                    .count()
            });
            let total = passed_run(reading, run)
                .and_then(|passed| reading.jobs_of(passed.id))
                .map(|jobs| jobs.total as usize)
                .filter(|total| *total > 0);
            let listed = jobs.map_or(0, |jobs| jobs.jobs.len());
            match total {
                Some(total) if listed <= total => (
                    format!("Building, {done} of {total}"),
                    InfoTone::Running,
                    Some((done as f64 / total as f64).clamp(0.0, 1.0)),
                ),
                _ => ("Building".to_string(), InfoTone::Running, None),
            }
        }
        // "Public" only when the release exists; a run that ended well without one is done.
        Phase::Done if run.conclusion == "success" => match &reading.release {
            Some(release) => (
                format!("Public, {}", ago(release.published_ms, now_ms)),
                InfoTone::Good,
                None,
            ),
            None => (
                format!("Done, {}", ago(run.updated_ms, now_ms)),
                InfoTone::Good,
                None,
            ),
        },
        Phase::Done if run.conclusion == "cancelled" => {
            ("Stopped".to_string(), InfoTone::Later, None)
        }
        Phase::Done => (failed_words(jobs), InfoTone::Failed, None),
    };
    let project = reading.project.as_str();
    let mut value = toned(reading_with(version, line, meter, reading.read_at_ms), tone);
    value.rows = release_rows(reading, run);
    value.rows_title = format!("{} {}", short(project), value.value);
    if run.phase() == Phase::Waiting && reading.approvals.get(&run.id) == Some(&true) {
        value.rows_hint = "Approve it on GitHub.".to_string();
    }
    value.opens = true;
    value
}

fn reading_with(text: String, line: String, meter: Option<f64>, at_ms: u64) -> InfoValue {
    reading(text, line, meter, false, at_ms, InfoKind::Ok)
}

/// The release of a project: its version, and what it says now: building (with the count of
/// steps when the last passed run had them), waiting, failed (with the job) or public, with
/// the rows of its jobs. Without a counting run, the latest release says it is public.
pub fn release(
    view: &GithubView,
    project: &str,
    now_ms: u64,
    offset_secs: i32,
) -> Option<InfoValue> {
    let reading = match project_look(view, project, now_ms) {
        Look::Read(reading) => reading,
        Look::Shown(words) => return words,
    };
    let value = match release_run(reading) {
        Some(run) => release_words(reading, run, now_ms),
        None => match &reading.release {
            Some(release) => {
                let mut value = toned(
                    reading_with(
                        release.tag.trim_start_matches('v').to_string(),
                        format!("Public, {}", ago(release.published_ms, now_ms)),
                        None,
                        reading.read_at_ms,
                    ),
                    InfoTone::Good,
                );
                value.opens = true;
                value
            }
            None => {
                let mut value = words(
                    "",
                    "No release yet".to_string(),
                    InfoTone::Later,
                    reading.read_at_ms,
                );
                value.opens = true;
                value
            }
        },
    };
    Some(finish(value, reading.read_at_ms, now_ms, offset_secs))
}

/// The newest run of a workflow file (of any file when none is named): what it says, and the
/// last five runs as rows. "No run yet" when there is none.
pub fn workflow(
    view: &GithubView,
    project: &str,
    file: Option<&str>,
    now_ms: u64,
    offset_secs: i32,
) -> Option<InfoValue> {
    let reading = match project_look(view, project, now_ms) {
        Look::Read(reading) => reading,
        Look::Shown(words) => return words,
    };
    let listed: Vec<&Run> = reading
        .runs
        .iter()
        .filter(|run| in_workflow(run, file))
        .take(MOST_RUNS)
        .collect();
    let name = listed
        .first()
        .map(|run| run.name.clone())
        .or_else(|| file.map(str::to_string))
        .unwrap_or_else(|| "Workflow".to_string());
    let mut value = match listed.first() {
        None => words("No run yet", name, InfoTone::Later, reading.read_at_ms),
        Some(newest) => {
            let (text, tone) = run_words(reading, newest, now_ms);
            let mut value = words(&text, name.clone(), tone, reading.read_at_ms);
            value.rows = listed
                .iter()
                .map(|run| {
                    let (line, tone) = run_words(reading, run, now_ms);
                    row(&format!("#{} {}", run.run_number, run.title), &line, tone)
                })
                .collect();
            value.rows_title = name;
            value
        }
    };
    value.opens = true;
    Some(finish(value, reading.read_at_ms, now_ms, offset_secs))
}

/// The GitHub reading of the tiles that list the account's own items, with the words of its
/// state: none while nothing is read, "Not signed in", "No answer" for a failed look without
/// a reading; otherwise what `shown` makes, old after `GITHUB_OLD_AFTER_MS`.
fn github_shown(
    view: &GithubView,
    now_ms: u64,
    offset_secs: i32,
    shown: impl Fn(&Graph, &[String]) -> InfoValue,
) -> Option<InfoValue> {
    match view.state {
        GithubState::NotLookedAt => None,
        GithubState::NotSignedIn => Some(no_answer("Not signed in", now_ms)),
        GithubState::SignedIn | GithubState::Failed => {
            let Some((graph, at_ms)) = &view.reading else {
                return match view.state {
                    GithubState::Failed => Some(no_answer("No answer", now_ms)),
                    _ => None,
                };
            };
            Some(finish(
                shown(graph, &view.projects),
                *at_ms,
                now_ms,
                offset_secs,
            ))
        }
    }
}

/// My open pull requests in the chosen projects: how many, and their checks in words. A failed
/// check sets the red tone; a running one the running tone. Each one is a row.
pub fn pulls(view: &GithubView, now_ms: u64, offset_secs: i32, wide: u32) -> Option<InfoValue> {
    github_shown(view, now_ms, offset_secs, |graph, projects| {
        let mine: Vec<&Pr> = graph
            .mine
            .iter()
            .filter(|pr| chosen(projects, &pr.repo))
            .collect();
        if mine.is_empty() {
            return toned(
                reading(
                    "None open".into(),
                    String::new(),
                    None,
                    false,
                    0,
                    InfoKind::Ok,
                ),
                InfoTone::Later,
            );
        }
        let count = |checks: Checks| mine.iter().filter(|pr| pr.checks == checks).count();
        let (passed, failed, running) = (
            count(Checks::Passed),
            count(Checks::Failed),
            count(Checks::Pending),
        );
        let mut parts = Vec::new();
        if passed > 0 {
            parts.push(format!("{passed} passed"));
        }
        if failed > 0 {
            parts.push(format!("{failed} failed"));
        }
        if running > 0 {
            parts.push(format!("{running} running"));
        }
        let line = if parts.is_empty() {
            "No checks".to_string()
        } else {
            parts.join(", ")
        };
        let tone = if failed > 0 {
            InfoTone::Failed
        } else if running > 0 {
            InfoTone::Running
        } else if passed > 0 {
            InfoTone::Good
        } else {
            InfoTone::Later
        };
        // On a 1 by 1 tile the value is the number and the line is the part that needs a look.
        let (text, line) = if wide >= 2 {
            (format!("{} open", mine.len()), line)
        } else {
            let worst = if failed > 0 {
                format!("{failed} failed")
            } else if running > 0 {
                format!("{running} running")
            } else if passed > 0 {
                format!("{passed} passed")
            } else {
                "No checks".to_string()
            };
            (mine.len().to_string(), worst)
        };
        let mut value = toned(reading(text, line, None, failed > 0, 0, InfoKind::Ok), tone);
        value.rows = mine
            .iter()
            .take(MOST_ROWS)
            .map(|pr| {
                let (words, tone) = check_words(pr.checks);
                row(&pr.title, &format!("{}, {words}", short(&pr.repo)), tone)
            })
            .collect();
        value.rows_title = "Pull requests".to_string();
        value.opens = true;
        value
    })
}

/// What the checks of a pull request say, and their colour.
fn check_words(checks: Checks) -> (&'static str, InfoTone) {
    match checks {
        Checks::Failed => ("check failed", InfoTone::Failed),
        Checks::Passed => ("checks pass", InfoTone::Good),
        Checks::Pending => ("checks running", InfoTone::Running),
        Checks::None => ("no checks", InfoTone::Later),
    }
}

/// The unread mentions, assignments and issues of the chosen projects: how many are new, and a
/// row for each one.
pub fn inbox(view: &GithubView, now_ms: u64, offset_secs: i32, wide: u32) -> Option<InfoValue> {
    github_shown(view, now_ms, offset_secs, |graph, projects| {
        let items: Vec<&InboxItem> = graph
            .inbox
            .iter()
            .filter(|item| chosen(projects, &item.repo))
            .collect();
        if items.is_empty() {
            return words("Nothing new", String::new(), InfoTone::Later, 0);
        }
        let asks = items.iter().any(|item| {
            item.reason == "mention" || item.reason == "assign" || item.reason == "team_mention"
        });
        let tone = if asks {
            InfoTone::Waits
        } else {
            InfoTone::Later
        };
        let mut value = toned(
            reading(
                format!("{} new", items.len()),
                // On a 1 wide tile the name takes two lines, so the line stays out.
                if wide >= 2 {
                    "Mentions and issues".into()
                } else {
                    String::new()
                },
                None,
                false,
                0,
                InfoKind::Ok,
            ),
            tone,
        );
        value.rows = items
            .iter()
            .take(MOST_ROWS)
            .map(|item| {
                let (words, tone) = match item.reason.as_str() {
                    "mention" => ("mentions you", InfoTone::Waits),
                    "team_mention" => ("mentions your team", InfoTone::Waits),
                    "assign" => ("assigned to you", InfoTone::Waits),
                    _ => ("issue", InfoTone::Later),
                };
                row(
                    &item.title,
                    &format!("{}, {words}", short(&item.repo)),
                    tone,
                )
            })
            .collect();
        value.rows_title = "Issues and mentions".to_string();
        value.opens = true;
        value
    })
}

/// The reviews asked for, as `reviews` counts them, with a row for each one in the chosen
/// projects.
pub fn reviews_with_rows(
    view: &GithubView,
    now_ms: u64,
    offset_secs: i32,
    wide: u32,
) -> Option<InfoValue> {
    let mut value = reviews(view, now_ms, offset_secs)?;
    if wide < 2 && !value.value.is_empty() {
        // On a 1 by 1 tile: "2" and "wait for you", "1" and "waits for you". A word that says
        // why there is no count stays as it is.
        value.line = if value.value == "1" {
            "waits for you".to_string()
        } else {
            "wait for you".to_string()
        };
    }
    if let Some((graph, _)) = &view.reading {
        value.rows = graph
            .reviews
            .iter()
            .filter(|pr| chosen(&view.projects, &pr.repo))
            .take(MOST_ROWS)
            .map(|pr| {
                row(
                    &pr.title,
                    &format!("{}, waits for you", short(&pr.repo)),
                    InfoTone::Waits,
                )
            })
            .collect();
        value.rows_title = "Reviews".to_string();
        value.opens = true;
    }
    Some(value)
}

#[cfg(test)]
#[path = "project_values_tests.rs"]
mod tests;
