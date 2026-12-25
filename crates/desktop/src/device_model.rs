//! Pure text and row decisions for the Devices section: when a phone counts as
//! connected, what the words say about its last visit, and which picture shows
//! it. The drawing lives in `devices/`.

use std::time::{SystemTime, UNIX_EPOCH};

use deck_protocol::Scope;

use crate::helpers::PairedDevice;
use crate::local_clock::{LocalTime, day_number, local_time};

/// A phone seen within this many milliseconds is shown as connected now.
pub const ONLINE_WINDOW_MS: u64 = 2 * 60 * 1000;
/// What a connected phone's row says.
pub const CONNECTED_NOW: &str = "Connected now";

const MINUTE_MS: u64 = 60 * 1000;
const HOUR_MS: u64 = 60 * MINUTE_MS;
const DAY_MS: u64 = 24 * HOUR_MS;

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// What the list says about a phone's connection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SeenStatus {
    /// Seen within `ONLINE_WINDOW_MS`, and not in the future.
    Online,
    /// The words for the last visit, such as "Last here yesterday".
    Last(String),
    /// Saved before sightings were recorded. Nothing is said.
    Unknown,
}

/// One row of the Devices list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceRow {
    pub name: String,
    /// The picture name: a phone, a tablet or a PC.
    pub picture: &'static str,
    pub status: SeenStatus,
}

/// Milliseconds since the Unix epoch, now.
pub fn now_unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|age| age.as_millis() as u64)
        .unwrap_or(0)
}

/// Plain words for how long ago something happened: "just now", "5 minutes
/// ago", "3 days ago".
pub fn ago_text(age_ms: u64) -> String {
    if age_ms < MINUTE_MS {
        "just now".to_string()
    } else if age_ms < HOUR_MS {
        count_text(age_ms / MINUTE_MS, "minute") + " ago"
    } else if age_ms < DAY_MS {
        count_text(age_ms / HOUR_MS, "hour") + " ago"
    } else if age_ms < 30 * DAY_MS {
        count_text(age_ms / DAY_MS, "day") + " ago"
    } else if age_ms < 365 * DAY_MS {
        count_text(age_ms / (30 * DAY_MS), "month") + " ago"
    } else {
        "over a year ago".to_string()
    }
}

fn count_text(count: u64, unit: &str) -> String {
    if count == 1 {
        format!("1 {unit}")
    } else {
        format!("{count} {unit}s")
    }
}

/// The words for a phone's last visit, in the PC's own calendar: "Last here
/// today at 14:20", "Last here yesterday", "Last here on 3 December", and with
/// the year for an earlier year. `clock` gives the local time of a moment, and
/// `None` when the platform cannot say, which falls back to "Last here 3 days ago".
pub fn last_here_text(
    now_ms: u64,
    seen_ms: u64,
    clock: &dyn Fn(u64) -> Option<LocalTime>,
) -> String {
    let (Some(now), Some(seen)) = (clock(now_ms), clock(seen_ms)) else {
        return format!("Last here {}", ago_text(now_ms.saturating_sub(seen_ms)));
    };
    let days =
        day_number(now.year, now.month, now.day) - day_number(seen.year, seen.month, seen.day);
    match days {
        0 => format!("Last here today at {:02}:{:02}", seen.hour, seen.minute),
        1 => "Last here yesterday".to_string(),
        _ => format!("Last here on {}", date_words(&seen, now.year)),
    }
}

/// "3 December", or "3 December 2025" when the day is not in `this_year`.
fn date_words(day: &LocalTime, this_year: i64) -> String {
    let month = MONTHS[(day.month as usize).saturating_sub(1).min(11)];
    if day.year == this_year {
        format!("{} {month}", day.day)
    } else {
        format!("{} {month} {}", day.day, day.year)
    }
}

/// The connection status of a phone. A sighting in the future (a clock that
/// moved back) is not "connected now": its own time is shown instead.
pub fn seen_status(
    now_ms: u64,
    last_seen_ms: Option<u64>,
    clock: &dyn Fn(u64) -> Option<LocalTime>,
) -> SeenStatus {
    match last_seen_ms {
        None => SeenStatus::Unknown,
        Some(seen) if seen <= now_ms && now_ms - seen < ONLINE_WINDOW_MS => SeenStatus::Online,
        Some(seen) => SeenStatus::Last(last_here_text(now_ms, seen, clock)),
    }
}

