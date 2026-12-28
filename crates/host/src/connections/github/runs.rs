//! Reads the answers of GitHub's actions, releases and workflows: the runs of a project, the
//! jobs of a run, who may approve a waiting run, the latest release and the workflows. Pure;
//! the shapes are those of `gh api`. A value that is not there is skipped, a broken answer
//! is an error. Nothing of an answer is shown as it is: `values` makes the words.

use serde_json::Value;

use super::parse::ParseError;
use crate::connections::calendar::civil;

/// The most characters of a run's title that is kept for a version.
pub const TITLE_CHARS: usize = 60;

/// What `gh api --jq` keeps of each answer: only the fields the readers use. The whole answers
/// are far larger than the limit of a call (a project's runs are about 370 KB), so the filter
/// is part of the question, never a step after it.
pub const RUNS_JQ: &str = "{workflow_runs: [.workflow_runs[] | {id, name, path, event, head_branch, status, conclusion, run_number, run_started_at, updated_at, display_title}]}";
/// The jobs of a run: how many there are, and each one's name, status and conclusion.
pub const JOBS_JQ: &str = "{total_count, jobs: [.jobs[] | {name, status, conclusion}]}";
/// The latest release: its tag and when it was published.
pub const RELEASE_JQ: &str = "{tag_name, published_at}";
/// The workflows of a project: name, file path and state.
pub const WORKFLOWS_JQ: &str = "{workflows: [.workflows[] | {name, path, state}]}";
/// Whether each pending deployment lets this account approve.
pub const PENDING_JQ: &str = "[.[] | {current_user_can_approve}]";
/// The unread notifications, with what the inbox and the mentions read of them.
pub const NOTIFICATIONS_JQ: &str = "[.[] | {id, reason, subject: {type: .subject.type, title: .subject.title}, repository: {full_name: .repository.full_name}}]";

/// A run of a workflow, as the actions answer it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Run {
    pub id: u64,
    /// The workflow's name.
    pub name: String,
    /// The workflow's file, as the repository has it: `.github/workflows/ci.yml`.
    pub path: String,
    pub event: String,
    /// The branch, or the tag of a pushed tag.
    pub head_branch: String,
    pub status: String,
    /// Empty while the run goes on.
    pub conclusion: String,
    pub run_number: u64,
    pub started_ms: u64,
    pub updated_ms: u64,
    pub title: String,
}

/// Where a run stands, from its status.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// Queued, requested or in progress.
    Running,
    /// Waits for someone to approve it before its jobs run.
    Waiting,
    /// Over: passed, failed or cancelled.
    Done,
}

impl Run {
    /// Where the run stands now.
    pub fn phase(&self) -> Phase {
        match self.status.as_str() {
            "queued" | "in_progress" | "requested" | "pending" => Phase::Running,
            "waiting" => Phase::Waiting,
            _ => Phase::Done,
        }
    }
}

/// One job of a run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Job {
    pub name: String,
    pub status: String,
    pub conclusion: String,
}

/// The jobs of a run: how many there are in all, and those that are listed. A job that
/// depends on another is not listed before that one has started.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Jobs {
    pub total: u64,
    pub jobs: Vec<Job>,
}

/// The newest release of a project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    pub tag: String,
    pub published_ms: u64,
}

/// A workflow of a project: its name, its file's name and its state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Workflow {
    pub name: String,
    pub file: String,
    pub state: String,
}

fn object(text: &str) -> Result<Value, ParseError> {
    serde_json::from_str(text).map_err(|_| ParseError::Shape)
}

fn text_of(value: &Value, key: &str) -> String {
    value
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

fn number_of(value: &Value, key: &str) -> u64 {
    value.get(key).and_then(Value::as_u64).unwrap_or_default()
}

fn list_of<'a>(value: &'a Value, key: &str) -> Result<&'a Vec<Value>, ParseError> {
    value
        .get(key)
        .and_then(Value::as_array)
        .ok_or(ParseError::Shape)
}

/// The runs of `workflow_runs`; an entry with no id is left out.
pub fn parse_runs(text: &str) -> Result<Vec<Run>, ParseError> {
    let value = object(text)?;
    Ok(list_of(&value, "workflow_runs")?
        .iter()
        .filter_map(|run| {
            let id = run.get("id")?.as_u64()?;
            Some(Run {
                id,
                name: text_of(run, "name"),
                path: text_of(run, "path"),
                event: text_of(run, "event"),
                head_branch: text_of(run, "head_branch"),
                status: text_of(run, "status"),
                conclusion: text_of(run, "conclusion"),
                run_number: number_of(run, "run_number"),
                started_ms: parse_time(&text_of(run, "run_started_at")).unwrap_or_default(),
                updated_ms: parse_time(&text_of(run, "updated_at")).unwrap_or_default(),
                title: text_of(run, "display_title"),
            })
        })
        .collect())
}

