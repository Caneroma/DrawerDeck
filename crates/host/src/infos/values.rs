//! The value of each info tile, made from plain data: a disk's free space, one
//! window of an AI limit, the days to a date and a time zone. Pure: no clock, no
//! reading and no file here. The times and the PC's offset from UTC come in as
//! arguments, so the tests give them.

use std::collections::BTreeMap;
use std::path::Path;

use deck_protocol::{
    ChatState, DiskUsage, InfoKind, InfoTone, InfoValue, NetworkReading, NetworkState,
    ProviderUsage, UsageState, UsageWindow, WindowKind,
};

use crate::chats::ChatView;
use crate::connections::calendar::civil;
use crate::connections::github::parse::{Checks, Graph, Pr};
use crate::connections::github::projects::ProjectReading;
use crate::macros::info::Period;
use crate::programs::clean_text;

/// A calendar date: year, month and day.
pub type Date = (i64, i64, i64);

/// A limit reading this old, or older, is shown as "From 14:02", dimmed.
pub const OLD_AFTER_MS: u64 = 10 * 60 * 1000;
const GIGABYTE: u64 = 1_000_000_000;
const TERABYTE: u64 = 1_000 * GIGABYTE;
/// A disk at this percent used, or more, says "Almost full".
const ALMOST_FULL_PERCENT: f64 = 90.0;
const MINUTE_MS: u64 = 60_000;
const HOUR_MS: u64 = 60 * MINUTE_MS;
const DAY_MS: u64 = 24 * HOUR_MS;
const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// The free space of the disk that `path` is on: the mount that is the longest start of
/// `path`, a whole component at a time. The percent used is shown; the free space is
/// in whole gigabytes, or in terabytes with one decimal from 1000 gigabytes.
pub fn disk(disks: &[DiskUsage], path: &str, warn_over: Option<u32>, now_ms: u64) -> InfoValue {
    let path = Path::new(path);
    let found = disks
        .iter()
        .filter(|disk| disk.total_bytes > 0 && path.starts_with(&disk.mount))
        .max_by_key(|disk| disk.mount.len());
    let Some(disk) = found else {
        return no_answer("Not found", now_ms);
    };
    let total = disk.total_bytes;
    let used = disk.used_bytes.min(total);
    let free = total - used;
    let shown = percent_of(used, total);
    let line = if shown >= ALMOST_FULL_PERCENT {
        "Almost full".to_string()
    } else if free >= TERABYTE {
        let tenths = free / (TERABYTE / 10);
        format!("{}.{} TB free", tenths / 10, tenths % 10)
    } else {
        format!("{} GB free", free / GIGABYTE)
    };
    reading(
        format!("{}%", shown as u64),
        line,
        Some((used as f64 / total as f64).clamp(0.0, 1.0)),
        is_over(shown, warn_over),
        now_ms,
        InfoKind::Ok,
    )
}

