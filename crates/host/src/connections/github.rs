//! GitHub through its own tool `gh`, which keeps the sign-in: DrawerDeck never sees the
//! token. It asks one GraphQL question and the notifications every 3 minutes, and only
//! while the GitHub connection is on and a device in its list watches the alerts. It only
//! reads. The pieces: `cli` runs `gh`, `parse` reads its answers, `state` says where it
//! stands, `source` turns a reading into alerts, `signin` runs the sign-in.

pub mod cli;
pub mod parse;
pub mod signin;
pub mod source;
pub mod state;
#[cfg(all(test, unix))]
pub mod test_program;

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use tokio::sync::oneshot;

use self::parse::Graph;
use self::signin::Outcome;
use self::source::{GithubAlerts, Input, Reading, Settings};
use self::state::{Problem, Status, problem_of, sentence};
use crate::alerts::Source;
use crate::alerts::service::{AlertService, PREVIEW_WATCHER};
use crate::connections::{Connection, GITHUB};

/// The tool `gh` as a program: where it is.
pub type Program = PathBuf;

/// How long after a look the next one is made, while the connection is in use.
pub const LOOK_EVERY: Duration = Duration::from_secs(3 * 60);
/// How long after a check of the sign-in the next one is made, while the window shows GitHub.
pub const CHECK_EVERY: Duration = Duration::from_secs(30);
/// How often the loop checks whether a look is due.
const TICK: Duration = Duration::from_secs(10);

/// The one question: my reviews, my open pull requests with their checks.
pub const QUERY: &str = "query { \
  reviews: search(query: \"is:open is:pr review-requested:@me archived:false\", type: ISSUE, first: 30) { \
    nodes { ... on PullRequest { number title repository { nameWithOwner } } } } \
  mine: search(query: \"is:open is:pr author:@me archived:false\", type: ISSUE, first: 30) { \
    nodes { ... on PullRequest { number title repository { nameWithOwner } \
      commits(last: 1) { nodes { commit { statusCheckRollup { state } } } } } } } }";

/// GitHub as the alerts and the window see it.
pub struct Github {
    status: Mutex<Status>,
    /// The tool to run; None finds `gh` on the PATH each time.
    program: Option<PathBuf>,
    source: Mutex<GithubAlerts>,
    last_look: Mutex<Option<Instant>>,
    /// The last reading that was looked at: a change of a choice counts from it.
    last_reading: Mutex<Option<Reading>>,
    /// The PC's time of the last reading that was made.
    last_read_ms: Mutex<Option<u64>>,
    last_check: Mutex<Option<Instant>>,
    sign_in: Mutex<Option<oneshot::Sender<()>>>,
    runtime: tokio::runtime::Handle,
    /// Counts the looks made, for the tests.
    looks: AtomicU64,
}

impl Github {
    /// Needs a running tokio runtime: the sign-in runs on it.
    pub fn new(program: Option<PathBuf>) -> Self {
        Self {
            status: Mutex::new(Status::Unknown),
            program,
            source: Mutex::new(GithubAlerts::default()),
            last_look: Mutex::new(None),
            last_reading: Mutex::new(None),
            last_read_ms: Mutex::new(None),
            last_check: Mutex::new(None),
            sign_in: Mutex::new(None),
            runtime: tokio::runtime::Handle::current(),
            looks: AtomicU64::new(0),
        }
    }

    pub fn status(&self) -> Status {
        lock(&self.status).clone()
    }

    /// The sentence the window shows for the state now.
    pub fn sentence(&self) -> String {
        sentence(&self.status())
    }

    /// How many looks were made.
    pub fn looks(&self) -> u64 {
        self.looks.load(Ordering::SeqCst)
    }

    /// The last pull requests read, with the PC's time of that reading; none before a good
    /// look or after the connection was switched off.
    pub fn reading(&self) -> Option<(Graph, u64)> {
        let graph = lock(&self.last_reading).as_ref()?.graph.clone();
        let at = (*lock(&self.last_read_ms))?;
        Some((graph, at))
    }

    fn program(&self) -> Option<PathBuf> {
        self.program.clone().or_else(cli::find)
    }

    fn set_status(&self, status: Status) {
        *lock(&self.status) = status;
    }

