//! The asks of the PC, joined: the book, the devices that watch them, the answers, the local
//! listener that Claude Code's hook calls, and the last five answers for the window. Silence
//! on every road out of a waiting ask: no device, the time over, the connection gone, the app
//! closed, a failure of the worker. An allow comes only from `answer`, from a device that was
//! shown the ask and has both rights now, and only for an ask that fits it.

use std::collections::{BTreeSet, HashMap, VecDeque};
use std::io;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use deck_protocol::Scope;
use rand::RngCore;
use tokio::sync::{oneshot, watch};

use super::ASK_TIME_MS;
use super::book::deadline_from;
use super::book::{Answer, AnswerError, Ask, Book, Content, Outcome, Picked, View};
use super::claude::{self, Request};
use super::listen::{AskFn, Listener, Reply};
use super::opencode::{Kind, Waiting};
use super::opencode_run::{self, Settle};
use crate::chats::source::Locations;

/// Whether a device holds a right now. Read at each step, so that a right taken away counts at once.
pub type Holds = Arc<dyn Fn(&str, Scope) -> bool + Send + Sync>;

/// The title of the chat a request names, when the PC knows that chat: None otherwise.
pub type TitleFn = Arc<dyn Fn(&str) -> Option<String> + Send + Sync>;

/// How many answers the window is shown.
const RECENT: usize = 5;
/// How long no device may watch the asks, with both rights, before the asks that wait end.
const NOBODY_WATCHING: Duration = Duration::from_secs(3);
/// How many characters of the first line of an ask the window is shown.
const FIRST_LINE_CHARS: usize = 120;

/// One ask as a device is shown it: waiting with its content, or ended without it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OwnedView {
    Waiting { ask: Box<Ask>, left_ms: u64 },
    Ended { id: String, outcome: Outcome },
}

/// One of the last answers, for the window: what was done, from which device, and the first
/// line of the ask. Kept in memory only.
#[derive(Clone, PartialEq, Eq)]
pub struct RecentAnswer {
    pub outcome: Outcome,
    pub device: String,
    pub at_ms: u64,
    pub first_line: String,
    /// The program the ask came from: "Claude" or "OpenCode".
    pub source: String,
}

impl std::fmt::Debug for RecentAnswer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "RecentAnswer {{ outcome: {:?}, device: {}, at_ms: {} }}",
            self.outcome, self.device, self.at_ms
        )
    }
}

/// A waiting ask's way back: a Claude Code hook waits for the answer, or OpenCode is answered by
/// its own command, which is run when the answer comes.
enum Pending {
    Hook {
        tx: oneshot::Sender<Answer>,
        request: Request,
        /// "Claude" or "Codex": the program that asked.
        source: &'static str,
    },
    Program(Waiting),
}

/// A waiting ask of OpenCode as the PC knows it: its name on the PC, and what it asks.
#[derive(Clone)]
pub(crate) struct ProgramAsk {
    pub key: String,
    pub ask_id: String,
    pub sending: bool,
    pub waiting: Waiting,
}

/// The outcome an answer gives its ask.
fn outcome_of(answer: &Answer) -> Outcome {
    match answer {
        Answer::Allow => Outcome::Allowed,
        Answer::Deny => Outcome::Denied,
        Answer::Questions(_) => Outcome::Answered,
    }
}

struct Inner {
    book: Mutex<Book>,
    pending: Mutex<HashMap<String, Pending>>,
    changes: watch::Sender<u64>,
    /// How many watches each device holds: a device with one is shown the asks.
    watchers: Mutex<HashMap<String, usize>>,
    holds: OnceLock<Holds>,
    titles: OnceLock<TitleFn>,
    recent: Mutex<VecDeque<RecentAnswer>>,
    listener: Mutex<Option<Listener>>,
    /// Since when no device watches the asks with both rights; None while one does.
    unwatched_since: Mutex<Option<tokio::time::Instant>>,
    /// OpenCode's folder of this PC, bound once: its command is found through it.
    opencode: OnceLock<Locations>,
    /// Whether OpenCode's asks are on: off until the person switches them on.
    opencode_on: AtomicBool,
    /// Whether Codex's asks are answered from devices: off until the person switches them on.
    codex_on: AtomicBool,
}

