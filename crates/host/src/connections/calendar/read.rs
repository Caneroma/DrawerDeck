//! The meetings of a calendar file: `next_meetings` gives the next ones in a window, in
//! order, with their start, end, title and UID. A changed single date (RECURRENCE-ID)
//! replaces its own; a cancelled one or a free one (TRANSP:TRANSPARENT) is left out; a
//! whole day is left out. A title is cleaned like a timer's name, at most 80 characters,
//! and "Meeting" when nothing is left. `Debug` leaves the title out.
//!
//! The file is read as far as its limits go: the first 5 MB, the first 20000 events,
//! at most 64 zones, and a work budget for the whole file (see `repeat`). Nothing is
//! written, logged or sent here; the caller reads the file and keeps what it needs.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use time::OffsetDateTime;

use super::civil::{DAY, Kind, days_from_civil, parse_stamp};
use super::lines::{self, Prop, unescape};
use super::repeat::{Parsed, Rule, Work, occurrences, parse_rule};
use super::zone::Zone;

/// The most bytes of a file that are read.
pub const MAX_BYTES: usize = 5 * 1024 * 1024;
/// The most events (VEVENT blocks) that are read.
pub const MAX_EVENTS: usize = 20_000;
/// The most zones (VTIMEZONE blocks) that are read.
pub const MAX_ZONES: usize = 64;
/// The most characters of a title.
pub const MAX_TITLE_CHARS: usize = 80;
/// The title of a meeting with no words.
pub const NO_TITLE: &str = "Meeting";
/// What the whole file may spend (see `repeat::Work`).
const READ_WORK: u64 = 10_000_000;

/// The properties an event keeps; the others are not read.
const KEPT: [&str; 11] = [
    "DTSTART",
    "DTEND",
    "DURATION",
    "RRULE",
    "RDATE",
    "EXDATE",
    "RECURRENCE-ID",
    "SUMMARY",
    "UID",
    "STATUS",
    "TRANSP",
];

static UTC_ZONE: Zone = Zone::Utc;
static LOCAL_ZONE: Zone = Zone::Local;

/// One meeting in the window.
#[derive(Clone, PartialEq, Eq)]
pub struct Meeting {
    pub start: OffsetDateTime,
    pub end: OffsetDateTime,
    pub title: String,
    pub uid: String,
}

impl std::fmt::Debug for Meeting {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Meeting")
            .field("start", &self.start)
            .field("end", &self.end)
            .field("uid", &self.uid)
            .finish_non_exhaustive()
    }
}

/// The meetings of a calendar file that start from `now` and before `until`, the first
/// `max` of them in order. The PC's zone is the one of the clock.
pub fn next_meetings(
    text: &[u8],
    now: OffsetDateTime,
    until: OffsetDateTime,
    max: usize,
) -> Vec<Meeting> {
    next_meetings_with(
        text,
        now.unix_timestamp(),
        until.unix_timestamp(),
        max,
        &pc_offset,
    )
}