/// One AI limit: the most used window of `period`'s kind of `provider`. Two wide, the
/// tile says when it resets. A reading a while old keeps its value and says from when;
/// a limit that cannot be read says why and claims no number.
pub fn limit(
    provider: Option<&ProviderUsage>,
    period: Period,
    wide: u32,
    warn_over: Option<u32>,
    now_ms: u64,
    offset_secs: i32,
) -> InfoValue {
    let Some(provider) = provider else {
        return no_answer("No answer", now_ms);
    };
    if provider.state == UsageState::AuthRequired as i32 {
        return no_answer("Not signed in", now_ms);
    }
    let windows: Vec<&UsageWindow> = provider
        .groups
        .iter()
        .flat_map(|group| group.windows.iter())
        .collect();
    if windows.is_empty() || provider.updated_at_ms == 0 {
        return no_answer("No answer", now_ms);
    }
    let kind = window_kind(period) as i32;
    let of_kind: Vec<&UsageWindow> = windows
        .iter()
        .copied()
        .filter(|window| window.kind == kind)
        .collect();
    if of_kind.is_empty() {
        return no_answer("No such limit", now_ms);
    }
    let best = of_kind
        .iter()
        .copied()
        .filter(|window| window.used_percent.is_finite())
        .max_by(|a, b| a.used_percent.total_cmp(&b.used_percent));
    let Some(best) = best else {
        return no_answer("No answer", now_ms);
    };

    let shown = best.used_percent.round();
    let text = if wide >= 2 {
        format!("{}% used", shown as i64)
    } else {
        format!("{}%", shown as i64)
    };
    let meter = Some((best.used_percent / 100.0).clamp(0.0, 1.0));
    let warn = is_over(shown, warn_over);
    let stale = provider.state == UsageState::Stale as i32
        || now_ms.saturating_sub(provider.updated_at_ms) >= OLD_AFTER_MS;
    if stale {
        return reading(
            text,
            format!("From {}", clock(provider.updated_at_ms, offset_secs)),
            meter,
            warn,
            provider.updated_at_ms,
            InfoKind::Old,
        );
    }
    let resets = if wide >= 2 {
        reset_words(best.resets_at_ms, now_ms)
    } else {
        None
    };
    let line = resets.unwrap_or_else(|| period_words(period).to_string());
    reading(
        text,
        line,
        meter,
        warn,
        provider.updated_at_ms,
        InfoKind::Ok,
    )
}

/// The days from `today` to `target`: "Today", "1 day", "12 days", "1 day ago". The
/// date is named, with its year when it is not this year.
pub fn days(target: Date, today: Date, now_ms: u64) -> InfoValue {
    let difference = civil::days_from_civil(target.0, target.1, target.2)
        - civil::days_from_civil(today.0, today.1, today.2);
    let text = match difference {
        0 => "Today".to_string(),
        1 => "1 day".to_string(),
        -1 => "1 day ago".to_string(),
        n if n > 0 => format!("{n} days"),
        n => format!("{} days ago", -n),
    };
    let (year, month, day) = target;
    let month_name = MONTHS[(month.clamp(1, 12) - 1) as usize];
    let line = if year == today.0 {
        format!("{month_name} {day}")
    } else {
        format!("{month_name} {day}, {year}")
    };
    reading(text, line, None, false, now_ms, InfoKind::Ok)
}

/// The time in another city: only its zone. The device shows the time there itself.
pub fn city(zone: &str, now_ms: u64) -> InfoValue {
    InfoValue {
        zone: zone.to_string(),
        ..reading(
            String::new(),
            String::new(),
            None,
            false,
            now_ms,
            InfoKind::Ok,
        )
    }
}

/// The window kind a period of an AI limit is read from.
pub fn window_kind(period: Period) -> WindowKind {
    match period {
        Period::FiveHours => WindowKind::FiveHour,
        Period::Week => WindowKind::Weekly,
        Period::Month => WindowKind::Monthly,
    }
}

/// What a period is called on a 1 by 1 tile.
pub fn period_words(period: Period) -> &'static str {
    match period {
        Period::FiveHours => "5 hours",
        Period::Week => "This week",
        Period::Month => "This month",
    }
}

/// "Resets in 1 h 48 min", "Resets in 3 days", "Resets now"; none when no time is known.
fn reset_words(resets_at_ms: u64, now_ms: u64) -> Option<String> {
    if resets_at_ms == 0 {
        return None;
    }
    let remaining = resets_at_ms as i128 - now_ms as i128;
    if remaining < MINUTE_MS as i128 {
        return Some("Resets now".to_string());
    }
    let remaining = remaining as u64;
    if remaining >= DAY_MS {
        let days = remaining / DAY_MS;
        return Some(if days == 1 {
            "Resets in 1 day".to_string()
        } else {
            format!("Resets in {days} days")
        });
    }
    let hours = remaining / HOUR_MS;
    let minutes = (remaining % HOUR_MS) / MINUTE_MS;
    Some(if hours > 0 {
        format!("Resets in {hours} h {minutes} min")
    } else {
        format!("Resets in {minutes} min")
    })
}