    /// Whether a look is due now: none was made, or the last one is older than `LOOK_EVERY`.
    pub fn look_due(&self) -> bool {
        lock(&self.last_look).is_none_or(|at| at.elapsed() >= LOOK_EVERY)
    }

    /// Settles every alert of GitHub and forgets what was raised: the next look starts as if
    /// new. Used when the connection is switched off and when the sign-in is gone.
    pub fn settle_all(&self, alerts: &AlertService) {
        let changes = lock(&self.source).forget();
        alerts.apply(changes);
        *lock(&self.last_look) = None;
        *lock(&self.last_reading) = None;
        *lock(&self.last_read_ms) = None;
    }

    /// Counts the last reading again with the choices and projects now, without asking
    /// GitHub: a change of a choice or of the projects shows at once.
    pub fn recount(&self, alerts: &AlertService, settings: Settings) {
        let Some(reading) = lock(&self.last_reading).clone() else {
            return;
        };
        let input = Input { reading, settings };
        let changes = lock(&self.source).look(&input, unix_ms());
        alerts.apply(changes);
    }

    /// Looks now: one question and the notifications, then the alerts that changed.
    pub async fn look(&self, alerts: &AlertService, settings: Settings) {
        self.looks.fetch_add(1, Ordering::SeqCst);
        *lock(&self.last_look) = Some(Instant::now());
        let Some(program) = self.program().filter(|path| path.is_file()) else {
            self.set_status(Status::NoGh);
            return;
        };
        match fetch(&program).await {
            Ok((login, reading)) => {
                self.set_status(Status::SignedIn(login));
                *lock(&self.last_reading) = Some(reading.clone());
                *lock(&self.last_read_ms) = Some(unix_ms());
                let input = Input { reading, settings };
                let changes = lock(&self.source).look(&input, unix_ms());
                alerts.apply(changes);
            }
            Err(Problem::NotSignedIn) => {
                self.settle_all(alerts);
                self.set_status(Status::NotSignedIn);
            }
            // The last alerts stay; the window says what to do.
            Err(problem) => self.set_status(problem.into()),
        }
    }

    /// Checks the sign-in alone, with `gh auth status`, at most every `CHECK_EVERY`. Called
    /// while the window shows GitHub; nothing else is asked of GitHub.
    pub fn check_sign_in(self: &Arc<Self>, alerts: AlertService) {
        {
            let mut last = lock(&self.last_check);
            if last.is_some_and(|at| at.elapsed() < CHECK_EVERY) {
                return;
            }
            *last = Some(Instant::now());
        }
        let me = Arc::clone(self);
        self.runtime.spawn(async move {
            if lock(&me.sign_in).is_some() {
                return;
            }
            let Some(program) = me.program().filter(|path| path.is_file()) else {
                me.settle_all(&alerts);
                me.set_status(Status::NoGh);
                return;
            };
            match signed_in(&program).await {
                Ok(login) => me.set_status(Status::SignedIn(login)),
                Err(Problem::NotSignedIn) => {
                    me.settle_all(&alerts);
                    me.set_status(Status::NotSignedIn);
                }
                Err(problem) => me.set_status(problem.into()),
            }
        });
    }

    /// Starts the sign-in with `gh auth login`. Refused while `gh` is missing or a sign-in
    /// is under way.
    pub fn start_sign_in(self: &Arc<Self>) -> Result<(), &'static str> {
        let Some(program) = self.program().filter(|path| path.is_file()) else {
            return Err(NO_GH_LINE);
        };
        let (cancel, cancelled) = oneshot::channel();
        {
            let mut slot = lock(&self.sign_in);
            if slot.is_some() {
                return Err("Sign-in is already under way.");
            }
            *slot = Some(cancel);
        }
        self.set_status(Status::SigningIn(String::new()));
        let me = Arc::clone(self);
        self.runtime.spawn(async move {
            let outcome = signin::run(&program, cancelled, |code| {
                me.set_status(Status::SigningIn(code));
            })
            .await;
            *lock(&me.sign_in) = None;
            let status = match outcome {
                Outcome::Done => match signed_in(&program).await {
                    Ok(login) => {
                        // A sign-in that worked makes the next look due at once.
                        *lock(&me.last_look) = None;
                        Status::SignedIn(login)
                    }
                    Err(problem) => problem.into(),
                },
                Outcome::Cancelled => Status::NotSignedIn,
                Outcome::TimedOut | Outcome::Failed => Status::Failed,
            };
            me.set_status(status);
        });
        Ok(())
    }

    /// Ends a sign-in under way: the tool is killed.
    pub fn cancel_sign_in(&self) {
        if let Some(cancel) = lock(&self.sign_in).take() {
            let _ = cancel.send(());
        }
    }
}