/// The jobs of a run, in their order.
pub fn parse_jobs(text: &str) -> Result<Jobs, ParseError> {
    let value = object(text)?;
    let jobs = list_of(&value, "jobs")?
        .iter()
        .map(|job| Job {
            name: text_of(job, "name"),
            status: text_of(job, "status"),
            conclusion: text_of(job, "conclusion"),
        })
        .collect();
    Ok(Jobs {
        total: number_of(&value, "total_count"),
        jobs,
    })
}

/// Whether the account may approve a waiting run: one of its pending deployments says so.
pub fn parse_approval(text: &str) -> Result<bool, ParseError> {
    let value: Value = serde_json::from_str(text).map_err(|_| ParseError::Shape)?;
    let list = value.as_array().ok_or(ParseError::Shape)?;
    Ok(list.iter().any(|item| {
        item.get("current_user_can_approve")
            .and_then(Value::as_bool)
            == Some(true)
    }))
}

/// The latest release: its tag and when it was published.
pub fn parse_release(text: &str) -> Result<Release, ParseError> {
    let value = object(text)?;
    let tag = text_of(&value, "tag_name");
    let published_ms = parse_time(&text_of(&value, "published_at")).ok_or(ParseError::Shape)?;
    if tag.is_empty() {
        return Err(ParseError::Shape);
    }
    Ok(Release { tag, published_ms })
}

/// The workflows under `.github/workflows/`. Another path is not one of them.
pub fn parse_workflows(text: &str) -> Result<Vec<Workflow>, ParseError> {
    const DIR: &str = ".github/workflows/";
    let value = object(text)?;
    Ok(list_of(&value, "workflows")?
        .iter()
        .filter_map(|workflow| {
            let path = text_of(workflow, "path");
            let file = path.strip_prefix(DIR)?;
            (!file.is_empty() && !file.contains('/')).then(|| Workflow {
                name: text_of(workflow, "name"),
                file: file.to_string(),
                state: text_of(workflow, "state"),
            })
        })
        .collect())
}

/// An ISO 8601 time in UTC, `2026-12-28T10:00:00Z`, as milliseconds since 1970. None when it
/// is not that shape or not a real date.
pub fn parse_time(text: &str) -> Option<u64> {
    let bytes = text.as_bytes();
    if bytes.len() != 20 || bytes[19] != b'Z' || bytes[10] != b'T' {
        return None;
    }
    let number = |range: std::ops::Range<usize>| -> Option<i64> {
        let part = text.get(range)?;
        part.bytes()
            .all(|byte| byte.is_ascii_digit())
            .then(|| part.parse().ok())
            .flatten()
    };
    let (year, month, day) = (number(0..4)?, number(5..7)?, number(8..10)?);
    let (hour, minute, second) = (number(11..13)?, number(14..16)?, number(17..19)?);
    if !(1..=12).contains(&month)
        || !(1..=civil::days_in_month(year, month)).contains(&day)
        || hour > 23
        || minute > 59
        || second > 60
    {
        return None;
    }
    let days = civil::days_from_civil(year, month, day);
    let secs = days * 86_400 + hour * 3_600 + minute * 60 + second;
    u64::try_from(secs).ok().map(|secs| secs * 1_000)
}

/// Whether a run is a release's: its workflow's name or file says release or publish, in any
/// case, or it came from a release.
pub fn is_release_run(run: &Run) -> bool {
    let holds = |text: &str| {
        let lower = text.to_lowercase();
        lower.contains("release") || lower.contains("publish")
    };
    run.event == "release" || holds(&run.name) || holds(&run.path)
}

/// Whether a branch is a version: `v1.2.3` or `1.2`, two or more numbers joined by dots.
pub fn is_version(head_branch: &str) -> bool {
    let digits = head_branch.strip_prefix('v').unwrap_or(head_branch);
    digits.split('.').count() >= 2
        && digits
            .split('.')
            .all(|part| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit()))
}

/// The version of a run: its branch when the branch is one (`v1.2.3`, `1.2`), without the `v`;
/// else its title, at most 60 characters.
pub fn version_of(head_branch: &str, title: &str) -> String {
    if is_version(head_branch) {
        head_branch
            .strip_prefix('v')
            .unwrap_or(head_branch)
            .to_string()
    } else {
        title.chars().take(TITLE_CHARS).collect()
    }
}

/// The name of a run's alert: the project's short name and the version, or the workflow's
/// name when the run has no version: `drawer-shop 0.3.0`, `drawer-shop CI`.
pub fn alert_name(project: &str, run: &Run) -> String {
    let short = project.rsplit('/').next().unwrap_or(project);
    if is_version(&run.head_branch) {
        format!("{short} {}", version_of(&run.head_branch, &run.title))
    } else {
        format!("{short} {}", run.name)
    }
}

#[cfg(test)]
#[path = "runs_tests.rs"]
mod tests;
