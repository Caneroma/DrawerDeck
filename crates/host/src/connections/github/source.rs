//! What GitHub raises on the list, from one reading: the reviews asked for as one alert
//! that waits, a failed build of my pull request for each, and each unread mention. A
//! matter is raised once; it is settled when it is no longer there. The first look raises
//! at most five, so that what was open before does not flood the list. Pure.

use std::collections::{BTreeMap, BTreeSet};

use super::parse::{Checks, Graph, Mention, Pr};
use crate::alerts::Source;
use crate::alerts::book::{Change, Right, What};
use crate::connections::GITHUB;

/// The most matters the first look raises.
pub const FIRST_LOOK_MOST: usize = 5;

/// What the person chose: the projects (none means all) and the four matters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    pub projects: Vec<String>,
    pub review: bool,
    pub build_failed: bool,
    pub mention: bool,
    /// A release or workflow run waits for the person's approval.
    pub approval: bool,
}

/// A run that waits for approval, which this account may give: the run's id, its project and
/// the name the alert has, the project's short name and the version (`drawer-shop 0.3.0`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Approval {
    pub run: u64,
    pub project: String,
    pub title: String,
}

/// One reading of GitHub: the pull requests and the mentions, and the runs that wait.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Reading {
    pub graph: Graph,
    pub mentions: Vec<Mention>,
    pub approvals: Vec<Approval>,
}

/// What the source looks at: the reading and the choices.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Input {
    pub reading: Reading,
    pub settings: Settings,
}

/// The matters GitHub raised, by key, with their words, as the list has them.
#[derive(Debug, Default)]
pub struct GithubAlerts {
    seen: BTreeMap<String, (What, String)>,
    looked: bool,
}

impl GithubAlerts {
    /// Settles every matter raised and forgets them: the next look is a first look.
    pub fn forget(&mut self) -> Vec<Change> {
        let settled = self
            .seen
            .keys()
            .map(|key| Change::Settle { key: key.clone() })
            .collect();
        *self = Self::default();
        settled
    }
}

impl Source for GithubAlerts {
    type Input = Input;

    fn look(&mut self, input: &Input, _now_ms: u64) -> Vec<Change> {
        let first = !self.looked;
        self.looked = true;
        let mut changes = Vec::new();
        let mut next = BTreeMap::new();
        let mut raised = 0;
        for (key, what, name) in desired(input) {
            if self.seen.get(&key) == Some(&(what, name.clone())) {
                next.insert(key, (what, name));
                continue;
            }
            if first && raised >= FIRST_LOOK_MOST {
                // Known from now on, not raised: nothing floods the list at the first look.
                next.insert(key, (what, name));
                continue;
            }
            raised += 1;
            changes.push(Change::Raise {
                key: key.clone(),
                source: "GitHub".to_string(),
                what,
                name: name.clone(),
                right: Right::Connection(GITHUB),
            });
            next.insert(key, (what, name));
        }
        for key in self.seen.keys() {
            if !next.contains_key(key) {
                changes.push(Change::Settle { key: key.clone() });
            }
        }
        self.seen = next;
        changes
    }
}

/// The matters this reading holds now, in the order they are raised.
fn desired(input: &Input) -> Vec<(String, What, String)> {
    let settings = &input.settings;
    let graph = &input.reading.graph;
    let mut out = Vec::new();

    let reviews: Vec<&Pr> = graph
        .reviews
        .iter()
        .filter(|pr| chosen(settings, &pr.repo))
        .collect();
    if settings.review && !reviews.is_empty() {
        let count = reviews.len();
        let word = if count == 1 { "review" } else { "reviews" };
        let projects: BTreeSet<&str> = reviews.iter().map(|pr| pr.repo.as_str()).collect();
        let name = match projects.iter().next() {
            Some(project) if projects.len() == 1 => format!("{count} {word} in {project}"),
            _ => format!("{count} {word}"),
        };
        out.push(("github:review".to_string(), What::Waits, name));
    }

    if settings.build_failed {
        for pr in graph
            .mine
            .iter()
            .filter(|pr| chosen(settings, &pr.repo) && pr.checks == Checks::Failed)
        {
            out.push((
                format!("github:build:{}#{}", pr.repo, pr.number),
                What::Failed,
                pr.repo.clone(),
            ));
        }
    }

    // The person chose the tile, so an approval counts for its project whatever the projects.
    if settings.approval {
        for approval in input.reading.approvals.iter() {
            out.push((
                format!("github:approval:{}", approval.run),
                What::Approval,
                approval.title.clone(),
            ));
        }
    }

    if settings.mention {
        for mention in input
            .reading
            .mentions
            .iter()
            .filter(|mention| chosen(settings, &mention.repo))
        {
            out.push((
                format!("github:mention:{}", mention.id),
                What::Mentioned,
                mention.repo.clone(),
            ));
        }
    }
    out
}

/// Whether a project is one the person chose; with no choice, every project is.
fn chosen(settings: &Settings, repo: &str) -> bool {
    settings.projects.is_empty()
        || settings
            .projects
            .iter()
            .any(|project| project.eq_ignore_ascii_case(repo))
}

#[cfg(test)]
#[path = "source_tests.rs"]
mod tests;
