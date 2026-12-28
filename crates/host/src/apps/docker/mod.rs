//! Docker through its own `docker` tool: the containers of this PC and their Compose projects,
//! started and stopped by name. The list is read every 5 s while a device or the window
//! watches, and again after each action. Nothing is created, removed, pulled or run, and no
//! log, environment or command of a container is read.

pub mod parse;
#[cfg(test)]
mod tests;

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use async_trait::async_trait;
use deck_protocol::{InfoKind, InfoRow, InfoTone, InfoValue, RowCan};
use tokio::sync::{Notify, watch};

use super::{AppLink, AppName, AppSpec, Does, Problem, Target};
use crate::connections::github::cli::{self, CliError};
use crate::connections::store::ConnectionsStore;
use crate::watchers::{WatcherCount, WatcherGuard, new_watcher_count};
use parse::Container;

pub const NOT_INSTALLED: &str = "Docker is not installed.";
pub const NOT_RUNNING: &str = "Docker is not running.";
pub const NO_RIGHT: &str = "No right to use Docker.";
/// The line of a container or project button that was saved without its name.
pub const CHOOSE_ON_PC: &str = "Choose it on the PC";
const NO_ANSWER: &str = "Docker did not answer.";
const NOT_DONE: &str = "Docker did not do it.";
const NOT_HERE: &str = "That is not on this PC now.";
/// How often the list is read while watched.
const EVERY: Duration = Duration::from_secs(5);
/// The time a start or a stop may take, for all the names of one press.
const ACT_TIMEOUT: Duration = Duration::from_secs(60);
/// Exit codes of a container stopped from a terminal (Ctrl+C, kill, SIGTERM): stopped, not by itself.
const STOP_CODES: [i32; 3] = [130, 137, 143];
/// A tile's rows, at most (the protocol's limit).
const ROWS_MAX: usize = 10;
#[cfg(windows)]
const NAMES: &[&str] = &["docker.exe"];
#[cfg(not(windows))]
const NAMES: &[&str] = &["docker"];

/// Finds the `docker` tool on this PC now; tests put a pretended one in its place.
type Finder = Arc<dyn Fn() -> Option<PathBuf> + Send + Sync>;

/// What the link knows of Docker now.
#[derive(Default)]
struct Held {
    /// The list has been read at least once.
    read: bool,
    /// The words why there is no list (not installed, not running, no right), if any.
    problem: Option<&'static str>,
    containers: Vec<Container>,
    /// Stopped by a button of this PC: an exit after that is not "Stopped by itself".
    ours: BTreeSet<String>,
    /// Started by a button and not running yet: "Starting".
    starting: BTreeSet<String>,
}

struct Shared {
    connections: Arc<ConnectionsStore>,
    finder: Finder,
    watchers: WatcherCount,
    held: Mutex<Held>,
    changed: watch::Sender<u64>,
    kick: Notify,
    polling: AtomicBool,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, Held> {
        self.held
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
    }

    fn on(&self) -> bool {
        self.connections
            .current()
            .get(AppName::Docker.connection())
            .on
    }

    fn watched(&self) -> bool {
        *self.watchers.borrow() > 0
    }

    fn bump(&self) {
        self.changed.send_modify(|version| *version += 1);
    }

    fn tool(&self) -> Result<PathBuf, &'static str> {
        (self.finder)().ok_or(NOT_INSTALLED)
    }
}

/// The link to Docker on this PC.
pub struct DockerLink {
    shared: Arc<Shared>,
}

impl DockerLink {
    pub fn new(connections: Arc<ConnectionsStore>) -> Self {
        Self::with_finder(
            connections,
            Arc::new(|| cli::find_among(NAMES, std::env::var_os("PATH").as_deref())),
        )
    }

    fn with_finder(connections: Arc<ConnectionsStore>, finder: Finder) -> Self {
        Self {
            shared: Arc::new(Shared {
                connections,
                finder,
                watchers: new_watcher_count(),
                held: Mutex::new(Held::default()),
                changed: watch::channel(0).0,
                kick: Notify::new(),
                polling: AtomicBool::new(false),
            }),
        }
    }
}

/// Starts the reading task unless one runs already. It reads while the connection is on and
/// something watches.
fn ensure(shared: &Arc<Shared>) {
    if tokio::runtime::Handle::try_current().is_err() || shared.polling.swap(true, Ordering::SeqCst)
    {
        return;
    }
    let shared = Arc::clone(shared);
    tokio::spawn(async move {
        while shared.on() {
            refresh(&shared).await;
            tokio::select! {
                () = tokio::time::sleep(EVERY) => {}
                () = shared.kick.notified() => {}
            }
            if !shared.watched() {
                break;
            }
        }
        shared.polling.store(false, Ordering::SeqCst);
        if shared.on() && shared.watched() {
            ensure(&shared);
        }
    });
}

