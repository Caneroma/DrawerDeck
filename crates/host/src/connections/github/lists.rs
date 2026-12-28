//! The lists the window offers for the GitHub tiles: the projects of the account, and the
//! workflows of one project. Each is asked of `gh` only when the window asks, and kept for five
//! minutes. Reading only.

use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use super::Github;
use super::cli;
use super::parse::ParseError;
use super::runs::{self, Workflow};
use super::state::{Problem, problem_of};
use crate::connections::handle::valid_project;
use serde_json::Value;

/// How long a list is kept before it is asked again.
pub const KEPT_FOR: Duration = Duration::from_secs(5 * 60);
/// The most projects in the list.
pub const MOST_PROJECTS: usize = 60;

/// The question of the projects: the account's own, its collaborations and its organizations'
/// (not archived ones), newest push first.
const PROJECTS: &str = "query { viewer { repositories(first: 60, \
  ownerAffiliations: [OWNER, COLLABORATOR, ORGANIZATION_MEMBER], \
  orderBy: {field: PUSHED_AT, direction: DESC}) { nodes { nameWithOwner isArchived \
  latestRelease { tagName publishedAt } } } } }";

/// A project in the list the window offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectEntry {
    /// `owner/name`.
    pub project: String,
    /// The latest release's tag, when there is one.
    pub release_tag: Option<String>,
    /// When the latest release was published, in milliseconds since 1970.
    pub release_ms: Option<u64>,
}

/// The projects of the answer, at most `MOST_PROJECTS`; archived ones and those that are not
/// `owner/name` are left out.
pub fn parse_project_list(text: &str) -> Result<Vec<ProjectEntry>, ParseError> {
    let value: Value = serde_json::from_str(text).map_err(|_| ParseError::Shape)?;
    let nodes = value
        .get("data")
        .and_then(|data| data.get("viewer"))
        .and_then(|viewer| viewer.get("repositories"))
        .and_then(|repos| repos.get("nodes"))
        .and_then(Value::as_array)
        .ok_or(ParseError::Shape)?;
    Ok(nodes
        .iter()
        .filter(|node| node.get("isArchived").and_then(Value::as_bool) != Some(true))
        .filter_map(|node| {
            let project = node.get("nameWithOwner")?.as_str()?;
            if !valid_project(project) {
                return None;
            }
            let release = node.get("latestRelease").filter(|value| !value.is_null());
            Some(ProjectEntry {
                project: project.to_string(),
                release_tag: release
                    .and_then(|release| release.get("tagName"))
                    .and_then(Value::as_str)
                    .map(str::to_string),
                release_ms: release
                    .and_then(|release| release.get("publishedAt"))
                    .and_then(Value::as_str)
                    .and_then(runs::parse_time),
            })
        })
        .take(MOST_PROJECTS)
        .collect())
}

/// Whether a list read at `at` is still kept at `now`.
pub fn fresh(at: Instant, now: Instant) -> bool {
    now.saturating_duration_since(at) < KEPT_FOR
}

/// The kept lists: the projects, and the workflows of each project asked for.
#[derive(Default)]
pub struct Lists {
    projects: Mutex<Option<(Instant, Vec<ProjectEntry>)>>,
    workflows: Mutex<std::collections::BTreeMap<String, (Instant, Vec<Workflow>)>>,
}

impl Lists {
    /// Forgets both lists: the next ask goes to `gh`.
    pub fn clear(&self) {
        *lock(&self.projects) = None;
        lock(&self.workflows).clear();
    }
}

impl Github {
    /// The projects of the account, from `gh`, or the list kept for five minutes.
    pub async fn project_list(&self) -> Result<Vec<ProjectEntry>, Problem> {
        let kept = lock(&self.lists.projects)
            .as_ref()
            .filter(|(at, _)| fresh(*at, Instant::now()))
            .map(|(_, list)| list.clone());
        if let Some(list) = kept {
            return Ok(list);
        }
        let program = self
            .program()
            .filter(|path| path.is_file())
            .ok_or(Problem::NoGh)?;
        let query = format!("query={PROJECTS}");
        let text = cli::run(&program, &["api", "graphql", "-f", &query])
            .await
            .map_err(|error| problem_of(&error))?;
        let list = parse_project_list(&text).map_err(|_| Problem::Failed)?;
        *lock(&self.lists.projects) = Some((Instant::now(), list.clone()));
        Ok(list)
    }

    /// The workflows of one project under `.github/workflows/`, from `gh`, or the list kept
    /// for five minutes. A name that is not `owner/name` is not asked.
    pub async fn workflow_list(&self, project: &str) -> Result<Vec<Workflow>, Problem> {
        if !valid_project(project) {
            return Err(Problem::Failed);
        }
        let kept = lock(&self.lists.workflows)
            .get(project)
            .filter(|(at, _)| fresh(*at, Instant::now()))
            .map(|(_, list)| list.clone());
        if let Some(list) = kept {
            return Ok(list);
        }
        let program = self
            .program()
            .filter(|path| path.is_file())
            .ok_or(Problem::NoGh)?;
        let text = cli::run(
            &program,
            &[
                "api",
                &format!("repos/{project}/actions/workflows"),
                "--jq",
                runs::WORKFLOWS_JQ,
            ],
        )
        .await
        .map_err(|error| problem_of(&error))?;
        let list = runs::parse_workflows(&text).map_err(|_| Problem::Failed)?;
        lock(&self.lists.workflows).insert(project.to_string(), (Instant::now(), list.clone()));
        Ok(list)
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(all(test, unix))]
#[path = "lists_tests.rs"]
mod tests;