/// The second line of a device row. `None` for an unknown sighting.
pub fn status_line(status: &SeenStatus) -> Option<String> {
    match status {
        SeenStatus::Online => Some(CONNECTED_NOW.to_string()),
        SeenStatus::Last(text) => Some(text.clone()),
        SeenStatus::Unknown => None,
    }
}

/// The picture for a phone by its name: a tablet for an iPad, a Tab or a
/// tablet, a PC for a computer, and a phone otherwise. Whole words only.
pub fn picture_for(name: &str) -> &'static str {
    let words: Vec<String> = name
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .collect();
    let has = |list: &[&str]| words.iter().any(|word| list.contains(&word.as_str()));
    if has(&["ipad", "tab", "tablet"]) {
        "device-tablet"
    } else if has(&[
        "pc", "mac", "macbook", "windows", "linux", "laptop", "desktop", "computer",
    ]) {
        "desktop-tower"
    } else {
        "device-mobile"
    }
}

/// Whether the device's stored grants include the power scope. Off by default
/// because pairing never requests it.
pub fn power_controls_on(device: &PairedDevice) -> bool {
    device.scope_numbers.contains(&(Scope::SystemPower as i32))
}

/// Whether the device's stored grants include the AI chats scope. Off by default
/// because pairing never requests it.
pub fn chats_read_on(device: &PairedDevice) -> bool {
    device.scope_numbers.contains(&(Scope::ChatsRead as i32))
}

/// The row model for one paired phone, read against the PC's clock.
pub fn device_row(device: &PairedDevice, now_ms: u64) -> DeviceRow {
    DeviceRow {
        name: device.shown.clone(),
        picture: picture_for(&device.shown),
        status: seen_status(now_ms, device.last_seen_ms, &local_time),
    }
}