/// The same, with the instants as seconds of UTC and the PC's zone handed in.
pub fn next_meetings_with(
    text: &[u8],
    now: i64,
    until: i64,
    max: usize,
    local: &dyn Fn(i64) -> i32,
) -> Vec<Meeting> {
    let first_instant = days_from_civil(1, 1, 1) * DAY;
    let last_instant = days_from_civil(9999, 12, 31) * DAY + DAY - 1;
    let now = now.max(first_instant);
    let until = until.min(last_instant);
    if max == 0 || until <= now {
        return Vec::new();
    }
    let text = &text[..text.len().min(MAX_BYTES)];
    let (event_props, zone_props) = collect(lines::parse(text));
    let mut zones: BTreeMap<String, Zone> = BTreeMap::new();
    for props in &zone_props {
        let Some(id) = props.iter().find(|p| p.name == "TZID") else {
            continue;
        };
        if let Some(zone) = Zone::from_vtimezone(props) {
            zones.entry(id.value.trim().to_string()).or_insert(zone);
        }
    }
    let events: Vec<Event> = event_props.iter().map(|props| Event::read(props)).collect();
    let window = Window {
        now,
        until,
        local,
        zones: &zones,
    };

    let mut masters: HashMap<&str, usize> = HashMap::new();
    for (i, event) in events.iter().enumerate() {
        if event.recurrence.is_none() {
            masters.entry(event.uid.as_str()).or_insert(i);
        }
    }
    // The single dates each series has changed or cancelled: the series' own dates there go.
    let mut replaced: HashMap<&str, BTreeSet<i64>> = HashMap::new();
    for event in events.iter() {
        let Some(recurrence) = event.recurrence.as_ref() else {
            continue;
        };
        let default = match masters.get(event.uid.as_str()) {
            Some(&m) => master_zone(&events[m], &window),
            None => &LOCAL_ZONE,
        };
        let at = instant_of(recurrence, default, &window, None);
        replaced.entry(event.uid.as_str()).or_default().insert(at);
    }

    // A cancelled series takes its changed dates with it.
    let cancelled: BTreeSet<&str> = events
        .iter()
        .filter(|e| e.recurrence.is_none() && e.cancelled)
        .map(|e| e.uid.as_str())
        .collect();
    let mut work = Work { left: READ_WORK };
    let mut found: Vec<Found> = Vec::new();
    let keep_at_most = max.saturating_mul(2).max(64);
    for (index, event) in events.iter().enumerate() {
        let Some(start) = event.start.as_ref() else {
            continue;
        };
        if start.kind == Kind::Date || event.cancelled || event.transparent {
            continue;
        }
        let zone = zone_for(start, &LOCAL_ZONE, &zones);
        let first = zone.to_utc(start.wall, local);
        let span = span_of(event, first, zone, &window);
        if event.recurrence.is_some() {
            if !cancelled.contains(event.uid.as_str()) && in_window(first, &window) {
                found.push(Found {
                    start: first,
                    end: first.saturating_add(span),
                    event: index,
                });
            }
        } else {
            let excluded: BTreeSet<i64> = event
                .exdates
                .iter()
                .map(|d| instant_of(d, zone, &window, Some(start)))
                .collect();
            let gone = replaced.get(event.uid.as_str());
            let keep = |at: i64| -> bool {
                in_window(at, &window)
                    && !excluded.contains(&at)
                    && !gone.is_some_and(|set| set.contains(&at))
            };
            let mut starts = series_starts(event, start, zone, &window, &mut work);
            for extra in &event.rdates {
                starts.push(instant_of(extra, zone, &window, Some(start)));
            }
            let mut seen = BTreeSet::new();
            for at in starts {
                if keep(at) && seen.insert(at) {
                    found.push(Found {
                        start: at,
                        end: at.saturating_add(span),
                        event: index,
                    });
                }
            }
        }
        if found.len() >= keep_at_most {
            prune(&mut found, &events, max);
        }
    }
    prune(&mut found, &events, max);

    found
        .into_iter()
        .filter_map(|f| {
            let event = &events[f.event];
            let master = masters.get(event.uid.as_str()).map(|&m| &events[m]);
            Some(Meeting {
                start: OffsetDateTime::from_unix_timestamp(f.start).ok()?,
                end: OffsetDateTime::from_unix_timestamp(f.end).ok()?,
                title: title_of(event, master),
                uid: event.uid.clone(),
            })
        })
        .collect()
}

/// The local calendar fields of a moment, as the C runtime gives them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalFields {
    pub year: i64,
    /// 1 to 12.
    pub month: i64,
    pub day: i64,
    pub hour: i64,
    pub minute: i64,
    pub second: i64,
}

/// The offset from UTC, in seconds, of a moment whose local fields are `local`.
pub fn offset_from_fields(local: LocalFields, utc: i64) -> i32 {
    // Fields the runtime would never give are refused: the offset is then 0.
    let plausible = (-9_999..=9_999).contains(&local.year)
        && (1..=12).contains(&local.month)
        && (1..=31).contains(&local.day)
        && (0..=23).contains(&local.hour)
        && (0..=59).contains(&local.minute)
        && (0..=60).contains(&local.second);
    if !plausible {
        return 0;
    }
    let days = days_from_civil(local.year, local.month, local.day);
    let secs = local.hour * 3600 + local.minute * 60 + local.second;
    // Wide arithmetic, so that no moment overflows: an offset that does not fit is 0.
    let local_secs = i128::from(days) * i128::from(DAY) + i128::from(secs);
    i32::try_from(local_secs - i128::from(utc)).unwrap_or(0)
}

/// The local fields of a moment, from the C runtime; None when it cannot say.
#[cfg(unix)]
fn local_fields(utc: i64) -> Option<LocalFields> {
    let time = utc as libc::time_t;
    // SAFETY: `localtime_r` reads `time` and writes only into `tm`, a zeroed struct of our own.
    let tm = unsafe {
        let mut tm: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&time, &mut tm).is_null() {
            return None;
        }
        tm
    };
    Some(fields_of(
        i64::from(tm.tm_year),
        i64::from(tm.tm_mon),
        i64::from(tm.tm_mday),
        i64::from(tm.tm_hour),
        i64::from(tm.tm_min),
        i64::from(tm.tm_sec),
    ))
}