/// The asks of this PC. Cheap to clone.
#[derive(Clone)]
pub struct AskService {
    inner: Arc<Inner>,
}

/// One device's watch of the asks; the device is shown them while it is held.
pub struct AskWatch {
    inner: Arc<Inner>,
    device: String,
    pub changes: watch::Receiver<u64>,
}

impl Drop for AskWatch {
    fn drop(&mut self) {
        {
            let mut watchers = lock(&self.inner.watchers);
            if let Some(count) = watchers.get_mut(&self.device) {
                *count -= 1;
                if *count == 0 {
                    watchers.remove(&self.device);
                }
            }
        }
        note_watchers(&self.inner);
    }
}

impl AskService {
    /// Needs a running tokio runtime: the expiry of the asks runs on it.
    pub fn start() -> Self {
        let (changes, _) = watch::channel(0);
        let inner = Arc::new(Inner {
            book: Mutex::new(Book::default()),
            pending: Mutex::new(HashMap::new()),
            changes,
            watchers: Mutex::new(HashMap::new()),
            holds: OnceLock::new(),
            titles: OnceLock::new(),
            recent: Mutex::new(VecDeque::new()),
            listener: Mutex::new(None),
            unwatched_since: Mutex::new(None),
            opencode: OnceLock::new(),
            opencode_on: AtomicBool::new(false),
            codex_on: AtomicBool::new(false),
        });
        let service = Self { inner };
        tokio::spawn(run_expiry(service.clone()));
        service
    }

    /// Gives the service the titles of the chats it knows, by the session a request names.
    pub fn bind_titles(&self, titles: TitleFn) {
        let _ = self.inner.titles.set(titles);
    }

    /// Gives the service the rights of the paired devices, as they are now. Until it is given
    /// them, no device holds any right.
    pub fn bind_rights(&self, holds: Holds) {
        let _ = self.inner.holds.set(holds);
    }

    fn holds(&self, device: &str, scope: Scope) -> bool {
        holds_in(&self.inner, device, scope)
    }

    fn holds_both(&self, device: &str) -> bool {
        holds_both_in(&self.inner, device)
    }

    /// A device whose list of the asks is sent now is shown the asks that wait, when it holds
    /// both rights: that is the moment it is shown them, not before.
    pub fn admit(&self, device: &str) {
        if !(self.holds(device, Scope::ChatsAnswer) && self.holds(device, Scope::ChatsRead)) {
            return;
        }
        let mut book = lock(&self.inner.book);
        if book.admit(device) {
            drop(book);
            self.changed();
        }
    }

    /// A device watches the asks: it is shown the ones raised while it watches.
    pub fn watch(&self, device: &str) -> AskWatch {
        *lock(&self.inner.watchers)
            .entry(device.to_string())
            .or_insert(0) += 1;
        note_watchers(&self.inner);
        AskWatch {
            inner: Arc::clone(&self.inner),
            device: device.to_string(),
            changes: self.inner.changes.subscribe(),
        }
    }

    /// The devices that watch the asks now and hold both rights: those shown a new ask.
    fn receivers(&self) -> BTreeSet<String> {
        let watching: Vec<String> = lock(&self.inner.watchers).keys().cloned().collect();
        watching
            .into_iter()
            .filter(|device| self.holds_both(device))
            .collect()
    }

    /// Counts the changes of the asks: the watching devices are sent the list again.
    pub fn changes(&self) -> watch::Receiver<u64> {
        self.inner.changes.subscribe()
    }

    fn changed(&self) {
        self.inner
            .changes
            .send_modify(|count| *count = count.wrapping_add(1));
    }

    /// What a device is shown now: its waiting asks while it holds both rights, then the ones
    /// that ended. A device whose right was taken is not shown a waiting ask any more.
    pub fn view(&self, device: &str) -> Vec<OwnedView> {
        let now = unix_ms();
        let may_see = self.holds_both(device);
        lock(&self.inner.book)
            .view(device, now)
            .into_iter()
            .filter(|view| may_see || matches!(view, View::Ended { .. }))
            .map(|view| match view {
                View::Waiting { ask, left_ms } => OwnedView::Waiting {
                    ask: Box::new(ask.clone()),
                    left_ms,
                },
                View::Ended { id, outcome } => OwnedView::Ended {
                    id: id.to_string(),
                    outcome,
                },
            })
            .collect()
    }

