//! The calendar of this PC (`docs/features/connections.md`): its address, the reads of it
//! every 10 minutes while a device in its list watches, the meetings read last, and the
//! alerts made from them every 15 seconds. The address is a password: it is never in a
//! sentence, a log or an error, and `Calendar` has no `Debug`.

use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use time::OffsetDateTime;

use super::address::{Address, AddressStore, parse_address};
use super::alerts::{
    AFTER_START_MS, CalendarAlerts, DEFAULT_LEAD_MIN, LEADS_MIN, Settings, Upcoming,
};
use super::fetch::{Fetched, Problem, Validators, client, fetch};
use super::read::next_meetings_flagged;
use super::state::{Status, UNKNOWN_ZONE, sentence};
use crate::alerts::book::Change;
use crate::alerts::service::AlertService;
use crate::connections::github::in_use;
use crate::connections::{CALENDAR, Connection};

/// How long after a read the next one is made, while a device in the list watches.
pub const EVERY: Duration = Duration::from_secs(10 * 60);
/// How often the calendar's loop looks at the alerts.
pub const TICK: Duration = Duration::from_secs(15);
/// How many meetings the window shows next.
pub const NEXT_SHOWN: usize = 2;
/// How far ahead a reading goes.
const READ_AHEAD_MS: u64 = 2 * 24 * 60 * 60 * 1000;
/// The most meetings a reading keeps.
const MAX_MEETINGS: usize = 200;
/// What a successful connect is told: the window's line when the file cannot be written.
const SAVE_LINE: &str = "The address could not be saved: nothing changed. Try again.";

/// A meeting the window shows: its start in milliseconds and its title.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NextMeeting {
    pub start_ms: u64,
    pub title: String,
}

struct State {
    status: Status,
    upcoming: Vec<Upcoming>,
    validators: Validators,
    last_read: Option<Instant>,
    alerts: CalendarAlerts,
    /// Raised by connect, disconnect and a switch off: a read that began before is an answer
    /// for an old address (or for nobody watching) and is thrown away.
    generation: u64,
    /// The generation of the read under way, while one is.
    in_flight: Option<u64>,
    /// The PC's time of the last read that worked.
    read_at_ms: Option<u64>,
    /// Whether the last read has a meeting in its days with a zone nobody knows.
    unknown_zone: bool,
}

/// What the calendar stands at, for the info tiles: its status, the time of its last good
/// read and the next meetings.
pub struct CalendarReading {
    pub status: Status,
    pub read_at_ms: Option<u64>,
    pub next: Vec<NextMeeting>,
}

/// What a read needs, taken when it begins.
pub struct Claim {
    address: Address,
    validators: Validators,
    generation: u64,
}

/// The calendar of this PC.
pub struct Calendar {
    address: AddressStore,
    plain_loopback: bool,
    client: reqwest::Client,
    /// Where the reads run: the window's thread never waits for one.
    runtime: tokio::runtime::Handle,
    state: Mutex<State>,
}

impl Calendar {
    /// The calendar with its address file at `path` (None: the address lives in memory).
    pub fn new(path: Option<PathBuf>) -> Self {
        Self::with(path, false)
    }

    /// Needs a running tokio runtime: the reads run on it.
    fn with(path: Option<PathBuf>, plain_loopback: bool) -> Self {
        let address = AddressStore::load(path, plain_loopback);
        let status = if address.has() {
            Status::Waiting
        } else {
            Status::NoAddress
        };
        Self {
            address,
            plain_loopback,
            client: client(),
            runtime: tokio::runtime::Handle::current(),
            state: Mutex::new(State {
                status,
                upcoming: Vec::new(),
                validators: Validators::default(),
                last_read: None,
                alerts: CalendarAlerts::default(),
                generation: 0,
                in_flight: None,
                read_at_ms: None,
                unknown_zone: false,
            }),
        }
    }

    /// The same, with plain `http://127.0.0.1` addresses taken: tests only.
    #[cfg(test)]
    pub fn for_tests(path: Option<PathBuf>) -> Self {
        Self::with(path, true)
    }

    /// Whether an address is kept: the window only learns that there is one.
    pub fn has_address(&self) -> bool {
        self.address.has()
    }

    pub fn status(&self) -> Status {
        lock(&self.state).status
    }

