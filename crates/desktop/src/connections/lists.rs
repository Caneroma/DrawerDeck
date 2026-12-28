//! The lists of the New button pages "Which project?" and "Which one?": the
//! projects GitHub lists for the account with their last release, and the workflows
//! of one project. The pages read the lists on every frame, and never wait for them:
//! the host (`Host`) asks GitHub on its runtime, keeps the last answer while a new one
//! is on its way, and wakes the window when an answer comes. GitHub is asked again only
//! when a page is opened anew or "Try again" is pressed. Until a host is joined every
//! list is "Waiting".

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

#[cfg(test)]
use std::cell::RefCell;

use deck_host::connections::github::lists::ProjectEntry;
use deck_host::connections::handle::Handle;
use eframe::egui::Context;

use super::words;

/// A project of the account: its `owner/name`, and its newest release when it has one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Project {
    pub name: String,
    pub last: Option<Release>,
}

/// The newest release of a project: its version, when it was made in words ("today",
/// "3 days ago"; empty when GitHub did not say), and the time it was made in seconds since
/// 1970, to put the newest first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    pub version: String,
    pub when: String,
    pub at: u64,
}

/// A workflow of a project: its name on GitHub, its file (`ci.yml`), and the state of its
/// newest run in words (empty when GitHub has none to say: the row has no line then).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Workflow {
    pub name: String,
    pub file: String,
    pub state: String,
}

/// What a list answers: not yet, GitHub did not answer, or the entries.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Listing<T> {
    Waiting,
    Failed,
    Got(Vec<T>),
}

/// Where the lists come from. The reads never wait; the asks start a read on the way, and
/// its answer is read by the next frames.
pub trait ProjectLists: Send + Sync {
    /// The projects of the account, in any order (the page puts the newest first).
    fn project_list(&self) -> Listing<Project>;
    /// The workflows of one project, `owner/name`.
    fn workflow_list(&self, project: &str) -> Listing<Workflow>;
    /// Asks GitHub for the projects: the page was opened, or "Try again" was pressed.
    fn ask_projects(&self) {}
    /// Asks GitHub for the workflows of one project, as `ask_projects`.
    fn ask_workflows(&self, _project: &str) {}
}

/// The source before any host is joined: every list is still waiting.
pub struct Joining;

impl ProjectLists for Joining {
    fn project_list(&self) -> Listing<Project> {
        Listing::Waiting
    }

    fn workflow_list(&self, _project: &str) -> Listing<Workflow> {
        Listing::Waiting
    }
}

/// What GitHub last answered for one list, and whether an ask is on its way.
#[derive(Debug)]
struct Slot<T> {
    answer: Listing<T>,
    asking: bool,
}

impl<T> Default for Slot<T> {
    fn default() -> Self {
        Self {
            answer: Listing::Waiting,
            asking: false,
        }
    }
}

/// The lists of the host: read from the connections' handle on the host's runtime.
pub struct Host {
    handle: Handle,
    runtime: tokio::runtime::Handle,
    ctx: Context,
    projects: Arc<Mutex<Slot<Project>>>,
    workflows: Arc<Mutex<HashMap<String, Slot<Workflow>>>>,
}

impl Host {
    pub fn new(handle: Handle, runtime: tokio::runtime::Handle, ctx: Context) -> Self {
        Self {
            handle,
            runtime,
            ctx,
            projects: Arc::new(Mutex::new(Slot::default())),
            workflows: Arc::new(Mutex::new(HashMap::new())),
        }
    }
}

impl ProjectLists for Host {
    fn project_list(&self) -> Listing<Project> {
        lock(&self.projects).answer.clone()
    }

    fn workflow_list(&self, project: &str) -> Listing<Workflow> {
        lock(&self.workflows)
            .get(project)
            .map_or(Listing::Waiting, |slot| slot.answer.clone())
    }

    fn ask_projects(&self) {
        if std::mem::replace(&mut lock(&self.projects).asking, true) {
            return;
        }
        let handle = self.handle.clone();
        let slot = self.projects.clone();
        let ctx = self.ctx.clone();
        self.runtime.spawn(async move {
            let answer = match handle.project_list().await {
                Ok(entries) => {
                    let now = now_ms();
                    Listing::Got(
                        entries
                            .into_iter()
                            .map(|entry| project_of(entry, now))
                            .collect(),
                    )
                }
                Err(_) => Listing::Failed,
            };
            {
                let mut slot = lock(&slot);
                slot.answer = answer;
                slot.asking = false;
            }
            ctx.request_repaint();
        });
    }