    /// The last answers, oldest first.
    pub fn recent(&self) -> Vec<RecentAnswer> {
        lock(&self.inner.recent).iter().cloned().collect()
    }

    /// The hook's request: reads it, shows it to the devices watching with both rights, and
    /// waits for one of them, at most the time of an ask. Every other way out is silence: no
    /// device, a malformed request, the time over, the connection closed, the app closed.
    pub async fn ask(&self, body: Vec<u8>, closed: oneshot::Receiver<()>) -> Reply {
        self.hook_ask(body, closed, false).await
    }

    /// The same for Codex's hook: only while Codex's asks are on, shown to the devices with the
    /// answer right, and never a question with choices (Codex has no answer of that kind).
    pub async fn ask_codex(&self, body: Vec<u8>, closed: oneshot::Receiver<()>) -> Reply {
        self.hook_ask(body, closed, true).await
    }

    async fn hook_ask(&self, body: Vec<u8>, closed: oneshot::Receiver<()>, codex: bool) -> Reply {
        let request = claude::parse_request(&body)?;
        if codex && matches!(request.content, Content::Questions(_)) {
            return None;
        }
        let source: &'static str = if codex { "Codex" } else { "Claude" };
        let shown = if codex {
            self.codex_receivers()
        } else {
            self.receivers()
        };
        if shown.is_empty() {
            return None;
        }
        let now = unix_ms();
        let id = random_id();
        let title = self
            .inner
            .titles
            .get()
            .and_then(|titles| titles(&request.session))
            .unwrap_or_default();
        let (tx, rx) = oneshot::channel();
        {
            let mut book = lock(&self.inner.book);
            let mut pending = lock(&self.inner.pending);
            book.raise(Ask {
                id: id.clone(),
                source: source.to_string(),
                title,
                project: request.project.clone(),
                since_ms: now,
                deadline_ms: deadline_from(now),
                content: request.content.clone(),
                deny_only: request.deny_only,
                shown_to: shown,
                choices_only: false,
            });
            pending.insert(
                id.clone(),
                Pending::Hook {
                    tx,
                    request: request.clone(),
                    source,
                },
            );
        }
        self.changed();
        let time_over = tokio::time::sleep(Duration::from_millis(ASK_TIME_MS));
        tokio::pin!(time_over);
        // The answer is looked at first: a device that was given one is never answered with silence.
        tokio::select! {
            biased;
            answer = rx => match answer {
                Ok(answer) => claude::decision(&answer, &request),
                // Dropped without an answer: the app closed or the ask expired.
                Err(_) => None,
            },
            _ = &mut time_over => {
                self.end_waiting(&id, Outcome::TooLate);
                None
            }
            _ = closed => {
                self.end_waiting(&id, Outcome::Elsewhere);
                None
            }
        }
    }

    /// Ends a waiting ask without an answer, and drops its way back: its hook gets silence.
    fn end_waiting(&self, id: &str, outcome: Outcome) {
        let mut book = lock(&self.inner.book);
        let mut pending = lock(&self.inner.pending);
        pending.remove(id);
        if book.end(id, outcome, unix_ms()) {
            drop(pending);
            drop(book);
            self.changed();
        }
    }