/// The percent of `whole` that `part` is, rounded half up.
fn percent_of(part: u64, whole: u64) -> f64 {
    let rounded = (part as u128 * 200 + whole as u128) / (2 * whole as u128);
    rounded as f64
}

fn is_over(shown: f64, warn_over: Option<u32>) -> bool {
    warn_over.is_some_and(|over| shown > f64::from(over))
}

/// The time of day of `at_ms` on the PC's clock, 24 hours, as "14:02".
pub(super) fn clock(at_ms: u64, offset_secs: i32) -> String {
    let local = (at_ms / 1000) as i64 + i64::from(offset_secs);
    let secs = local.rem_euclid(86_400);
    format!("{:02}:{:02}", secs / 3600, secs % 3600 / 60)
}

/// The value of the Internet tile: "Works" with the answer time, "Slow" with it when it is over 150 ms,
/// or "No internet" since the time the answers stopped ("Off" on a tile one wide). None while the network
/// is not read yet.
pub fn internet(
    network: &NetworkReading,
    now_ms: u64,
    offset_secs: i32,
    wide: u32,
) -> Option<InfoValue> {
    let answer = network
        .answer_ms
        .filter(|ms| ms.is_finite())
        .map(|ms| format!("{} ms", ms.round().max(0.0) as u64))
        .unwrap_or_default();
    let (text, line, tone) = match network.state() {
        NetworkState::Works => ("Works".to_string(), answer, InfoTone::Good),
        NetworkState::Slow => ("Slow".to_string(), answer, InfoTone::Waits),
        NetworkState::Offline => (
            if wide >= 2 { "No internet" } else { "Off" }.to_string(),
            format!("Since {}", clock(network.offline_since_ms, offset_secs)),
            InfoTone::Failed,
        ),
        NetworkState::Unspecified => return None,
    };
    let mut value = reading(text, line, None, false, now_ms, InfoKind::Ok);
    value.tone = tone as i32;
    Some(value)
}

/// The value of a tile that has no answer: no value, and the words of why.
pub fn no_answer(line: &str, now_ms: u64) -> InfoValue {
    reading(
        String::new(),
        line.to_string(),
        None,
        false,
        now_ms,
        InfoKind::NoAnswer,
    )
}

pub(super) fn reading(
    text: String,
    line: String,
    meter: Option<f64>,
    warn: bool,
    at_ms: u64,
    kind: InfoKind,
) -> InfoValue {
    InfoValue {
        value: text,
        line,
        meter,
        warn,
        at_ms,
        kind: kind as i32,
        zone: String::new(),
        ..Default::default()
    }
}

/// A GitHub reading this old or older is shown as old, whatever the state of the last look.
pub const GITHUB_OLD_AFTER_MS: u64 = 10 * MINUTE_MS;
/// A calendar reading this old or older is shown as old, whatever the state of the last read.
pub const CALENDAR_OLD_AFTER_MS: u64 = 30 * MINUTE_MS;
const WEEKDAYS: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];

/// Where GitHub stands, as the info tiles read it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GithubState {
    /// Not looked at yet.
    #[default]
    NotLookedAt,
    /// No tool or no signed-in account.
    NotSignedIn,
    /// The last look worked.
    SignedIn,
    /// The last look failed for a reason of its own (no internet, too often, other).
    Failed,
}

/// GitHub's state and its last reading with the PC's time of it, and the chosen projects.
/// `runs` holds each project's last read of its runs, releases and workflows; `gone` the
/// projects that were not found at their last read.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GithubView {
    pub state: GithubState,
    pub reading: Option<(Graph, u64)>,
    /// The chosen projects, `owner/name`; none chosen: every project counts.
    pub projects: Vec<String>,
    pub runs: BTreeMap<String, ProjectReading>,
    pub gone: Vec<String>,
}

/// Where the calendar stands, as the info tiles read it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CalendarState {
    /// Not read yet.
    NotLookedAt,
    /// No address is kept.
    NotConnected,
    /// The last read worked.
    Connected,
    /// The last read failed.
    Failed,
}