/// Reads the list once: the containers, or the reason there is none.
async fn refresh(shared: &Shared) {
    let result = match shared.tool() {
        Ok(path) => cli::run(&path, &["ps", "-a", "--format", "{{json .}}"])
            .await
            .map_err(|error| problem(&error, NO_ANSWER)),
        Err(words) => Err(words),
    };
    {
        let mut held = shared.lock();
        held.read = true;
        match result {
            Ok(text) => {
                held.containers = parse::lines(&text);
                held.problem = None;
                let held = &mut *held;
                for container in &held.containers {
                    if container.running() {
                        held.ours.remove(&container.name);
                    }
                    if !matches!(container.state.as_str(), "created" | "restarting") {
                        held.starting.remove(&container.name);
                    }
                }
            }
            Err(words) => {
                held.containers.clear();
                held.problem = Some(words);
            }
        }
    }
    shared.bump();
}

/// The one plain sentence for a failed call. Its own text is only read here, never shown.
fn problem(error: &CliError, otherwise: &'static str) -> &'static str {
    match error {
        CliError::NotInstalled => NOT_INSTALLED,
        CliError::Exit { stderr, .. } => {
            let text = stderr.to_ascii_lowercase();
            if text.contains("permission denied") {
                NO_RIGHT
            } else if text.contains("cannot connect") {
                NOT_RUNNING
            } else {
                otherwise
            }
        }
        _ => otherwise,
    }
}

/// Starts or stops containers by their names in one command, then reads the list again.
async fn act(shared: &Shared, verb: &'static str, names: &[&str]) -> Result<(), &'static str> {
    if names.is_empty() || !names.iter().all(|name| parse::valid_name(name)) {
        return Err(NOT_HERE);
    }
    let path = shared.tool()?;
    let mut args = vec![verb];
    args.extend(names);
    cli::run_with(&path, &args, ACT_TIMEOUT, cli::OUTPUT_LIMIT)
        .await
        .map_err(|error| problem(&error, NOT_DONE))?;
    {
        let mut held = shared.lock();
        for name in names {
            if verb == "start" {
                held.ours.remove(*name);
                held.starting.insert(name.to_string());
            } else {
                held.ours.insert(name.to_string());
                held.starting.remove(*name);
            }
        }
    }
    shared.kick.notify_one();
    shared.bump();
    Ok(())
}

/// What a container shows now: its words, its tone, and whether it is lit (running).
fn describe(held: &Held, container: &Container) -> (String, InfoTone, bool) {
    if container.running() {
        let since = parse::up_for(&container.status);
        let words = if since.is_empty() {
            "Running".to_string()
        } else {
            format!("Running, {since}")
        };
        return (words, InfoTone::Unspecified, true);
    }
    let starting = held.starting.contains(&container.name)
        || matches!(container.state.as_str(), "created" | "restarting");
    if starting {
        ("Starting".into(), InfoTone::Running, false)
    } else if container.state == "paused" {
        ("Paused".into(), InfoTone::Unspecified, false)
    } else if container
        .exit_code()
        .is_some_and(|code| code != 0 && !STOP_CODES.contains(&code))
        && !held.ours.contains(&container.name)
    {
        ("Stopped by itself".into(), InfoTone::Waits, false)
    } else {
        ("Stopped".into(), InfoTone::Unspecified, false)
    }
}

fn dimmed() -> InfoValue {
    InfoValue {
        kind: InfoKind::Old as i32,
        dimmed: true,
        ..Default::default()
    }
}

fn container_tile(held: &Held, name: &str) -> InfoValue {
    let Some(container) = held.containers.iter().find(|c| c.name == name) else {
        return dimmed();
    };
    let (words, tone, lit) = describe(held, container);
    InfoValue {
        value: words,
        line: name.into(),
        kind: InfoKind::Ok as i32,
        tone: tone as i32,
        lit,
        ask: if lit {
            format!("Stop {name}?")
        } else {
            String::new()
        },
        ask_key: if lit { "Stop".into() } else { String::new() },
        ..Default::default()
    }
}

fn project_members<'a>(containers: &'a [Container], project: &str) -> Vec<&'a Container> {
    containers
        .iter()
        .filter(|c| c.project.as_deref() == Some(project))
        .collect()
}

