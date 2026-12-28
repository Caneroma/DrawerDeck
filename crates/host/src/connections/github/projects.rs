//! One project's actions and latest release, read with `gh` for the info tiles and the
//! approval alerts: its runs, the jobs of the runs the tiles show, who may approve a waiting
//! run, and the latest release. Each project is read one call after another, at most
//! `MOST_PROJECTS` of them. It only reads.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::time::{Duration, Instant};

use super::cli::{self, CliError};
use super::runs::{self, Jobs, Phase, Release, Run};
use super::state::{Problem, problem_of};
use crate::connections::handle::valid_project;

/// How long after a read of a project the next one is due, when none of its runs goes on, and
/// after a failed read (whatever the runs were).
pub const PROJECT_EVERY: Duration = Duration::from_secs(3 * 60);
/// How long after a read the next one is due, while one of its runs is queued, running or waiting.
pub const RUN_EVERY: Duration = Duration::from_secs(30);
/// The most projects that are read in one round.
pub const MOST_PROJECTS: usize = 8;
/// The most jobs lists are asked for in one reading.
const MOST_JOB_LISTS: usize = 6;
/// The most waiting runs whose approval is asked for in one reading.
const MOST_APPROVALS: usize = 3;
/// The most runs of one workflow path whose jobs are the newest ones read.
const MOST_PATHS: usize = 4;

/// What one read of a project holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectReading {
    pub project: String,
    /// The PC's time of the read.
    pub read_at_ms: u64,
    /// The newest runs, newest first, as GitHub lists them.
    pub runs: Vec<Run>,
    /// The jobs of the runs the tiles show, by run id.
    pub jobs: BTreeMap<u64, Jobs>,
    /// Each waiting run's id, and whether this account may approve it.
    pub approvals: BTreeMap<u64, bool>,
    /// The latest release; none when the project has none.
    pub release: Option<Release>,
}

impl ProjectReading {
    /// Whether one of the runs queued, runs or waits now: the project is then read every
    /// `RUN_EVERY` instead of `PROJECT_EVERY`.
    pub fn busy(&self) -> bool {
        self.runs.iter().any(|run| run.phase() != Phase::Done)
    }

    /// The jobs of a run, when they were read.
    pub fn jobs_of(&self, run: u64) -> Option<&Jobs> {
        self.jobs.get(&run)
    }
}

/// Why a project could not be read: it is gone (not found), or a call failed for a reason.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadError {
    Gone,
    Failed(Problem),
}

/// How long after its last read a project is due again: 30 seconds while one of its runs goes
/// on and the last read worked, else 3 minutes.
pub fn interval(busy: bool, failed: bool) -> Duration {
    if busy && !failed {
        RUN_EVERY
    } else {
        PROJECT_EVERY
    }
}

/// Whether a project read at `last` is due at `now`, `every` after it.
pub fn due(last: Option<Instant>, every: Duration, now: Instant) -> bool {
    last.is_none_or(|at| now.saturating_duration_since(at) >= every)
}

/// The projects read in one round: the first `MOST_PROJECTS` of them, each once, in order.
pub fn round_of(projects: &[String]) -> Vec<String> {
    let mut seen = BTreeSet::new();
    projects
        .iter()
        .filter(|project| seen.insert(project.as_str()))
        .take(MOST_PROJECTS)
        .cloned()
        .collect()
}

/// Reads one project with `gh`: its runs, the latest release, the jobs of the runs the tiles
/// show and the approvals of the waiting ones. A project that is not `owner/name` is not read.
pub async fn read_project(
    program: &Path,
    project: &str,
    now_ms: u64,
) -> Result<ProjectReading, ReadError> {
    if !valid_project(project) {
        return Err(ReadError::Failed(Problem::Failed));
    }
    let runs_text = call(
        program,
        &format!("repos/{project}/actions/runs?per_page=30"),
        runs::RUNS_JQ,
    )
    .await
    .map_err(|error| match error {
        CliError::Exit { stderr, .. } if is_not_found(&stderr) => ReadError::Gone,
        other => ReadError::Failed(problem_of(&other)),
    })?;
    let runs = runs::parse_runs(&runs_text).map_err(|_| ReadError::Failed(Problem::Failed))?;

    let release = match call(
        program,
        &format!("repos/{project}/releases/latest"),
        runs::RELEASE_JQ,
    )
    .await
    {
        Ok(text) => {
            Some(runs::parse_release(&text).map_err(|_| ReadError::Failed(Problem::Failed))?)
        }
        Err(CliError::Exit { stderr, .. }) if is_not_found(&stderr) => None,
        Err(error) => return Err(ReadError::Failed(problem_of(&error))),
    };

    let mut jobs = BTreeMap::new();
    for run in job_runs(&runs).into_iter().take(MOST_JOB_LISTS) {
        let text = call(
            program,
            &format!("repos/{project}/actions/runs/{}/jobs", run.id),
            runs::JOBS_JQ,
        )
        .await;
        if let Some(list) = text.ok().and_then(|text| runs::parse_jobs(&text).ok()) {
            jobs.insert(run.id, list);
        }
    }

    let mut approvals = BTreeMap::new();
    let waiting = runs.iter().filter(|run| run.phase() == Phase::Waiting);
    for run in waiting.take(MOST_APPROVALS) {
        let text = call(
            program,
            &format!(
                "repos/{project}/actions/runs/{}/pending_deployments",
                run.id
            ),
            runs::PENDING_JQ,
        )
        .await;
        if let Some(may) = text.ok().and_then(|text| runs::parse_approval(&text).ok()) {
            approvals.insert(run.id, may);
        }
    }

    Ok(ProjectReading {
        project: project.to_string(),
        read_at_ms: now_ms,
        runs,
        jobs,
        approvals,
        release,
    })
}

/// The runs whose jobs are asked: the newest run of each workflow path (the first
/// `MOST_PATHS` paths), the newest release run, and the last successful run of the release's
/// workflow, which gives the count of steps of a release that is going.
fn job_runs(runs: &[Run]) -> Vec<&Run> {
    let mut paths = BTreeSet::new();
    let mut out: Vec<&Run> = Vec::new();
    for run in runs {
        if paths.len() < MOST_PATHS && paths.insert(run.path.as_str()) {
            out.push(run);
        }
    }
    if let Some(release) = runs.iter().find(|run| runs::is_release_run(run)) {
        if !out.iter().any(|run| run.id == release.id) {
            out.push(release);
        }
        let last_passed = runs.iter().find(|run| {
            run.path == release.path && run.phase() == Phase::Done && run.conclusion == "success"
        });
        if let Some(passed) =
            last_passed.filter(|passed| !out.iter().any(|run| run.id == passed.id))
        {
            out.push(passed);
        }
    }
    out
}

/// One call of `gh api`: the path of the answer, filtered by `jq` on GitHub's side.
async fn call(program: &Path, path: &str, jq: &str) -> Result<String, CliError> {
    cli::run(program, &["api", path, "--jq", jq]).await
}

/// Whether the failure's words say the thing is not there (HTTP 404).
fn is_not_found(stderr: &str) -> bool {
    stderr.contains("HTTP 404") || stderr.contains("Not Found")
}

#[cfg(all(test, unix))]
#[path = "projects_tests.rs"]
mod tests;