/// The calendar's state, the PC's time of its last good read and its next meetings
/// (start in milliseconds, and the title as it may be shown).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CalendarView {
    pub state: CalendarState,
    pub read_at_ms: Option<u64>,
    pub meetings: Vec<(u64, String)>,
}

/// The number of pull requests waiting for a review in the chosen projects.
pub fn reviews(view: &GithubView, now_ms: u64, offset_secs: i32) -> Option<InfoValue> {
    let counted = std::cell::Cell::new(None);
    let value = github_value(view, now_ms, offset_secs, |graph, projects| {
        let count = graph
            .reviews
            .iter()
            .filter(|pr| chosen(projects, &pr.repo))
            .count();
        counted.set(Some(count));
        (count.to_string(), "to review".to_string(), false)
    })?;
    Some(match counted.get() {
        Some(count) => toned(
            value,
            if count > 0 {
                InfoTone::Waits
            } else {
                InfoTone::Later
            },
        ),
        None => value,
    })
}

/// The state of my open pull requests in the chosen projects: a failed one is "Failed"
/// (and warns), else one still running is "Running", else "Passed"; none with checks is
/// "No builds". The line names the project (without its owner), with the number more.
pub fn build(view: &GithubView, now_ms: u64, offset_secs: i32) -> Option<InfoValue> {
    github_value(view, now_ms, offset_secs, |graph, projects| {
        let mine: Vec<&Pr> = graph
            .mine
            .iter()
            .filter(|pr| chosen(projects, &pr.repo))
            .collect();
        let with = |checks: Checks| -> Vec<&Pr> {
            mine.iter()
                .copied()
                .filter(|pr| pr.checks == checks)
                .collect()
        };
        let failed = with(Checks::Failed);
        if !failed.is_empty() {
            return ("Failed".to_string(), names(&failed), true);
        }
        let running = with(Checks::Pending);
        if !running.is_empty() {
            return ("Running".to_string(), names(&running), false);
        }
        if !with(Checks::Passed).is_empty() {
            return ("Passed".to_string(), String::new(), false);
        }
        ("No builds".to_string(), String::new(), false)
    })
}

/// The next meeting: its start on the PC's clock ("14:30"; "Tomorrow"; a weekday later),
/// and its title with its time ("Team call"; "09:00, Team call" when not today).
pub fn meeting(view: &CalendarView, now_ms: u64, offset_secs: i32) -> Option<InfoValue> {
    match view.state {
        CalendarState::NotLookedAt => None,
        CalendarState::NotConnected => Some(no_answer("Not connected", now_ms)),
        CalendarState::Failed if view.read_at_ms.is_none() => Some(no_answer("No answer", now_ms)),
        CalendarState::Connected | CalendarState::Failed => {
            let at_ms = view.read_at_ms.unwrap_or(now_ms);
            let (text, line) = next_meeting(view, now_ms, offset_secs);
            // A reading this old is old, whatever the state says: nobody has read it since.
            let old = now_ms.saturating_sub(at_ms) >= CALENDAR_OLD_AFTER_MS;
            Some(if old {
                reading(
                    text,
                    format!("From {}", clock(at_ms, offset_secs)),
                    None,
                    false,
                    at_ms,
                    InfoKind::Old,
                )
            } else {
                reading(text, line, None, false, at_ms, InfoKind::Ok)
            })
        }
    }
}

fn next_meeting(view: &CalendarView, now_ms: u64, offset_secs: i32) -> (String, String) {
    let Some((start, title)) = view.meetings.iter().find(|(start, _)| *start >= now_ms) else {
        return ("None".to_string(), "in the next two days".to_string());
    };
    let local_day = |ms: u64| (ms as i64 / 1000 + i64::from(offset_secs)).div_euclid(86_400);
    let (today, day) = (local_day(now_ms), local_day(*start));
    let when = clock(*start, offset_secs);
    if day == today {
        (when, title.clone())
    } else if day == today + 1 {
        ("Tomorrow".to_string(), format!("{when}, {title}"))
    } else {
        let weekday = WEEKDAYS[usize::from(civil::weekday(day))];
        (weekday.to_string(), format!("{when}, {title}"))
    }
}