/// The local fields of a moment, from the C runtime; None when it cannot say.
#[cfg(windows)]
fn local_fields(utc: i64) -> Option<LocalFields> {
    use std::ffi::c_int;
    use std::mem::MaybeUninit;

    /// The first nine fields of the C `struct tm`, which is all that is read.
    #[repr(C)]
    struct Tm {
        tm_sec: c_int,
        tm_min: c_int,
        tm_hour: c_int,
        tm_mday: c_int,
        tm_mon: c_int,
        tm_year: c_int,
        tm_wday: c_int,
        tm_yday: c_int,
        tm_isdst: c_int,
    }

    unsafe extern "C" {
        fn _localtime64_s(out: *mut Tm, time: *const i64) -> c_int;
    }

    let mut out = MaybeUninit::<Tm>::uninit();
    // SAFETY: `_localtime64_s` returns 0 and fills `out` on success; `out` is read only then.
    let tm = unsafe {
        if _localtime64_s(out.as_mut_ptr(), &utc) != 0 {
            return None;
        }
        out.assume_init()
    };
    Some(fields_of(
        i64::from(tm.tm_year),
        i64::from(tm.tm_mon),
        i64::from(tm.tm_mday),
        i64::from(tm.tm_hour),
        i64::from(tm.tm_min),
        i64::from(tm.tm_sec),
    ))
}

/// The local fields of a moment; a platform without the C runtime's clock says none.
#[cfg(not(any(unix, windows)))]
fn local_fields(_utc: i64) -> Option<LocalFields> {
    None
}

/// The C runtime's `struct tm` numbers (years since 1900, months from 0) as the fields.
fn fields_of(year: i64, month: i64, day: i64, hour: i64, minute: i64, second: i64) -> LocalFields {
    LocalFields {
        year: year + 1900,
        month: month + 1,
        day,
        hour,
        minute,
        second,
    }
}

/// The PC's offset from UTC at a moment, in seconds: the local fields the C runtime gives,
/// minus UTC. 0 when the runtime cannot say.
pub fn pc_offset(utc: i64) -> i32 {
    local_fields(utc).map_or(0, |local| offset_from_fields(local, utc))
}

struct Window<'a> {
    now: i64,
    until: i64,
    local: &'a dyn Fn(i64) -> i32,
    zones: &'a BTreeMap<String, Zone>,
}

/// A meeting found, with the event it comes from.
struct Found {
    start: i64,
    end: i64,
    event: usize,
}

fn in_window(at: i64, window: &Window) -> bool {
    at >= window.now && at < window.until
}

/// Keeps the earliest `max` found, in order, without a repeat.
fn prune(found: &mut Vec<Found>, events: &[Event], max: usize) {
    found.sort_by(|a, b| {
        a.start
            .cmp(&b.start)
            .then_with(|| events[a.event].uid.cmp(&events[b.event].uid))
            .then_with(|| a.event.cmp(&b.event))
    });
    found.dedup_by(|a, b| a.start == b.start && events[a.event].uid == events[b.event].uid);
    found.truncate(max);
}

/// The properties of the events and of the zones, in order, as the blocks hold them.
fn collect(props: Vec<Prop>) -> (Vec<Vec<Prop>>, Vec<Vec<Prop>>) {
    let mut events = Vec::new();
    let mut zones = Vec::new();
    let mut event: Option<Vec<Prop>> = None;
    let mut zone: Option<Vec<Prop>> = None;
    let mut in_alarm = false;
    let mut seen = 0usize;
    for prop in props {
        match (prop.name.as_str(), prop.value.as_str()) {
            ("BEGIN", "VEVENT") => {
                seen += 1;
                zone = None;
                in_alarm = false;
                event = (seen <= MAX_EVENTS).then(Vec::new);
            }
            ("END", "VEVENT") => {
                if let Some(done) = event.take() {
                    events.push(done);
                }
                in_alarm = false;
            }
            ("BEGIN", "VALARM") => in_alarm = true,
            ("END", "VALARM") => in_alarm = false,
            ("BEGIN", "VTIMEZONE") => {
                event = None;
                zone = Some(Vec::new());
            }
            ("END", "VTIMEZONE") => {
                if let Some(done) = zone.take().filter(|_| zones.len() < MAX_ZONES) {
                    zones.push(done);
                }
            }
            _ => match (zone.as_mut(), event.as_mut()) {
                (Some(lines), _) => lines.push(prop),
                (None, Some(lines)) if !in_alarm && KEPT.contains(&prop.name.as_str()) => {
                    lines.push(prop)
                }
                _ => {}
            },
        }
    }
    (events, zones)
}