    /// The state in one sentence for the window, and one more when a meeting's zone is unknown.
    pub fn sentence(&self) -> String {
        let mut text = sentence(&self.status());
        if lock(&self.state).unknown_zone {
            text.push(' ');
            text.push_str(UNKNOWN_ZONE);
        }
        text
    }

    /// The calendar's state as the info tiles read it at `now_ms`.
    pub fn view(&self, now_ms: u64) -> CalendarReading {
        let (status, read_at_ms) = {
            let state = lock(&self.state);
            (state.status, state.read_at_ms)
        };
        CalendarReading {
            status,
            read_at_ms,
            next: self.next(now_ms),
        }
    }

    /// The next meetings (at most `NEXT_SHOWN`) that start at or after `now_ms`.
    pub fn next(&self, now_ms: u64) -> Vec<NextMeeting> {
        lock(&self.state)
            .upcoming
            .iter()
            .filter(|meeting| meeting.start_ms >= now_ms)
            .take(NEXT_SHOWN)
            .map(|meeting| NextMeeting {
                start_ms: meeting.start_ms,
                title: meeting.title.clone(),
            })
            .collect()
    }

    /// Keeps a pasted address. The next read is started by `start_read`; the reads that were
    /// under way for an older address are thrown away when they end.
    pub fn connect(&self, raw: &str) -> Result<(), &'static str> {
        let address = parse_address(raw, self.plain_loopback).map_err(|error| error.line())?;
        let mut state = lock(&self.state);
        self.address.save(&address).map_err(|_| SAVE_LINE)?;
        state.generation += 1;
        state.status = Status::Waiting;
        state.upcoming.clear();
        state.unknown_zone = false;
        state.validators = Validators::default();
        state.last_read = None;
        Ok(())
    }

    /// Deletes the address and forgets the meetings. The changes settle the alerts.
    pub fn disconnect(&self) -> Vec<Change> {
        let mut state = lock(&self.state);
        self.address.delete();
        state.generation += 1;
        state.status = Status::NoAddress;
        state.upcoming.clear();
        state.unknown_zone = false;
        state.validators = Validators::default();
        state.last_read = None;
        state.alerts.forget()
    }

    /// The connection is off: the meetings and the alerts are forgotten; the address stays.
    pub fn switched_off(&self) -> Vec<Change> {
        let mut state = lock(&self.state);
        if state.last_read.is_some() || !state.upcoming.is_empty() || state.in_flight.is_some() {
            state.generation += 1;
        }
        state.upcoming.clear();
        state.unknown_zone = false;
        state.last_read = None;
        state.alerts.forget()
    }

    /// Whether a read is under way.
    pub fn reading(&self) -> bool {
        lock(&self.state).in_flight.is_some()
    }

    /// Whether a read is due now, as `read_due_at` says.
    pub fn read_due(&self, watched: bool) -> bool {
        self.read_due_at(watched, Instant::now())
    }

    /// Whether a read is due at `at`. None has been made since connect: due at once. Otherwise
    /// the last one must be ten minutes old. While the last one failed for a reason that comes
    /// back by itself (no internet, too many asks, another failure), it is due every ten
    /// minutes even when nobody watches; a wrong address, or a calendar that worked, is read
    /// again only while a device in the list watches.
    pub fn read_due_at(&self, watched: bool, at: Instant) -> bool {
        if !self.has_address() {
            return false;
        }
        let state = lock(&self.state);
        if state.in_flight == Some(state.generation) {
            return false;
        }
        match state.last_read {
            None => true,
            Some(last) if at.saturating_duration_since(last) < EVERY => false,
            Some(_) => match state.status {
                Status::WrongAddress | Status::Connected { .. } => watched,
                _ => true,
            },
        }
    }

    /// Starts one read now, on the runtime. Nothing is started while one for this address
    /// is under way, or when there is no address.
    pub fn start_read(self: &Arc<Self>, now_ms: u64) {
        let Some(claim) = self.claim() else {
            return;
        };
        let me = Arc::clone(self);
        self.runtime.spawn(async move {
            me.finish(claim, now_ms).await;
        });
    }

    /// One read now, waiting for its answer. The same rules as `start_read`.
    pub async fn fetch_now(&self, now_ms: u64) {
        if let Some(claim) = self.claim() {
            self.finish(claim, now_ms).await;
        }
    }

    fn claim(&self) -> Option<Claim> {
        let mut state = lock(&self.state);
        if state.in_flight == Some(state.generation) {
            return None;
        }
        let address = self.address.current()?;
        state.in_flight = Some(state.generation);
        Some(Claim {
            address,
            validators: state.validators.clone(),
            generation: state.generation,
        })
    }

    async fn finish(&self, claim: Claim, now_ms: u64) {
        let result = fetch(&self.client, &claim.address, &claim.validators).await;
        let mut state = lock(&self.state);
        if state.in_flight == Some(claim.generation) {
            state.in_flight = None;
        }
        if state.generation != claim.generation {
            return;
        }
        state.last_read = Some(Instant::now());
        match result {
            Ok(Fetched::NotChanged) => state.read_at_ms = Some(now_ms),
            Ok(Fetched::Body { bytes, validators }) => {
                let (upcoming, unknown_zone) = read(&bytes, now_ms);
                state.upcoming = upcoming;
                state.unknown_zone = unknown_zone;
                state.validators = validators;
                state.read_at_ms = Some(now_ms);
            }
            Err(problem) => {
                state.status = status_of(problem);
                return;
            }
        }
        let next = state
            .upcoming
            .iter()
            .filter(|meeting| meeting.start_ms >= now_ms)
            .count();
        state.status = Status::Connected { next };
    }

    /// The alert changes for the meetings read last, at `now_ms`.
    pub fn changes(&self, now_ms: u64, settings: Settings) -> Vec<Change> {
        let mut state = lock(&self.state);
        let State {
            upcoming, alerts, ..
        } = &mut *state;
        alerts.look(upcoming, now_ms, settings)
    }
}

