//! OpenCode's asks while a device watches them: the bell, the lists of the working folders as
//! the truth, and the answer read again from OpenCode before it is sent. Nothing runs while the
//! asks are off or no device with both rights watches. The bell is one `event.subscribe` process
//! that only says that something changed; it is killed when it ends, which it does with the last
//! watcher, with the switch and with the app. Its lists are asked only after `service status`
//! said that the service runs, because each call would otherwise start it.

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use deck_protocol::ChatState;
use futures_util::future::join_all;
use serde_json::Value;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;
use tokio::time::Instant;

use super::book::Answer;
use super::claude::folder_name;
use super::opencode::{
    EVENTS, Kind, Waiting, Whole, message_tool, reply_args, waiting_of_form, waiting_of_permission,
};
use super::service::AskService;
use crate::chats::opencode::{
    ASKED_FOLDERS, chats_of_asks, items, percent_encode, prints_address, read_sessions, state_of,
    valid_id, working_folders,
};
use crate::chats::run::{run_capped, run_capped_for};
use crate::chats::source::Locations;
use crate::process_tree;
use crate::usage::opencode::database_path;

/// The program's name as a device shows it.
pub const SOURCE: &str = "OpenCode";
const COMMAND: &str = "opencode";
/// How often the lists are asked while the bell runs, even when it says nothing.
const LIST_EVERY: Duration = Duration::from_secs(10);
/// How often the bell checks that somebody still watches and the asks are still on.
const CHECK_EVERY: Duration = Duration::from_secs(1);
/// At most one pass of the lists a second.
const PASS_EVERY: Duration = Duration::from_secs(1);
/// The pause while there is nothing to do: a look at the chats, which starts nothing.
const IDLE: Duration = Duration::from_secs(1);
/// The most time an answer's reply may take: a reply that is cut off may still have arrived.
pub(crate) const SEND_LIMIT: Duration = Duration::from_secs(8);

/// What became of an answer sent to OpenCode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Settle {
    /// OpenCode took the answer.
    Sent,
    /// The request is not there any more, or it is not the one that was shown: nothing was sent.
    Gone,
    /// The reply failed or was cut off, and the request is no longer listed: answered elsewhere
    /// as far as can be known.
    Elsewhere,
    /// A list could not be read, or the command did not take the answer.
    Failed,
}

/// Whether the asks of OpenCode run now.
pub(crate) fn active(service: &AskService) -> bool {
    service.opencode_on() && service.somebody_watches()
}

/// How the bell is paced: the status of the service is kept this long, a bell that ran this long
/// ended healthily, and the waits after an early end. The app runs with the defaults.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Pacing {
    pub status_every: Duration,
    pub healthy: Duration,
    /// The wait after the first early end, the second, and so on; the last one for every later.
    pub backoff: [Duration; 4],
}

impl Default for Pacing {
    fn default() -> Self {
        Self {
            status_every: Duration::from_secs(60),
            healthy: Duration::from_secs(60),
            backoff: [
                Duration::from_secs(5),
                Duration::from_secs(10),
                Duration::from_secs(20),
                Duration::from_secs(60),
            ],
        }
    }
}

/// The wait after the bell ended on its own, and how many early ends in a row there are now.
/// A bell that ran for the healthy time starts again after the first wait.
pub(crate) fn wait_after_end(early: usize, ran: Duration, pacing: &Pacing) -> (Duration, usize) {
    if ran >= pacing.healthy {
        return (pacing.backoff[0], 0);
    }
    let early = early + 1;
    let index = (early - 1).min(pacing.backoff.len() - 1);
    (pacing.backoff[index], early)
}

/// Passes of the lists: at most one a second, and a pending event is never dropped.
#[derive(Default)]
pub(crate) struct Pacer {
    last: Option<Instant>,
    pending: bool,
}

impl Pacer {
    pub(crate) fn event(&mut self) {
        self.pending = true;
    }

    /// When the pending pass is due, if one is pending.
    pub(crate) fn due(&self, now: Instant) -> Option<Instant> {
        self.pending
            .then(|| self.last.map_or(now, |last| (last + PASS_EVERY).max(now)))
    }

    pub(crate) fn ran(&mut self, at: Instant) {
        self.last = Some(at);
        self.pending = false;
    }
}

/// Reads the lines of the event stream in blocks. A block with an `event` or `data` line is an
/// event, and it counts when its blank line comes; a comment, or a block with neither, does not.
#[derive(Default)]
pub(crate) struct Blocks {
    event: bool,
}