/// A calendar time: its wall-clock seconds, its kind and the zone named in the file.
#[derive(Debug, Clone)]
struct Stamp {
    wall: i64,
    kind: Kind,
    tzid: Option<String>,
}

fn stamp(value: &str, tzid: Option<&str>) -> Option<Stamp> {
    let (wall, kind) = parse_stamp(value.trim())?;
    let tzid = if kind == Kind::Utc {
        None
    } else {
        tzid.map(str::to_string)
    };
    Some(Stamp { wall, kind, tzid })
}

enum RuleState {
    None,
    Known(Rule),
    Unknown,
}

struct Event {
    uid: String,
    summary: Option<String>,
    cancelled: bool,
    transparent: bool,
    start: Option<Stamp>,
    end: Option<Stamp>,
    duration: Option<i64>,
    rule: RuleState,
    rdates: Vec<Stamp>,
    exdates: Vec<Stamp>,
    recurrence: Option<Stamp>,
}

impl Event {
    fn read(props: &[Prop]) -> Event {
        let mut event = Event {
            uid: String::new(),
            summary: None,
            cancelled: false,
            transparent: false,
            start: None,
            end: None,
            duration: None,
            rule: RuleState::None,
            rdates: Vec::new(),
            exdates: Vec::new(),
            recurrence: None,
        };
        for prop in props {
            let tzid = prop.param("TZID");
            match prop.name.as_str() {
                "DTSTART" => {
                    if event.start.is_none() {
                        event.start = stamp(&prop.value, tzid);
                    }
                }
                "DTEND" => {
                    if event.end.is_none() {
                        event.end = stamp(&prop.value, tzid);
                    }
                }
                "DURATION" => {
                    if event.duration.is_none() {
                        event.duration = duration_secs(&prop.value);
                    }
                }
                "RRULE" => {
                    event.rule = match event.rule {
                        RuleState::None => match parse_rule(&prop.value) {
                            Parsed::Rule(rule) => RuleState::Known(rule),
                            Parsed::Unknown => RuleState::Unknown,
                        },
                        _ => RuleState::Unknown,
                    };
                }
                "RDATE" => {
                    for value in prop.value.split(',') {
                        let value = value.split('/').next().unwrap_or_default();
                        event.rdates.extend(stamp(value, tzid));
                    }
                }
                "EXDATE" => {
                    for value in prop.value.split(',') {
                        event.exdates.extend(stamp(value, tzid));
                    }
                }
                "RECURRENCE-ID" => {
                    if event.recurrence.is_none() {
                        event.recurrence = stamp(&prop.value, tzid);
                    }
                }
                "SUMMARY" => {
                    if event.summary.is_none() {
                        event.summary = Some(unescape(&prop.value));
                    }
                }
                "UID" => {
                    if event.uid.is_empty() {
                        event.uid = prop.value.trim().to_string();
                    }
                }
                "STATUS" => event.cancelled |= prop.value.trim().eq_ignore_ascii_case("CANCELLED"),
                "TRANSP" => {
                    event.transparent |= prop.value.trim().eq_ignore_ascii_case("TRANSPARENT")
                }
                _ => {}
            }
        }
        event
    }
}

/// A zone by its name in the file. A name the file does not hold is the PC's zone, and
/// UTC is UTC.
fn named_zone<'a>(id: &str, window: &'a Window) -> &'a Zone {
    if let Some(zone) = window.zones.get(id) {
        return zone;
    }
    if matches!(id, "UTC" | "Etc/UTC") {
        &UTC_ZONE
    } else {
        &LOCAL_ZONE
    }
}

/// The zone a time is in: UTC with Z, the named zone with TZID, else the default.
fn zone_for<'a>(
    stamp: &Stamp,
    default: &'a Zone,
    window_zones: &'a BTreeMap<String, Zone>,
) -> &'a Zone {
    match (stamp.kind, stamp.tzid.as_deref()) {
        (Kind::Utc, _) => &UTC_ZONE,
        (_, Some(id)) => window_zones
            .get(id)
            .unwrap_or(if matches!(id, "UTC" | "Etc/UTC") {
                &UTC_ZONE
            } else {
                &LOCAL_ZONE
            }),
        (_, None) => default,
    }
}