/// The value of a GitHub tile: its words from the reading, kept as old after a failed look
/// once the reading is `GITHUB_OLD_AFTER_MS` old.
pub(super) fn github_value(
    view: &GithubView,
    now_ms: u64,
    offset_secs: i32,
    shown: impl Fn(&Graph, &[String]) -> (String, String, bool),
) -> Option<InfoValue> {
    match view.state {
        GithubState::NotLookedAt => None,
        GithubState::NotSignedIn => Some(no_answer("Not signed in", now_ms)),
        GithubState::SignedIn | GithubState::Failed => {
            let Some((graph, at_ms)) = &view.reading else {
                return match view.state {
                    GithubState::Failed => Some(no_answer("No answer", now_ms)),
                    _ => None,
                };
            };
            let (text, line, warn) = shown(graph, &view.projects);
            let old = now_ms.saturating_sub(*at_ms) >= GITHUB_OLD_AFTER_MS;
            Some(if old {
                reading(
                    text,
                    format!("From {}", clock(*at_ms, offset_secs)),
                    None,
                    warn,
                    *at_ms,
                    InfoKind::Old,
                )
            } else {
                reading(text, line, None, warn, *at_ms, InfoKind::Ok)
            })
        }
    }
}

/// The names of the projects of some pull requests: the first one without its owner,
/// and how many more of them there are.
fn names(prs: &[&Pr]) -> String {
    let Some(first) = prs.first() else {
        return String::new();
    };
    let name = first.repo.rsplit('/').next().unwrap_or(&first.repo);
    match prs.len() {
        1 => name.to_string(),
        more => format!("{name}, +{} more", more - 1),
    }
}

/// Whether a project counts: every project when none is chosen, else one of the chosen.
pub(super) fn chosen(projects: &[String], repo: &str) -> bool {
    projects.is_empty()
        || projects
            .iter()
            .any(|project| project.eq_ignore_ascii_case(repo))
}

/// The most characters of a chat's title, or of an alert's words, that are shown.
pub const TITLE_CHARS: usize = 60;

/// The chat program a provider word of a chats tile names; none for another word.
pub fn program_of_provider(provider: &str) -> Option<&'static str> {
    match provider {
        "claude" => Some(crate::chats::claude::PROGRAM),
        "opencode" => Some(crate::chats::opencode::PROGRAM),
        "codex" => Some(crate::chats::codex::PROGRAM),
        "antigravity" => Some(crate::chats::antigravity::PROGRAM),
        _ => None,
    }
}

/// How long ago `then_ms` was, as the tiles say it: "5 min ago", "2 h ago". At least a minute.
pub fn ago(then_ms: u64, now_ms: u64) -> String {
    let minutes = now_ms.saturating_sub(then_ms) / MINUTE_MS;
    if minutes < 60 {
        format!("{} min ago", minutes.max(1))
    } else {
        format!("{} h ago", minutes / 60)
    }
}

/// The value with its colour set.
pub(super) fn toned(value: InfoValue, tone: InfoTone) -> InfoValue {
    InfoValue {
        tone: tone as i32,
        ..value
    }
}