impl Blocks {
    /// Takes one line. True when an event block ends with it.
    pub(crate) fn line(&mut self, line: &str) -> bool {
        let line = line.trim_end_matches('\r');
        if line.is_empty() {
            return std::mem::take(&mut self.event);
        }
        if line.starts_with(':') {
            return false;
        }
        if line.starts_with("event:") || line.starts_with("data:") {
            self.event = true;
        }
        false
    }
}

/// Runs the bell while the asks are active, for as long as the app runs. Nothing is started while
/// no chat works. After an early end the next start waits 5, 10, 20, then 60 seconds.
pub(crate) async fn run(service: AskService) {
    run_with(service, Pacing::default()).await;
}

/// As `run`, with the pacing given.
pub(crate) async fn run_with(service: AskService, pacing: Pacing) {
    let mut status = None;
    let mut early = 0;
    loop {
        if !active(&service) {
            tokio::time::sleep(IDLE).await;
            continue;
        }
        let started = Instant::now();
        match bell(&service, &mut status, &pacing).await {
            BellEnd::Stopped => tokio::time::sleep(IDLE).await,
            BellEnd::Lost => {
                let (wait, next) = wait_after_end(early, started.elapsed(), &pacing);
                early = next;
                tokio::time::sleep(wait).await;
            }
        }
    }
}

/// How a bell ended: because nothing is to be done any more, or because its process was lost.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BellEnd {
    Stopped,
    Lost,
}

/// One bell: started only while a chat works, and after the service was seen running (asked at
/// most once in `status_every`). It runs passes of the lists at its events, at most one a second,
/// and every 10 seconds; it ends when nobody watches, when the asks are switched off, when no
/// chat works any more (and then its asks end), or when its process is lost.
async fn bell(
    service: &AskService,
    status: &mut Option<(Instant, bool)>,
    pacing: &Pacing,
) -> BellEnd {
    let Some(locations) = service.opencode_locations().cloned() else {
        return BellEnd::Stopped;
    };
    let Some(command) = locations.find_command(COMMAND) else {
        return BellEnd::Stopped;
    };
    match chats_now(&locations).await {
        Chats::Working => {}
        Chats::Idle => {
            service.end_program_asks();
            return BellEnd::Stopped;
        }
        Chats::Unreadable => return BellEnd::Stopped,
    }
    if !service_runs(&command, status, pacing.status_every).await {
        return BellEnd::Lost;
    }
    let path = format!("/api/event?types={EVENTS}");
    let args = ["api", "GET", path.as_str()];
    let mut process = Command::new(&command);
    process
        .args(args)
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    // Its own session on Unix; no console window on Windows. Its whole tree ends with the bell.
    process_tree::unseen(&mut process);
    let Ok(mut child) = process.spawn() else {
        return BellEnd::Lost;
    };
    let _tree = process_tree::Tree::new(child.id());
    let Some(stdout) = child.stdout.take() else {
        return BellEnd::Lost;
    };
    let mut lines = BufReader::new(stdout).lines();
    let mut blocks = Blocks::default();
    let mut pacer = Pacer::default();
    let mut every = tokio::time::interval(LIST_EVERY);
    let mut check = tokio::time::interval(CHECK_EVERY);
    every.tick().await;
    check.tick().await;
    reconcile(service, &locations, &command).await;
    pacer.ran(Instant::now());
    loop {
        let due = pacer.due(Instant::now());
        tokio::select! {
            line = lines.next_line() => match line {
                Ok(Some(line)) => {
                    if blocks.line(&line) {
                        pacer.event();
                    }
                }
                _ => return BellEnd::Lost,
            },
            _ = tokio::time::sleep_until(due.unwrap_or_else(Instant::now)), if due.is_some() => {
                reconcile(service, &locations, &command).await;
                pacer.ran(Instant::now());
            }
            _ = every.tick() => {
                reconcile(service, &locations, &command).await;
                pacer.ran(Instant::now());
            }
            _ = check.tick() => {
                if !active(service) {
                    return BellEnd::Stopped;
                }
                match chats_now(&locations).await {
                    Chats::Working | Chats::Unreadable => {}
                    Chats::Idle => {
                        service.end_program_asks();
                        return BellEnd::Stopped;
                    }
                }
            }
        }
    }
}

/// What the chats' database says now, read without starting anything: the list was read and a chat
/// works; it was read and no chat works; or it cannot be read, which says nothing about the chats.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Chats {
    Working,
    Idle,
    Unreadable,
}