    /// An answer from a device to a waiting ask of Claude Code. It is taken once, only from a
    /// device that was shown the ask and holds both rights now, and only when it fits the ask.
    /// An answer that does not fit leaves the ask waiting. An ask of another program is not
    /// answered here.
    pub fn answer(&self, device: &str, ask_id: &str, answer: Answer) -> Result<(), AnswerError> {
        let rights = self.holds(device, Scope::ChatsAnswer) && self.holds(device, Scope::ChatsRead);
        let now = unix_ms();
        let mut book = lock(&self.inner.book);
        let mut pending = lock(&self.inner.pending);
        let (request, source) = match pending.get(ask_id) {
            Some(Pending::Hook {
                request, source, ..
            }) => (request.clone(), *source),
            _ => return Err(AnswerError::Gone),
        };
        let allowed = rights && (source == "Claude" || self.codex_on());
        if claude::decision(&answer, &request).is_none() {
            return Err(AnswerError::Invalid);
        }
        let taken = book.answer(ask_id, device, allowed, &answer, now)?;
        let Some(Pending::Hook { tx, .. }) = pending.remove(ask_id) else {
            return Err(AnswerError::Gone);
        };
        let outcome = match taken {
            Answer::Allow => Outcome::Allowed,
            Answer::Deny => Outcome::Denied,
            Answer::Questions(_) => Outcome::Answered,
        };
        let said = first_line(&request.content, Some(&taken));
        let _ = tx.send(taken);
        drop(pending);
        drop(book);
        self.remember(RecentAnswer {
            outcome,
            device: device.to_string(),
            at_ms: now,
            first_line: said,
            source: source.to_string(),
        });
        self.changed();
        Ok(())
    }

    /// Whether Codex's asks are answered from devices now.
    pub fn codex_on(&self) -> bool {
        self.inner.codex_on.load(Ordering::SeqCst)
    }

    /// Switches Codex's asks on or off. Off, nothing is shown or taken for Codex.
    pub fn set_codex_on(&self, on: bool) {
        self.inner.codex_on.store(on, Ordering::SeqCst);
        if !on {
            let mut book = lock(&self.inner.book);
            let mut pending = lock(&self.inner.pending);
            pending.retain(|_, entry| {
                !matches!(
                    entry,
                    Pending::Hook {
                        source: "Codex",
                        ..
                    }
                )
            });
            book.clear_source("Codex");
        }
        self.changed();
    }

    /// The devices that watch the asks with both rights, while Codex's asks are on.
    fn codex_receivers(&self) -> BTreeSet<String> {
        if self.codex_on() {
            self.receivers()
        } else {
            BTreeSet::new()
        }
    }

    /// An answer from a device to any waiting ask. An ask of Claude Code is answered as `answer`
    /// does. An ask of OpenCode is checked against the same rights and the shown ask, then it is
    /// read again from OpenCode and only then sent as OpenCode's own command. An answer is taken
    /// once: while it is being sent, another one finds the ask gone. A failed command is told,
    /// and the ask keeps waiting.
    pub async fn answer_chat(
        &self,
        device: &str,
        ask_id: &str,
        answer: Answer,
    ) -> Result<(), AnswerError> {
        let is_hook = matches!(
            lock(&self.inner.pending).get(ask_id),
            Some(Pending::Hook { .. })
        );
        if is_hook {
            return self.answer(device, ask_id, answer);
        }
        let allowed =
            self.holds(device, Scope::ChatsAnswer) && self.holds(device, Scope::ChatsRead);
        let waiting = {
            let book = lock(&self.inner.book);
            let mut pending = lock(&self.inner.pending);
            if !self.opencode_on() {
                return Err(AnswerError::Gone);
            }
            let Some(Pending::Program(waiting)) = pending.get_mut(ask_id) else {
                return Err(AnswerError::Gone);
            };
            if waiting.sending {
                return Err(AnswerError::Gone);
            }
            book.may_answer(ask_id, device, allowed, &answer)?;
            if let Answer::Questions(picked) = &answer
                && picked.iter().any(|pick| !pick.own_text.is_empty())
            {
                return Err(AnswerError::Invalid);
            }
            waiting.sending = true;
            waiting.clone()
        };
        let settled = match self
            .inner
            .opencode
            .get()
            .and_then(|locations| locations.find_command("opencode"))
        {
            Some(command) => {
                let may_send = || self.may_send(device, ask_id, &answer);
                opencode_run::settle(&command, &waiting, &answer, &may_send).await
            }
            None => Settle::Failed,
        };
        let now = unix_ms();
        let mut book = lock(&self.inner.book);
        let mut pending = lock(&self.inner.pending);
        match settled {
            Settle::Sent => {
                pending.remove(ask_id);
                let outcome = outcome_of(&answer);
                book.end(ask_id, outcome, now);
                drop(pending);
                drop(book);
                self.remember(RecentAnswer {
                    outcome,
                    device: device.to_string(),
                    at_ms: now,
                    first_line: first_line(&waiting.shown, Some(&answer)),
                    source: opencode_run::SOURCE.to_string(),
                });
                self.changed();
                Ok(())
            }
            Settle::Gone => {
                pending.remove(ask_id);
                book.end(ask_id, Outcome::Elsewhere, now);
                drop(pending);
                drop(book);
                self.changed();
                Err(AnswerError::Gone)
            }
            Settle::Elsewhere => {
                // Sent as far as can be known: the request is no longer listed.
                pending.remove(ask_id);
                book.end(ask_id, Outcome::Elsewhere, now);
                drop(pending);
                drop(book);
                self.changed();
                Ok(())
            }
            Settle::Failed => {
                if let Some(Pending::Program(waiting)) = pending.get_mut(ask_id) {
                    waiting.sending = false;
                }
                Err(AnswerError::Failed)
            }
        }
    }