/// The AI chats of one program: the number that work or wait, and a line that names each part
/// that is not 0 (on a 1 by 1 tile, only the part that waits, else the part that works). A chat
/// that waits sets the amber tone; one that works, the running tone.
pub fn chats(views: &[ChatView], program: &str, now_ms: u64, wide: u32) -> InfoValue {
    let of: Vec<&ChatView> = views
        .iter()
        .filter(|chat| chat.program == program)
        .collect();
    let works = of
        .iter()
        .filter(|chat| chat.state == ChatState::Working)
        .count();
    let waits = of
        .iter()
        .filter(|chat| chat.state == ChatState::NeedsYou)
        .count();
    if works + waits == 0 {
        return toned(
            reading(
                "0".into(),
                "No chat now".into(),
                None,
                false,
                now_ms,
                InfoKind::Ok,
            ),
            InfoTone::Later,
        );
    }
    let mut parts = Vec::new();
    if works > 0 {
        parts.push(format!("{works} work"));
    }
    if waits > 0 {
        parts.push(format!("{waits} waits"));
    }
    let line = if wide >= 2 {
        parts.join(", ")
    } else if waits > 0 {
        format!("{waits} waits")
    } else {
        format!("{works} work")
    };
    let tone = if waits > 0 {
        InfoTone::Waits
    } else {
        InfoTone::Running
    };
    toned(
        reading(
            (works + waits).to_string(),
            line,
            None,
            false,
            now_ms,
            InfoKind::Ok,
        ),
        tone,
    )
}

/// The chat of one program whose state changed last: its title, and its state in words with
/// the time of a finished one. None left: "No chat now".
pub fn newest_chat(views: &[ChatView], program: &str, now_ms: u64) -> InfoValue {
    let newest = views
        .iter()
        .filter(|chat| chat.program == program)
        .max_by_key(|chat| chat.since_ms);
    let Some(chat) = newest else {
        return reading(
            String::new(),
            "No chat now".into(),
            None,
            false,
            now_ms,
            InfoKind::Ok,
        );
    };
    let (line, tone) = match chat.state {
        ChatState::Working => ("Working".to_string(), InfoTone::Running),
        ChatState::NeedsYou => ("Waiting for your answer".to_string(), InfoTone::Waits),
        ChatState::Done => (
            format!("Done, {}", ago(chat.since_ms, now_ms)),
            InfoTone::Good,
        ),
        ChatState::Stopped => ("Stopped".to_string(), InfoTone::Later),
        ChatState::Failed => ("Failed".to_string(), InfoTone::Failed),
        ChatState::Unspecified => (String::new(), InfoTone::Unspecified),
    };
    let title: String = chat.title.chars().take(TITLE_CHARS).collect();
    toned(
        reading(title, line, None, false, now_ms, InfoKind::Ok),
        tone,
    )
}

/// The meetings of today that are not over yet: how many are left. None before a reading;
/// an old or failed read says so as the meeting tile does.
pub fn today(view: &CalendarView, now_ms: u64, offset_secs: i32, wide: u32) -> Option<InfoValue> {
    match view.state {
        CalendarState::NotLookedAt => None,
        CalendarState::NotConnected => Some(no_answer("Not connected", now_ms)),
        CalendarState::Failed if view.read_at_ms.is_none() => Some(no_answer("No answer", now_ms)),
        CalendarState::Connected | CalendarState::Failed => {
            let at_ms = view.read_at_ms.unwrap_or(now_ms);
            let local_day =
                |ms: u64| (ms as i64 / 1000 + i64::from(offset_secs)).div_euclid(86_400);
            let today = local_day(now_ms);
            let left = view
                .meetings
                .iter()
                .filter(|(start, _)| *start >= now_ms && local_day(*start) == today)
                .count();
            // On a 1 by 1 tile the line is shorter: "3" and "left", "0" and "none left".
            let (text, line) = match (left, wide >= 2) {
                (0, true) => ("0".to_string(), "None left today".to_string()),
                (0, false) => ("0".to_string(), "none left".to_string()),
                (n, true) => (n.to_string(), "left today".to_string()),
                (n, false) => (n.to_string(), "left".to_string()),
            };
            let old = now_ms.saturating_sub(at_ms) >= CALENDAR_OLD_AFTER_MS;
            Some(if old {
                reading(
                    text,
                    format!("From {}", clock(at_ms, offset_secs)),
                    None,
                    false,
                    at_ms,
                    InfoKind::Old,
                )
            } else {
                reading(text, line, None, false, at_ms, InfoKind::Ok)
            })
        }
    }
}