async fn chats_now(locations: &Locations) -> Chats {
    let Some(path) = database_path(
        locations.opencode_db.as_deref(),
        locations.xdg_data_home.as_deref(),
        locations.home.as_deref(),
    ) else {
        return Chats::Unreadable;
    };
    tokio::task::spawn_blocking(move || match read_sessions(&path) {
        None => Chats::Unreadable,
        Some(sessions)
            if sessions
                .iter()
                .any(|session| state_of(session) == Some(ChatState::Working)) =>
        {
            Chats::Working
        }
        Some(_) => Chats::Idle,
    })
    .await
    .unwrap_or(Chats::Unreadable)
}

/// Whether the service runs. Asked again only when the last answer is older than `every`.
async fn service_runs(
    command: &Path,
    status: &mut Option<(Instant, bool)>,
    every: Duration,
) -> bool {
    if let Some((at, running)) = *status
        && at.elapsed() < every
    {
        return running;
    }
    let running = run_capped(command, &["service", "status"])
        .await
        .is_some_and(|bytes| prints_address(&bytes));
    *status = Some((Instant::now(), running));
    running
}

/// One pass: the lists of the working folders are read, the asks they show are raised or kept,
/// and the ones that are no longer listed end. A folder whose lists fail ends nothing.
pub(crate) async fn reconcile(service: &AskService, locations: &Locations, command: &Path) {
    let Some(path) = database_path(
        locations.opencode_db.as_deref(),
        locations.xdg_data_home.as_deref(),
        locations.home.as_deref(),
    ) else {
        return;
    };
    let read_from = path.clone();
    let Some(Some(sessions)) = tokio::task::spawn_blocking(move || read_sessions(&read_from))
        .await
        .ok()
    else {
        return;
    };
    let working: Vec<_> = sessions
        .iter()
        .filter(|session| state_of(session) == Some(ChatState::Working))
        .collect();
    let folders: Vec<String> = working_folders(&working)
        .into_iter()
        .take(ASKED_FOLDERS)
        .collect();
    let titles: HashMap<String, String> = sessions
        .iter()
        .map(|session| (session.id.clone(), session.title.clone()))
        .collect();
    let listed: HashSet<String> = titles.keys().cloned().collect();
    let answers = join_all(folders.iter().map(|folder| folder_asks(command, folder))).await;
    let complete = answers.iter().all(Option::is_some);
    let found: Vec<Waiting> = answers.into_iter().flatten().flatten().collect();
    let asking: Vec<String> = found
        .iter()
        .map(|waiting| waiting.session.clone())
        .collect();
    let chats = tokio::task::spawn_blocking(move || chats_of_asks(&path, &asking, &listed))
        .await
        .unwrap_or_default();

    // An ask whose chat is not found is left out; the same request is raised once.
    let mut wanted: Vec<(Waiting, String)> = Vec::new();
    for waiting in found {
        let Some(title) = chats
            .get(&waiting.session)
            .and_then(|chat| titles.get(chat))
        else {
            continue;
        };
        if wanted.iter().any(|(other, _)| other.key == waiting.key) {
            continue;
        }
        wanted.push((waiting, title.clone()));
    }

    let current = service.program_asks();
    for (waiting, title) in &wanted {
        match current.iter().find(|ask| ask.key == waiting.key) {
            Some(ask) if ask.waiting.same_ask(waiting) => service.renew_program(&ask.ask_id),
            Some(ask) if !ask.sending => {
                service.end_program(&ask.ask_id);
                service.raise_program(waiting.clone(), title.clone());
            }
            Some(_) => {}
            None => {
                service.raise_program(waiting.clone(), title.clone());
            }
        }
    }
    if complete {
        for ask in &current {
            if !ask.sending && !wanted.iter().any(|(waiting, _)| waiting.key == ask.key) {
                service.end_program(&ask.ask_id);
            }
        }
    }
}

/// The asks of one folder, from its permission requests and its questions. None when one of
/// the two lists cannot be read.
async fn folder_asks(command: &Path, folder: &str) -> Option<Vec<Waiting>> {
    let location = format!("location[directory]={}", percent_encode(folder));
    let permission_path = format!("/api/permission/request?{location}");
    let form_path = format!("/api/form?{location}");
    let permission_args = ["api", "GET", permission_path.as_str()];
    let form_args = ["api", "GET", form_path.as_str()];
    let (permissions, forms) = tokio::join!(
        run_capped(command, &permission_args),
        run_capped(command, &form_args),
    );
    let (permissions, forms) = (permissions?, forms?);
    let mut found = Vec::new();
    let project = folder_name(folder).to_string();
    for item in items(&permissions) {
        let Some(session) = text_of(&item, "sessionID").filter(|id| valid_id(id)) else {
            continue;
        };
        if let Some(mut waiting) = permission_of(command, session, &item).await {
            waiting.project = project.clone();
            found.push(waiting);
        }
    }
    for item in items(&forms) {
        let Some(session) = text_of(&item, "sessionID").filter(|id| valid_id(id)) else {
            continue;
        };
        if let Some(mut waiting) = waiting_of_form(session, &item) {
            waiting.project = project.clone();
            found.push(waiting);
        }
    }
    Some(found)
}