    /// Binds OpenCode's folder of this PC, and starts its bell: it runs only while the asks are
    /// on and a device with both rights watches. Needs the runtime.
    pub fn bind_opencode(&self, locations: Locations) {
        if self.inner.opencode.set(locations).is_ok() {
            tokio::spawn(opencode_run::run(self.clone()));
        }
    }

    /// Binds OpenCode's folder of this PC, without starting the bell: the bell is run by the caller.
    #[cfg(all(test, unix))]
    pub(crate) fn bind_locations(&self, locations: Locations) {
        let _ = self.inner.opencode.set(locations);
    }

    /// Switches OpenCode's asks on or off. Off ends every ask of OpenCode that waits, so that
    /// nothing is allowed after it.
    pub fn set_opencode(&self, on: bool) {
        // Under the locks that raising, renewing and sending take: a pass that is under way
        // cannot raise an ask after this, and an answer that is being sent finds nothing.
        let mut book = lock(&self.inner.book);
        let mut pending = lock(&self.inner.pending);
        self.inner.opencode_on.store(on, Ordering::SeqCst);
        let mut ended = false;
        if !on {
            let ids: Vec<String> = pending
                .iter()
                .filter(|(_, pending)| matches!(pending, Pending::Program(_)))
                .map(|(id, _)| id.clone())
                .collect();
            for id in ids {
                pending.remove(&id);
                ended |= book.end(&id, Outcome::Elsewhere, unix_ms());
            }
        }
        drop(pending);
        drop(book);
        if ended {
            self.changed();
        }
    }

    /// Whether an answer of OpenCode may be sent now: the switch is on, the device still holds
    /// both rights and was shown the ask, and the ask is the one being sent.
    fn may_send(&self, device: &str, ask_id: &str, answer: &Answer) -> bool {
        if !self.opencode_on() || !self.holds_both(device) {
            return false;
        }
        let book = lock(&self.inner.book);
        let pending = lock(&self.inner.pending);
        matches!(pending.get(ask_id), Some(Pending::Program(waiting)) if waiting.sending)
            && book.may_answer(ask_id, device, true, answer).is_ok()
    }

    /// Whether OpenCode's asks are on.
    pub fn opencode_on(&self) -> bool {
        self.inner.opencode_on.load(Ordering::SeqCst)
    }

    /// OpenCode's folder of this PC, once it is bound.
    pub(crate) fn opencode_locations(&self) -> Option<&Locations> {
        self.inner.opencode.get()
    }

    /// Whether a device with both rights watches the asks now.
    pub(crate) fn somebody_watches(&self) -> bool {
        !self.receivers().is_empty()
    }

    /// The asks of OpenCode that wait, each with its name on the PC.
    pub(crate) fn program_asks(&self) -> Vec<ProgramAsk> {
        lock(&self.inner.pending)
            .iter()
            .filter_map(|(ask_id, pending)| match pending {
                Pending::Program(waiting) => Some(ProgramAsk {
                    key: waiting.key.clone(),
                    ask_id: ask_id.clone(),
                    sending: waiting.sending,
                    waiting: waiting.clone(),
                }),
                Pending::Hook { .. } => None,
            })
            .collect()
    }