/// The last words of the own scripts (at most 60 characters) and how long ago they were said.
/// Nothing yet: "No alert yet".
pub fn alert(recent: &[(u64, String)], now_ms: u64) -> InfoValue {
    match recent.last() {
        None => reading(
            String::new(),
            "No alert yet".into(),
            None,
            false,
            now_ms,
            InfoKind::Ok,
        ),
        Some((at_ms, words)) => reading(
            words.chars().take(TITLE_CHARS).collect(),
            ago(*at_ms, now_ms),
            None,
            false,
            *at_ms,
            InfoKind::Ok,
        ),
    }
}

/// The most characters of a script's line that is shown.
pub const SCRIPT_LINE_CHARS: usize = 60;

/// What a script tile knows: the last line it made and the PC's time of it, and how
/// the tries since went.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScriptReading<'a> {
    /// The last good line and the PC's time of its run.
    pub last: Option<(&'a str, u64)>,
    /// The tries that failed in a row since the last good one.
    pub failures: u32,
    /// The PC's time of the last failed try.
    pub last_try_ms: Option<u64>,
}

/// The value of a script tile: its last good line as it is; the same line as old, "From
/// 14:02", after a try that failed; "Last try 14:05" with no value when no try worked.
/// None before the first try. A line warns when its first number is over `warn_over`.
pub fn script(
    reading: &ScriptReading,
    warn_over: Option<u32>,
    offset_secs: i32,
) -> Option<InfoValue> {
    match (reading.last, reading.failures) {
        (Some((line, at_ms)), 0) => Some(reading_of(
            line,
            String::new(),
            warn_over,
            at_ms,
            InfoKind::Ok,
        )),
        (Some((line, at_ms)), _) => Some(reading_of(
            line,
            format!("From {}", clock(at_ms, offset_secs)),
            warn_over,
            at_ms,
            InfoKind::Old,
        )),
        (None, 0) => None,
        (None, _) => {
            let at_ms = reading.last_try_ms.unwrap_or_default();
            Some(reading_of(
                "",
                format!("Last try {}", clock(at_ms, offset_secs)),
                None,
                at_ms,
                InfoKind::NoAnswer,
            ))
        }
    }
}

fn reading_of(
    text: &str,
    line: String,
    warn_over: Option<u32>,
    at_ms: u64,
    kind: InfoKind,
) -> InfoValue {
    let warn =
        !text.is_empty() && is_over(first_number(text).unwrap_or(f64::NEG_INFINITY), warn_over);
    InfoValue {
        value: text.to_string(),
        line,
        meter: None,
        warn,
        at_ms,
        kind: kind as i32,
        zone: String::new(),
        ..Default::default()
    }
}

/// The line a script shows: the last line of what it printed that is not empty, cleaned
/// as a name is (control and direction marks out), at most 60 characters. None when no
/// such line is left.
pub fn last_line(printed: &str) -> Option<String> {
    let line = printed.lines().rev().find(|line| !line.trim().is_empty())?;
    let cleaned: String = clean_text(line).chars().take(SCRIPT_LINE_CHARS).collect();
    let cleaned = cleaned.trim_end().to_string();
    (!cleaned.is_empty()).then_some(cleaned)
}

/// The first number of a text, with its sign and its decimals: "-2.5 °C" is -2.5 and
/// "3 new mails" is 3. None when the text has no digit.
pub fn first_number(text: &str) -> Option<f64> {
    let bytes = text.as_bytes();
    let start = bytes.iter().position(u8::is_ascii_digit)?;
    let mut end = start;
    while end < bytes.len() && bytes[end].is_ascii_digit() {
        end += 1;
    }
    if end + 1 < bytes.len() && bytes[end] == b'.' && bytes[end + 1].is_ascii_digit() {
        end += 1;
        while end < bytes.len() && bytes[end].is_ascii_digit() {
            end += 1;
        }
    }
    let signed = start > 0 && bytes[start - 1] == b'-';
    let number = &text[start..end];
    let value: f64 = number.parse().ok()?;
    Some(if signed { -value } else { value })
}

#[cfg(test)]
#[path = "values_tests.rs"]
mod tests;