/// The line the window shows when `gh` is missing.
pub const NO_GH_LINE: &str =
    "The tool gh is not on this PC. Install it from cli.github.com, then press Sign in.";

/// The loop of the GitHub connection: a tick every `TICK`.
pub async fn run(alerts: AlertService, github: Arc<Github>) {
    let mut every = tokio::time::interval(TICK);
    loop {
        every.tick().await;
        tick(&alerts, &github).await;
    }
}

/// What one tick does. Off: every alert of GitHub is settled and forgotten. On, with nobody
/// watching from its list: nothing, the state stays as it is. On, watched, and due: a look.
pub async fn tick(alerts: &AlertService, github: &Github) {
    let connection = alerts.connections().get(GITHUB);
    if !connection.on {
        github.settle_all(alerts);
        return;
    }
    if in_use(alerts, GITHUB, &connection) && github.look_due() {
        github.look(alerts, settings_of(&connection)).await;
    }
}

/// Whether the connection `id` is on and a device in its list watches it now: the alerts,
/// or a tile of its kind (`watch_tiles`). A preview on this PC (`PREVIEW_WATCHER`) counts
/// while the connection is on, whatever the list.
pub fn in_use(alerts: &AlertService, id: &str, connection: &Connection) -> bool {
    let watching = alerts.watching_devices();
    let tiles = alerts.watching_tiles(id);
    connection.on
        && (tiles.iter().any(|device| device == PREVIEW_WATCHER)
            || connection
                .devices
                .iter()
                .any(|device| watching.contains(device) || tiles.contains(device)))
}

/// The choices and the projects of the connection, as the source reads them.
pub fn settings_of(connection: &Connection) -> Settings {
    Settings {
        projects: connection.projects.clone(),
        review: connection.choice("review"),
        build_failed: connection.choice("build_failed"),
        mention: connection.choice("mention"),
    }
}

/// One look at GitHub: who is signed in, the question, and the notifications.
async fn fetch(program: &std::path::Path) -> Result<(String, Reading), Problem> {
    let login = signed_in(program).await?;
    let query = format!("query={QUERY}");
    // An answer with usable data stands even when `gh` ends with an error (an organization's
    // sign-in, say); without usable data, the failure is what it was.
    let text = match cli::run(program, &["api", "graphql", "-f", &query]).await {
        Ok(text) => text,
        Err(cli::CliError::Exit { stdout, .. }) if parse::parse_graphql(&stdout.0).is_ok() => {
            stdout.0
        }
        Err(error) => return Err(problem_of(&error)),
    };
    let graph = parse::parse_graphql(&text).map_err(|_| Problem::Failed)?;
    let text = cli::run(program, &["api", "notifications"])
        .await
        .map_err(|error| problem_of(&error))?;
    let mentions = parse::parse_mentions(&text).map_err(|_| Problem::Failed)?;
    Ok((login, Reading { graph, mentions }))
}

/// The login of the signed-in account. An older `gh` without the status as JSON is asked
/// for the login of its user.
async fn signed_in(program: &std::path::Path) -> Result<String, Problem> {
    match cli::run(program, &["auth", "status", "--json", "hosts"]).await {
        Ok(text) => parse::parse_login(&text).ok_or(Problem::NotSignedIn),
        Err(cli::CliError::Exit { stderr, .. }) if stderr.contains("unknown flag") => {
            let text = cli::run(program, &["api", "user", "--jq", ".login"])
                .await
                .map_err(|error| problem_of(&error))?;
            parse::parse_user_login(&text).ok_or(Problem::NotSignedIn)
        }
        Err(error) => Err(problem_of(&error)),
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis().min(u64::MAX as u128) as u64)
        .unwrap_or(0)
}

#[cfg(all(test, unix))]
#[path = "github/github_tests.rs"]
mod tests;