fn project_tile(held: &Held, project: &str) -> InfoValue {
    let members = project_members(&held.containers, project);
    if members.is_empty() {
        return dimmed();
    }
    let running = members.iter().filter(|c| c.running()).count();
    let can = |yes: bool, can: RowCan| if yes { can as i32 } else { RowCan::None as i32 };
    let mut rows = vec![
        InfoRow {
            title: "Start all".into(),
            id: "all:start".into(),
            can: can(running < members.len(), RowCan::Start),
            ..Default::default()
        },
        InfoRow {
            title: "Stop all".into(),
            id: "all:stop".into(),
            can: can(running > 0, RowCan::Stop),
            ask: format!("Stop all of {project}?"),
            ..Default::default()
        },
    ];
    for container in members.iter().take(ROWS_MAX - rows.len()) {
        let (words, tone, _) = describe(held, container);
        let stop = container.running();
        rows.push(InfoRow {
            title: container.name.clone(),
            line: words,
            tone: tone as i32,
            id: container.name.clone(),
            can: can(true, if stop { RowCan::Stop } else { RowCan::Start }),
            ask: if stop {
                format!("Stop {}?", container.name)
            } else {
                String::new()
            },
        });
    }
    InfoValue {
        value: format!("{running} of {} running", members.len()),
        line: project.into(),
        kind: InfoKind::Ok as i32,
        rows,
        rows_title: project.into(),
        ..Default::default()
    }
}

#[async_trait]
impl AppLink for DockerLink {
    fn watch(&self) -> WatcherGuard {
        let guard = WatcherGuard::acquire(&self.shared.watchers);
        ensure(&self.shared);
        guard
    }

    fn changed(&self) -> watch::Receiver<u64> {
        self.shared.changed.subscribe()
    }

    fn value(&self, spec: &AppSpec) -> InfoValue {
        if !self.shared.on() {
            return dimmed();
        }
        let held = self.shared.lock();
        if let Some(words) = held.problem {
            return InfoValue {
                line: words.into(),
                ..dimmed()
            };
        }
        if spec.target.is_empty() && matches!(spec.does, Does::Container | Does::Project) {
            return InfoValue {
                line: CHOOSE_ON_PC.into(),
                ..dimmed()
            };
        }
        if !held.read {
            return dimmed();
        }
        match spec.does {
            Does::Container => container_tile(&held, &spec.target),
            Does::Project => project_tile(&held, &spec.target),
            _ => dimmed(),
        }
    }

    async fn run(&self, spec: &AppSpec, row: Option<&str>) -> Result<(), &'static str> {
        let shared = &self.shared;
        let (problem, containers) = {
            let held = shared.lock();
            (held.problem, held.containers.clone())
        };
        if let Some(words) = problem {
            return Err(words);
        }
        match spec.does {
            Does::Container => {
                let container = containers
                    .iter()
                    .find(|c| c.name == spec.target)
                    .ok_or(NOT_HERE)?;
                let verb = if container.running() { "stop" } else { "start" };
                act(shared, verb, &[container.name.as_str()]).await
            }
            Does::Project => {
                let row = row.ok_or(NOT_DONE)?;
                let mut jobs = Vec::new();
                for container in project_members(&containers, &spec.target) {
                    let running = container.running();
                    let verb = match row {
                        "all:start" if !running => "start",
                        "all:stop" if running => "stop",
                        name if name == container.name => {
                            if running {
                                "stop"
                            } else {
                                "start"
                            }
                        }
                        _ => continue,
                    };
                    jobs.push((verb, container.name.clone()));
                }
                // Every job has the same verb: "all" starts or stops all of one kind, a named row is one container.
                let Some(&(verb, _)) = jobs.first() else {
                    return Err(NOT_HERE);
                };
                let names: Vec<&str> = jobs.iter().map(|(_, name)| name.as_str()).collect();
                act(shared, verb, &names).await
            }
            _ => Err(NOT_DONE),
        }
    }

    fn problem(&self) -> Option<&'static str> {
        self.shared.lock().problem
    }

    async fn targets(&self, does: Does) -> Result<Vec<Target>, Problem> {
        let _watching = self.watch();
        refresh(&self.shared).await;
        let held = self.shared.lock();
        if let Some(words) = held.problem {
            return Err(Problem(words));
        }
        let target = |id: String, line: String| Target {
            name: id.clone(),
            id,
            line,
            picture: None,
        };
        Ok(match does {
            Does::Container => held
                .containers
                .iter()
                .map(|c| target(c.name.clone(), describe(&held, c).0))
                .collect(),
            Does::Project => {
                let mut projects: Vec<&str> = held
                    .containers
                    .iter()
                    .filter_map(|c| c.project.as_deref())
                    .collect();
                projects.sort_unstable();
                projects.dedup();
                projects
                    .into_iter()
                    .map(|name| {
                        let count = project_members(&held.containers, name).len();
                        target(name.to_string(), format!("{count} containers"))
                    })
                    .collect()
            }
            _ => Vec::new(),
        })
    }
}