    /// Shows an ask of OpenCode to the devices that watch with both rights now. False, and
    /// nothing is raised, when none does.
    pub(crate) fn raise_program(&self, waiting: Waiting, title: String) -> bool {
        let shown = self.receivers();
        if shown.is_empty() {
            return false;
        }
        let now = unix_ms();
        let id = random_id();
        let ask = Ask {
            id: id.clone(),
            source: opencode_run::SOURCE.to_string(),
            title,
            project: waiting.project.clone(),
            since_ms: now,
            deadline_ms: deadline_from(now),
            content: waiting.shown.clone(),
            deny_only: waiting.deny_only,
            shown_to: shown,
            choices_only: waiting.kind == Kind::Question,
        };
        {
            let mut book = lock(&self.inner.book);
            let mut pending = lock(&self.inner.pending);
            // The switch is read under the same locks that the switch off takes.
            if !self.opencode_on() {
                return false;
            }
            book.raise(ask);
            pending.insert(id, Pending::Program(waiting));
        }
        self.changed();
        true
    }

    /// Gives a waiting ask of OpenCode a new time of its own: its program still lists it.
    pub(crate) fn renew_program(&self, ask_id: &str) {
        let renewed = {
            let mut book = lock(&self.inner.book);
            self.opencode_on() && book.renew(ask_id, unix_ms())
        };
        if renewed {
            self.changed();
        }
    }

    /// Ends a waiting ask of OpenCode as answered elsewhere: its program no longer lists it.
    pub(crate) fn end_program(&self, ask_id: &str) {
        self.end_waiting(ask_id, Outcome::Elsewhere);
    }

    /// Ends every ask of OpenCode that waits, as answered elsewhere: no chat works any more.
    pub(crate) fn end_program_asks(&self) {
        for ask in self.program_asks() {
            self.end_program(&ask.ask_id);
        }
    }

    fn remember(&self, answer: RecentAnswer) {
        let mut recent = lock(&self.inner.recent);
        recent.push_back(answer);
        while recent.len() > RECENT {
            recent.pop_front();
        }
    }

    /// Drops every ask and its way back: the app is closing, and nothing is allowed by it.
    pub fn close(&self) {
        let mut book = lock(&self.inner.book);
        let mut pending = lock(&self.inner.pending);
        book.clear();
        pending.clear();
        drop(pending);
        drop(book);
        self.changed();
    }

    /// Drops the asks whose time is over and the ended ones that are kept long enough. An ask
    /// that no device holding its right was shown any more, or that nobody has watched for
    /// `NOBODY_WATCHING`, ends in silence at once.
    pub(crate) fn expire(&self) {
        let now = unix_ms();
        let mut book = lock(&self.inner.book);
        let mut pending = lock(&self.inner.pending);
        let due = book.expire(now);
        for id in &due {
            pending.remove(id);
        }
        book.prune(now);
        drop(pending);
        drop(book);
        if !due.is_empty() {
            self.changed();
        }
        let nobody = lock(&self.inner.unwatched_since)
            .is_some_and(|since| since.elapsed() >= NOBODY_WATCHING);
        let waiting = lock(&self.inner.book).waiting_shown();
        for (id, shown) in waiting {
            let answerable = shown.iter().any(|device| self.holds_both(device));
            if nobody || !answerable {
                self.end_waiting(&id, Outcome::Elsewhere);
            }
        }
    }

    /// Starts the listener Claude Code's hook calls, on loopback, with the secret it needs.
    /// The port is kept in `port_file`. Returns the address it listens on.
    pub async fn listen(
        &self,
        port_file: Option<PathBuf>,
        secret: String,
    ) -> io::Result<SocketAddr> {
        let listener = super::listen::start(port_file, secret, self.ask_fn()).await?;
        Ok(self.install(listener))
    }

    /// Starts the listener at exactly `port`, as the settings file has it after a restart.
    pub async fn listen_at(&self, port: u16, secret: String) -> io::Result<SocketAddr> {
        let listener = super::listen::start_at(port, secret, self.ask_fn()).await?;
        Ok(self.install(listener))
    }