/// The zone of a series: the one of its first date.
fn master_zone<'a>(master: &Event, window: &Window<'a>) -> &'a Zone {
    match master.start.as_ref() {
        Some(start) => zone_for(start, &LOCAL_ZONE, window.zones),
        None => &LOCAL_ZONE,
    }
}

/// The moment (UTC seconds) of a stamp. A date with no time takes the time of the series'
/// first date (`first`), so that an excluded day removes the meeting of that day.
fn instant_of(stamp: &Stamp, default: &Zone, window: &Window, first: Option<&Stamp>) -> i64 {
    if stamp.kind == Kind::Utc {
        return stamp.wall;
    }
    let wall = match (stamp.kind, first) {
        (Kind::Date, Some(first)) => stamp.wall + first.wall.rem_euclid(DAY),
        _ => stamp.wall,
    };
    let zone = match stamp.tzid.as_deref() {
        Some(id) => named_zone(id, window),
        None => default,
    };
    zone.to_utc(wall, window.local)
}

/// How long a meeting lasts, in seconds: from its end, else its duration, else nothing.
fn span_of(event: &Event, start_at: i64, zone: &Zone, window: &Window) -> i64 {
    if let Some(end) = event.end.as_ref().filter(|end| end.kind != Kind::Date) {
        let end_zone = zone_for(end, zone, window.zones);
        let end_at = end_zone.to_utc(end.wall, window.local);
        return (end_at - start_at).max(0);
    }
    event.duration.unwrap_or(0).max(0)
}

/// The moments of a series' own dates, from the window's start to its end or its UNTIL.
fn series_starts(
    event: &Event,
    start: &Stamp,
    zone: &Zone,
    window: &Window,
    work: &mut Work,
) -> Vec<i64> {
    let rule = match &event.rule {
        RuleState::Known(rule) => Some(rule),
        RuleState::None | RuleState::Unknown => None,
    };
    let until_at = rule.and_then(|rule| rule.until).map(|(secs, utc)| {
        if utc {
            secs
        } else {
            zone.to_utc(secs, window.local)
        }
    });
    let from_wall = window.now - DAY;
    let mut to_wall = window.until + DAY;
    if let Some(until_at) = until_at {
        to_wall = to_wall.min(until_at + DAY);
    }
    occurrences(start.wall, rule, from_wall, to_wall, work)
        .into_iter()
        .map(|wall| zone.to_utc(wall, window.local))
        .filter(|&at| until_at.is_none_or(|limit| at <= limit))
        .collect()
}

/// The meeting's title: its own words, else the series' words, else "Meeting".
fn title_of(event: &Event, master: Option<&Event>) -> String {
    let words = event
        .summary
        .as_deref()
        .or(master.and_then(|m| m.summary.as_deref()));
    clean_title(words.unwrap_or(""))
}

/// The words as they are kept: no control characters, no spaces at the ends, at most 80
/// characters. "Meeting" when nothing is left.
fn clean_title(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .trim()
        .chars()
        .take(MAX_TITLE_CHARS)
        .collect();
    if cleaned.is_empty() {
        NO_TITLE.to_string()
    } else {
        cleaned
    }
}

/// A duration such as `PT45M`, `P2W` or `-P1DT2H` in seconds.
fn duration_secs(value: &str) -> Option<i64> {
    let (sign, body) = match value.as_bytes().first()? {
        b'-' => (-1, &value[1..]),
        b'+' => (1, &value[1..]),
        _ => (1, value),
    };
    let body = body.strip_prefix('P')?;
    let mut total: i64 = 0;
    let mut number: Option<i64> = None;
    let mut in_time = false;
    let mut any = false;
    for c in body.chars() {
        match c {
            '0'..='9' => {
                let digit = i64::from(c.to_digit(10)?);
                number = Some(number.unwrap_or(0).checked_mul(10)?.checked_add(digit)?);
            }
            'T' if !in_time && number.is_none() => in_time = true,
            'W' | 'D' | 'H' | 'M' | 'S' => {
                let n = number.take()?;
                let unit = match (c, in_time) {
                    ('W', false) => 7 * DAY,
                    ('D', false) => DAY,
                    ('H', true) => 3600,
                    ('M', true) => 60,
                    ('S', true) => 1,
                    _ => return None,
                };
                total = total.checked_add(n.checked_mul(unit)?)?;
                any = true;
            }
            _ => return None,
        }
    }
    if number.is_some() || !any {
        return None;
    }
    Some(sign * total)
}

#[cfg(test)]
#[path = "read_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "read_limits_tests.rs"]
mod limits;