/// The reading as the alerts and the window need it: the meetings from five minutes ago on,
/// up to two days ahead.
fn read(bytes: &[u8], now_ms: u64) -> (Vec<Upcoming>, bool) {
    let from = now_ms.saturating_sub(AFTER_START_MS);
    let (Some(from), Some(until)) = (at(from), at(now_ms.saturating_add(READ_AHEAD_MS))) else {
        return (Vec::new(), false);
    };
    let (meetings, unknown_zone) = next_meetings_flagged(bytes, from, until, MAX_MEETINGS);
    let upcoming = meetings
        .into_iter()
        .filter_map(|meeting| {
            let start_ms = u64::try_from(meeting.start.unix_timestamp())
                .ok()?
                .checked_mul(1000)?;
            Some(Upcoming {
                uid: meeting.uid,
                start_ms,
                title: meeting.title,
            })
        })
        .collect();
    (upcoming, unknown_zone)
}

fn at(ms: u64) -> Option<OffsetDateTime> {
    OffsetDateTime::from_unix_timestamp(i64::try_from(ms / 1000).ok()?).ok()
}

fn status_of(problem: Problem) -> Status {
    match problem {
        Problem::WrongAddress => Status::WrongAddress,
        Problem::TooOften => Status::TooOften,
        Problem::NoInternet => Status::NoInternet,
        Problem::Failed => Status::Failed,
    }
}

/// The alert settings of the connection: the minutes (5, 10 or 30; 10 at first) and whether
/// the title is said ("Hide what it is about" switches it off; the name is then "Meeting").
pub fn settings_of(connection: &Connection) -> Settings {
    let lead = connection
        .lead
        .filter(|minutes| LEADS_MIN.contains(minutes))
        .unwrap_or(DEFAULT_LEAD_MIN);
    Settings {
        lead_min: lead,
        titles: connection.choice("titles"),
    }
}

/// The loop of the calendar: every 15 seconds it looks at the alerts; it reads the calendar
/// when a read is due (see `Calendar::read_due_at`), and makes the alerts only while a device
/// in the connection's list watches.
pub async fn run(alerts: AlertService, calendar: Arc<Calendar>) {
    let mut every = tokio::time::interval(TICK);
    loop {
        every.tick().await;
        tick(&alerts, &calendar).await;
    }
}

/// What one tick does (see `run`).
pub async fn tick(alerts: &AlertService, calendar: &Arc<Calendar>) {
    let connection = alerts.connections().get(CALENDAR);
    if !connection.on {
        alerts.apply(calendar.switched_off());
        return;
    }
    let watched = in_use(alerts, CALENDAR, &connection);
    let now = crate::alerts::service::unix_ms();
    if calendar.read_due(watched) {
        calendar.start_read(now);
    }
    if watched {
        alerts.apply(calendar.changes(now, settings_of(&connection)));
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
#[path = "service_tests.rs"]
mod tests;