    fn ask_fn(&self) -> AskFn {
        let me = self.clone();
        Arc::new(move |body, closed| {
            let me = me.clone();
            Box::pin(async move { me.ask(body, closed).await })
        })
    }

    fn install(&self, listener: Listener) -> SocketAddr {
        let addr = listener.addr;
        *lock(&self.inner.listener) = Some(listener);
        addr
    }

    /// Stops the listener: nothing reaches the asks through it any more.
    pub fn stop_listening(&self) {
        lock(&self.inner.listener).take();
    }
}

fn holds_in(inner: &Inner, device: &str, scope: Scope) -> bool {
    inner.holds.get().is_some_and(|holds| holds(device, scope))
}

fn holds_both_in(inner: &Inner, device: &str) -> bool {
    holds_in(inner, device, Scope::ChatsAnswer) && holds_in(inner, device, Scope::ChatsRead)
}

/// Starts the time of `NOBODY_WATCHING` when no device watches the asks with both rights, and
/// stops it when one does.
fn note_watchers(inner: &Inner) {
    let watching: Vec<String> = lock(&inner.watchers).keys().cloned().collect();
    let somebody = watching.iter().any(|device| holds_both_in(inner, device));
    let mut since = lock(&inner.unwatched_since);
    *since = if somebody {
        None
    } else {
        since.or_else(|| Some(tokio::time::Instant::now()))
    };
}

async fn run_expiry(service: AskService) {
    let mut every = tokio::time::interval(Duration::from_secs(1));
    loop {
        every.tick().await;
        service.expire();
    }
}

/// The first line of what an ask is about, cut to the window's length. A command in the tool
/// form is its command; another tool is its name and the first line of its input. A question
/// that was answered is listed with its answer: "Which color? Green".
fn first_line(content: &Content, answer: Option<&Answer>) -> String {
    let text = match (content, answer) {
        (Content::Command { command, .. }, _) => command.clone(),
        (Content::File { file, .. }, _) => file.clone(),
        (Content::Tool { tool, detail }, _) => tool_line(tool, detail),
        (Content::Questions(questions), Some(Answer::Questions(picked))) => questions
            .iter()
            .zip(picked)
            .map(|(question, picked)| {
                let words = answer_words(question, picked);
                format!("{} {words}", first_of(&question.text))
                    .trim_end()
                    .to_string()
            })
            .collect::<Vec<_>>()
            .join("; "),
        (Content::Questions(questions), _) => questions
            .first()
            .map(|question| first_of(&question.text))
            .unwrap_or_default(),
    };
    first_of(&text).chars().take(FIRST_LINE_CHARS).collect()
}

/// The first line of a text, empty when there is none.
fn first_of(text: &str) -> String {
    text.lines().next().unwrap_or_default().trim().to_string()
}

/// A tool's listing: the command of a Bash call, or the tool's name with the first line of its input.
fn tool_line(tool: &str, detail: &str) -> String {
    if tool == "Bash"
        && let Some(command) = detail
            .lines()
            .find_map(|line| line.strip_prefix("command: "))
    {
        return command.to_string();
    }
    match detail.lines().next() {
        Some(first) if !first.trim().is_empty() => format!("{tool}: {first}"),
        _ => tool.to_string(),
    }
}

/// The words of an answer to one question: the names chosen, then one's own text's first line.
fn answer_words(question: &super::book::Question, picked: &Picked) -> String {
    let mut words: Vec<String> = picked
        .chosen
        .iter()
        .filter_map(|&index| question.choices.get(index))
        .map(|choice| choice.name.clone())
        .collect();
    let own = first_of(&picked.own_text);
    if !own.is_empty() {
        words.push(own);
    }
    words.join(", ")
}

fn random_id() -> String {
    let mut bytes = [0u8; 16];
    rand::rngs::OsRng.fill_bytes(&mut bytes);
    hex::encode(bytes)
}

fn unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis().min(u64::MAX as u128) as u64)
        .unwrap_or(0)
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
#[path = "service_tests.rs"]
mod tests;