/// A permission request of `session` as an ask, with its whole command read from its message
/// for a shell request.
async fn permission_of(command: &Path, session: &str, item: &Value) -> Option<Waiting> {
    let whole = whole_command(command, session, item).await;
    waiting_of_permission(session, item, whole)
}

/// The command of a shell request's tool entry, read from its message. None when the request is
/// not a shell request, names no message, or the message does not hold the command.
async fn whole_command(command: &Path, session: &str, item: &Value) -> Option<Whole> {
    if text_of(item, "action") != Some("shell") {
        return None;
    }
    let source = item.get("source")?;
    let message = text_of(source, "messageID").filter(|id| valid_id(id))?;
    let part = text_of(source, "id").filter(|id| valid_id(id))?;
    let path = format!("/api/session/{session}/message/{message}");
    let args = ["api", "GET", path.as_str()];
    let bytes = run_capped(command, &args).await?;
    let value: Value = serde_json::from_slice(&bytes).ok()?;
    message_tool(&value, part)
}

/// The answer of a waiting ask, sent to OpenCode once its request has been read again and is
/// the very same ask. Nothing is sent when it is not, or when a list cannot be read.
pub(crate) async fn settle(
    command: &Path,
    waiting: &Waiting,
    answer: &Answer,
    may_send: &(dyn Fn() -> bool + Sync),
) -> Settle {
    settle_within(command, waiting, answer, SEND_LIMIT, may_send).await
}

/// As `settle`, with the time the reply may take given. `may_send` is asked directly before the
/// reply is started: when it says no, nothing is sent. A reply that fails or is cut off is looked
/// up once: when the request is no longer listed, the answer counted as far as can be known.
pub(crate) async fn settle_within(
    command: &Path,
    waiting: &Waiting,
    answer: &Answer,
    limit: Duration,
    may_send: &(dyn Fn() -> bool + Sync),
) -> Settle {
    let Some(args) = reply_args(waiting, answer) else {
        return Settle::Gone;
    };
    match read_again(command, waiting).await {
        Lookup::Found(again) if again.same_ask(waiting) => {}
        Lookup::Failed => return Settle::Failed,
        Lookup::Found(_) | Lookup::Missing => return Settle::Gone,
    }
    if !may_send() {
        return Settle::Gone;
    }
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    if run_capped_for(command, &words, limit).await.is_some() {
        return Settle::Sent;
    }
    match read_again(command, waiting).await {
        Lookup::Missing => Settle::Elsewhere,
        _ => Settle::Failed,
    }
}

/// What reading a request again found.
enum Lookup {
    Found(Box<Waiting>),
    Missing,
    Failed,
}

/// Reads the session's list of the request (or form) again and turns it into an ask.
async fn read_again(command: &Path, waiting: &Waiting) -> Lookup {
    let path = match waiting.kind {
        Kind::Permission => format!("/api/session/{}/permission", waiting.session),
        Kind::Question => format!("/api/session/{}/form", waiting.session),
    };
    let args = ["api", "GET", path.as_str()];
    let Some(bytes) = run_capped(command, &args).await else {
        return Lookup::Failed;
    };
    let item = items(&bytes)
        .into_iter()
        .find(|item| text_of(item, "id") == Some(waiting.request.as_str()));
    let Some(item) = item else {
        return Lookup::Missing;
    };
    let again = match waiting.kind {
        Kind::Permission => permission_of(command, &waiting.session, &item).await,
        Kind::Question => waiting_of_form(&waiting.session, &item),
    };
    match again {
        Some(again) => Lookup::Found(Box::new(again)),
        None => Lookup::Missing,
    }
}

fn text_of<'a>(item: &'a Value, key: &str) -> Option<&'a str> {
    item.get(key)?.as_str()
}

#[cfg(all(test, unix))]
#[path = "opencode_run_tests.rs"]
mod tests;