    fn ask_workflows(&self, project: &str) {
        {
            let mut map = lock(&self.workflows);
            let slot = map.entry(project.to_string()).or_default();
            if std::mem::replace(&mut slot.asking, true) {
                return;
            }
        }
        let handle = self.handle.clone();
        let map = self.workflows.clone();
        let ctx = self.ctx.clone();
        let project = project.to_string();
        self.runtime.spawn(async move {
            let answer = match handle.workflow_list(&project).await {
                Ok(list) => Listing::Got(
                    list.into_iter()
                        .map(|workflow| Workflow {
                            name: workflow.name,
                            file: workflow.file,
                            state: state_words(&workflow.state),
                        })
                        .collect(),
                ),
                Err(_) => Listing::Failed,
            };
            {
                let mut map = lock(&map);
                let slot = map.entry(project).or_default();
                slot.answer = answer;
                slot.asking = false;
            }
            ctx.request_repaint();
        });
    }
}

/// The project of a host entry, with its release in the words the window uses.
fn project_of(entry: ProjectEntry, now: u64) -> Project {
    Project {
        name: entry.project,
        last: entry.release_tag.map(|version| Release {
            version,
            when: entry
                .release_ms
                .map_or(String::new(), |ms| when_released(now, ms)),
            at: entry.release_ms.unwrap_or(0) / 1000,
        }),
    }
}

/// The line of a workflow: GitHub's state of the workflow file says only that it is
/// active (no line) or turned off; anything else is left out.
pub fn state_words(state: &str) -> String {
    if state.starts_with("disabled") {
        "Turned off".to_string()
    } else {
        String::new()
    }
}

/// When a release was made, in words: "today" within a day, else as the window says it
/// ("yesterday", "3 days ago").
pub fn when_released(now_ms: u64, released_ms: u64) -> String {
    const DAY: u64 = 24 * 60 * 60 * 1000;
    if now_ms.saturating_sub(released_ms) < DAY {
        "today".to_string()
    } else {
        words::ago(now_ms, released_ms).to_lowercase()
    }
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_millis() as u64)
}

static SOURCE: Mutex<Option<Arc<dyn ProjectLists>>> = Mutex::new(None);

#[cfg(test)]
thread_local! {
    static TEST_SOURCE: RefCell<Option<Arc<dyn ProjectLists>>> = const { RefCell::new(None) };
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Joins the host's lists to the pages, once: the first call with a runtime and the
/// connections' handle makes them. The context is woken when an answer comes.
pub fn join(handle: Handle, runtime: tokio::runtime::Handle, ctx: Context) {
    let mut source = lock(&SOURCE);
    if source.is_none() {
        *source = Some(Arc::new(Host::new(handle, runtime, ctx)));
    }
}

/// The source the pages read now: the test's answer, the joined host, or none yet.
pub fn source() -> Arc<dyn ProjectLists> {
    #[cfg(test)]
    if let Some(source) = TEST_SOURCE.with(|cell| cell.borrow().clone()) {
        return source;
    }
    lock(&SOURCE).clone().unwrap_or_else(|| Arc::new(Joining))
}

/// The source the test gives its page.
#[cfg(test)]
pub fn answer_for_this_test(source: Arc<dyn ProjectLists>) {
    TEST_SOURCE.with(|cell| *cell.borrow_mut() = Some(source));
}

/// The part of `owner/name` after the slash: the name a release button is given.
pub fn short_name(project: &str) -> &str {
    project.rsplit('/').next().unwrap_or(project)
}

/// The projects a search keeps: those whose name holds the text typed, in any letter case,
/// the newest release first and the projects with none after them.
pub fn matching(projects: &[Project], query: &str) -> Vec<Project> {
    let query = query.trim().to_lowercase();
    let mut kept: Vec<Project> = projects
        .iter()
        .filter(|project| project.name.to_lowercase().contains(&query))
        .cloned()
        .collect();
    kept.sort_by(|a, b| {
        let at = |project: &Project| project.last.as_ref().map_or(0, |release| release.at);
        at(b).cmp(&at(a)).then_with(|| a.name.cmp(&b.name))
    });
    kept
}

#[cfg(test)]
#[path = "lists_tests.rs"]
mod tests;

#[cfg(test)]
pub mod pretend {
    //! The answers a test gives the pages: fixed lists, and a source that counts its asks.
    use super::*;

    pub struct Pretend {
        pub projects: Listing<Project>,
        pub workflows: Listing<Workflow>,
        pub asked: Mutex<usize>,
    }

    impl ProjectLists for Pretend {
        fn project_list(&self) -> Listing<Project> {
            self.projects.clone()
        }

        fn workflow_list(&self, _project: &str) -> Listing<Workflow> {
            self.workflows.clone()
        }

        fn ask_projects(&self) {
            *lock(&self.asked) += 1;
        }

        fn ask_workflows(&self, _project: &str) {
            *lock(&self.asked) += 1;
        }
    }
}