/// The line under the request's name when it replaces an earlier phone. Says
/// nothing about the time when the sighting is unknown.
pub fn replaced_line(name: &str, last_seen_ms: Option<u64>, now_ms: u64) -> String {
    match last_seen_ms {
        Some(seen) => format!(
            "This replaces the earlier {name} (last seen {}).",
            ago_text(now_ms.saturating_sub(seen))
        ),
        None => format!("This replaces the earlier {name}."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The moment "now" of these tests. Its local time is given to `clock`.
    const NOW: u64 = 1_800_000_000_000;

    #[test]
    fn last_here_says_today_with_the_time_on_the_same_day() {
        let now_local = LocalTime {
            year: 2026,
            month: 12,
            day: 20,
            hour: 16,
            minute: 5,
        };
        let seen_local = LocalTime {
            year: 2026,
            month: 12,
            day: 20,
            hour: 14,
            minute: 20,
        };
        assert_eq!(
            last_here_text(NOW, NOW - 2 * HOUR_MS, &clock(now_local, seen_local)),
            "Last here today at 14:20"
        );
    }

    #[test]
    fn last_here_says_yesterday_on_the_day_before() {
        let now_local = LocalTime {
            year: 2026,
            month: 12,
            day: 20,
            hour: 9,
            minute: 0,
        };
        let seen_local = LocalTime {
            year: 2026,
            month: 12,
            day: 19,
            hour: 23,
            minute: 40,
        };
        assert_eq!(
            last_here_text(NOW, NOW - 9 * HOUR_MS, &clock(now_local, seen_local)),
            "Last here yesterday"
        );
    }

    #[test]
    fn last_here_gives_the_day_and_month_for_this_year_and_adds_the_year_before_it() {
        let now_local = LocalTime {
            year: 2026,
            month: 12,
            day: 20,
            hour: 9,
            minute: 0,
        };
        let this_year = LocalTime {
            year: 2026,
            month: 12,
            day: 3,
            hour: 8,
            minute: 15,
        };
        assert_eq!(
            last_here_text(NOW, NOW - 17 * DAY_MS, &clock(now_local, this_year)),
            "Last here on 3 December"
        );
        let earlier = LocalTime {
            year: 2025,
            month: 12,
            day: 3,
            hour: 8,
            minute: 15,
        };
        assert_eq!(
            last_here_text(NOW, NOW - 382 * DAY_MS, &clock(now_local, earlier)),
            "Last here on 3 December 2025"
        );
    }

    #[test]
    fn a_clock_that_went_back_never_says_connected_and_still_gives_its_own_time() {
        let now_local = LocalTime {
            year: 2026,
            month: 12,
            day: 20,
            hour: 9,
            minute: 0,
        };
        let future_today = LocalTime {
            year: 2026,
            month: 12,
            day: 20,
            hour: 14,
            minute: 20,
        };
        let future = NOW + 5 * HOUR_MS;
        assert_eq!(
            last_here_text(NOW, future, &clock(now_local, future_today)),
            "Last here today at 14:20"
        );
        assert_ne!(
            seen_status(NOW, Some(future), &clock(now_local, future_today)),
            SeenStatus::Online
        );
    }

    #[test]
    fn a_sighting_just_now_is_connected_now_and_older_ones_are_last_here() {
        let now_local = LocalTime {
            year: 2026,
            month: 12,
            day: 20,
            hour: 9,
            minute: 0,
        };
        let clock_now = clock(now_local, now_local);
        assert_eq!(seen_status(NOW, Some(NOW), &clock_now), SeenStatus::Online);
        assert_eq!(
            seen_status(NOW, Some(NOW - ONLINE_WINDOW_MS + 1), &clock_now),
            SeenStatus::Online
        );
        assert_eq!(
            status_line(&SeenStatus::Online).as_deref(),
            Some("Connected now")
        );
        assert_eq!(seen_status(NOW, None, &clock_now), SeenStatus::Unknown);
        assert_eq!(status_line(&SeenStatus::Unknown), None);
    }

    #[test]
    fn pictures_follow_the_name_tablets_and_pcs_get_their_own_and_phones_the_default() {
        assert_eq!(picture_for("iPad"), "device-tablet");
        assert_eq!(picture_for("Galaxy Tab S9"), "device-tablet");
        assert_eq!(picture_for("Tablet"), "device-tablet");
        assert_eq!(picture_for("Office PC"), "desktop-tower");
        assert_eq!(picture_for("Mac"), "desktop-tower");
        assert_eq!(picture_for("Pixel 9"), "device-mobile");
        assert_eq!(picture_for("iPhone (3FA9)"), "device-mobile");
        assert_eq!(
            picture_for("Tabletop game phone"),
            "device-mobile",
            "a word must match, not a part of one"
        );
    }

    #[test]
    fn a_device_row_has_its_picture_and_status() {
        let device = PairedDevice {
            id: "a".into(),
            name: "iPad".into(),
            shown: "iPad".into(),
            paired_at_ms: 1,
            last_seen_ms: Some(NOW - 3 * DAY_MS),
            scope_numbers: vec![Scope::SystemPower as i32],
        };
        let row = device_row(&device, NOW);
        assert_eq!(row.picture, "device-tablet");
        assert_eq!(row.name, "iPad");
        assert!(matches!(row.status, SeenStatus::Last(_)));
    }

    #[test]
    fn replaced_line_mentions_the_last_seen_time_only_when_known() {
        assert_eq!(
            replaced_line("Pixel 9", Some(NOW - 3 * DAY_MS), NOW),
            "This replaces the earlier Pixel 9 (last seen 3 days ago)."
        );
        assert_eq!(
            replaced_line("Pixel 9", None, NOW),
            "This replaces the earlier Pixel 9."
        );
    }

    #[test]
    fn ago_text_is_plain_and_pluralised() {
        assert_eq!(ago_text(0), "just now");
        assert_eq!(ago_text(5 * MINUTE_MS), "5 minutes ago");
        assert_eq!(ago_text(3 * DAY_MS), "3 days ago");
        assert_eq!(ago_text(400 * DAY_MS), "over a year ago");
    }

    /// A fake PC clock: `NOW` reads as `now`, every other moment as `seen`.
    fn clock(now: LocalTime, seen: LocalTime) -> impl Fn(u64) -> Option<LocalTime> {
        move |ms| Some(if ms == NOW { now } else { seen })
    }
}
