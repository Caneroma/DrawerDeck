//! The page an info tile opens on the PC (`OpenInfo`): GitHub's page for a GitHub tile, at
//! the checked project and the number of its run. The PC makes the address itself; a device
//! sends none. `OpenTurns` lets each device open a page once in two seconds.

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use super::project_values::{release_run, workflow_run};
use super::values::GithubView;
use crate::connections::handle::valid_project;
use crate::macros::info::{InfoSpec, Shows};

/// The least time between two pages opened for one device.
const TURN: Duration = Duration::from_secs(2);

/// The address of the page a tile opens; none when the tile has no page or its project is not
/// `owner/name`. A release or a workflow opens its counting run's page when one is read, else
/// the project's releases or actions page.
pub fn address(spec: &InfoSpec, view: &GithubView) -> Option<String> {
    let project = spec
        .project
        .as_deref()
        .filter(|project| valid_project(project));
    match spec.shows {
        Shows::Release => {
            let project = project?;
            let run = view.runs.get(project).and_then(release_run);
            Some(match run {
                Some(run) => format!("https://github.com/{project}/actions/runs/{}", run.id),
                None => format!("https://github.com/{project}/releases"),
            })
        }
        Shows::Workflow => {
            let project = project?;
            let run = view
                .runs
                .get(project)
                .and_then(|reading| workflow_run(reading, spec.workflow.as_deref()));
            Some(match run {
                Some(run) => format!("https://github.com/{project}/actions/runs/{}", run.id),
                None => format!("https://github.com/{project}/actions"),
            })
        }
        Shows::Pulls | Shows::Reviews | Shows::Build => {
            Some("https://github.com/pulls".to_string())
        }
        Shows::Inbox => Some("https://github.com/notifications".to_string()),
        _ => None,
    }
}

/// The last time each device opened a page. A device may open one page in `TURN`; a turn it
/// does not get opens nothing.
#[derive(Default)]
pub struct OpenTurns {
    last: Mutex<HashMap<String, Instant>>,
}

impl OpenTurns {
    /// Takes the device's turn at `now`: true when it may open a page now.
    pub fn take(&self, device: &str, now: Instant) -> bool {
        let mut last = lock(&self.last);
        if last
            .get(device)
            .is_some_and(|at| now.saturating_duration_since(*at) < TURN)
        {
            return false;
        }
        last.insert(device.to_string(), now);
        true
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
#[path = "open_tests.rs"]
mod tests;
