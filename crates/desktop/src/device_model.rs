//! Pure text and row decisions for the paired devices list and the pairing
//! request card: when a phone counts as online, how long ago it was last seen,
//! and which phones are duplicate copies of one another.

use std::time::{SystemTime, UNIX_EPOCH};

use deck_protocol::Scope;

use crate::helpers::PairedDevice;

/// A phone seen within this many milliseconds is shown as online.
pub const ONLINE_WINDOW_MS: u64 = 2 * 60 * 1000;
/// Plain label for the per-device power grant switch.
pub const POWER_CONTROLS_LABEL: &str = "Power controls";

const MINUTE_MS: u64 = 60 * 1000;
const HOUR_MS: u64 = 60 * MINUTE_MS;
const DAY_MS: u64 = 24 * HOUR_MS;

/// What the list says about a phone's connection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SeenStatus {
    /// Seen within `ONLINE_WINDOW_MS`.
    Online,
    /// Last seen this long ago, for example "3 days ago".
    Ago(String),
    /// Saved before sightings were recorded. Nothing is said.
    Unknown,
}

/// One row of the paired devices list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceRow {
    pub initial: char,
    pub name: String,
    pub status: SeenStatus,
    /// Whether the stored grant includes `SYSTEM_POWER`; off by default.
    pub power_controls: bool,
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

/// The connection status of a phone. A sighting in the future (a clock that
/// moved) counts as online.
pub fn seen_status(now_ms: u64, last_seen_ms: Option<u64>) -> SeenStatus {
    match last_seen_ms {
        None => SeenStatus::Unknown,
        Some(seen) => {
            let age = now_ms.saturating_sub(seen);
            if age < ONLINE_WINDOW_MS {
                SeenStatus::Online
            } else {
                SeenStatus::Ago(ago_text(age))
            }
        }
    }
}

/// The second line of a device row. `None` for an unknown sighting.
pub fn status_line(status: &SeenStatus) -> Option<String> {
    match status {
        SeenStatus::Online => Some("seen just now".to_string()),
        SeenStatus::Ago(text) => Some(format!("last seen {text}")),
        SeenStatus::Unknown => None,
    }
}

/// The capital letter shown in the circle. Falls back to "?" for an empty name.
pub fn initial_of(name: &str) -> char {
    name.trim()
        .chars()
        .next()
        .map(|first| first.to_uppercase().next().unwrap_or(first))
        .unwrap_or('?')
}

/// Whether the device's stored grants include the power scope. Off by default
/// because pairing never requests it.
pub fn power_controls_on(device: &PairedDevice) -> bool {
    device.scope_numbers.contains(&(Scope::SystemPower as i32))
}

/// The row model for one paired phone.
pub fn device_row(device: &PairedDevice, now_ms: u64) -> DeviceRow {
    DeviceRow {
        initial: initial_of(&device.name),
        name: device.name.clone(),
        status: seen_status(now_ms, device.last_seen_ms),
        power_controls: power_controls_on(device),
    }
}

/// Grouping key for duplicates. Matches the host rule: trimmed and lower case.
fn name_key(name: &str) -> String {
    name.trim().to_lowercase()
}

/// The calm banner for duplicate copies, or `None` when no phone is listed twice.
/// The sentence counts the older copies, not the phones.
pub fn duplicate_sentence(devices: &[PairedDevice]) -> Option<String> {
    let mut groups: Vec<(String, usize)> = Vec::new();
    for device in devices {
        let key = name_key(&device.name);
        match groups.iter_mut().find(|(existing, _)| *existing == key) {
            Some((_, count)) => *count += 1,
            None => groups.push((key, 1)),
        }
    }
    let duplicated: Vec<&(String, usize)> = groups.iter().filter(|(_, n)| *n > 1).collect();
    let older: usize = duplicated.iter().map(|(_, n)| n - 1).sum();
    if older == 0 {
        return None;
    }
    let copies = if older == 1 {
        "1 older copy".to_string()
    } else {
        format!("{older} older copies")
    };
    if duplicated.len() == 1 {
        let name = devices
            .iter()
            .find(|device| name_key(&device.name) == duplicated[0].0)
            .map(|device| device.name.clone())
            .unwrap_or_default();
        let verb = if older == 1 { "is" } else { "are" };
        Some(format!("{copies} of {name} {verb} listed."))
    } else {
        Some(format!(
            "{copies} from {} phones are listed.",
            duplicated.len()
        ))
    }
}

/// The line under the device details on a pairing request that replaces an
/// earlier phone. Says nothing about the time when the sighting is unknown.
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

    const NOW: u64 = 1_800_000_000_000;

    fn device(id: &str, name: &str, last_seen_ms: Option<u64>) -> PairedDevice {
        device_with_scopes(id, name, last_seen_ms, vec![1, 2, 3, 4, 5])
    }

    fn device_with_scopes(
        id: &str,
        name: &str,
        last_seen_ms: Option<u64>,
        scope_numbers: Vec<i32>,
    ) -> PairedDevice {
        PairedDevice {
            id: id.to_string(),
            name: name.to_string(),
            paired_at_ms: 1,
            last_seen_ms,
            scope_numbers,
        }
    }

    #[test]
    fn ago_text_is_plain_and_pluralised() {
        assert_eq!(ago_text(0), "just now");
        assert_eq!(ago_text(59_999), "just now");
        assert_eq!(ago_text(MINUTE_MS), "1 minute ago");
        assert_eq!(ago_text(5 * MINUTE_MS), "5 minutes ago");
        assert_eq!(ago_text(HOUR_MS), "1 hour ago");
        assert_eq!(ago_text(23 * HOUR_MS), "23 hours ago");
        assert_eq!(ago_text(DAY_MS), "1 day ago");
        assert_eq!(ago_text(3 * DAY_MS), "3 days ago");
        assert_eq!(ago_text(29 * DAY_MS), "29 days ago");
        assert_eq!(ago_text(45 * DAY_MS), "1 month ago");
        assert_eq!(ago_text(200 * DAY_MS), "6 months ago");
        assert_eq!(ago_text(400 * DAY_MS), "over a year ago");
    }

    #[test]
    fn unknown_sighting_says_nothing() {
        let status = seen_status(NOW, None);
        assert_eq!(status, SeenStatus::Unknown);
        assert_eq!(status_line(&status), None);
    }

    #[test]
    fn recent_sightings_are_online_and_older_ones_are_ago() {
        assert_eq!(seen_status(NOW, Some(NOW)), SeenStatus::Online);
        assert_eq!(
            seen_status(NOW, Some(NOW - ONLINE_WINDOW_MS + 1)),
            SeenStatus::Online
        );
        // A sighting in the future (clock moved) is still online.
        assert_eq!(seen_status(NOW, Some(NOW + 5_000)), SeenStatus::Online);
        assert_eq!(
            seen_status(NOW, Some(NOW - 3 * DAY_MS)),
            SeenStatus::Ago("3 days ago".to_string())
        );
        assert_eq!(
            status_line(&SeenStatus::Ago("3 days ago".to_string())).as_deref(),
            Some("last seen 3 days ago")
        );
        assert_eq!(
            status_line(&SeenStatus::Online).as_deref(),
            Some("seen just now")
        );
    }

    #[test]
    fn initials_come_from_the_first_visible_letter() {
        assert_eq!(initial_of("OnePlus CPH2649"), 'O');
        assert_eq!(initial_of("  pixel 9"), 'P');
        assert_eq!(initial_of("éclair"), 'É');
        assert_eq!(initial_of(""), '?');
        assert_eq!(initial_of("   "), '?');
    }

    #[test]
    fn device_row_combines_name_initial_and_status() {
        let row = device_row(&device("d1", "Pixel 9", Some(NOW - 3 * DAY_MS)), NOW);
        assert_eq!(row.initial, 'P');
        assert_eq!(row.name, "Pixel 9");
        assert_eq!(row.status, SeenStatus::Ago("3 days ago".to_string()));
        let old = device_row(&device("d2", "Old", None), NOW);
        assert_eq!(old.status, SeenStatus::Unknown);
    }

    #[test]
    fn duplicate_sentence_counts_older_copies_of_one_phone() {
        let devices = vec![
            device("a", "OnePlus CPH2649", Some(NOW)),
            device("b", "onePlus cph2649 ", Some(NOW - DAY_MS)),
            device("c", "OnePlus CPH2649", Some(NOW - 2 * DAY_MS)),
            device("d", "Pixel 9", Some(NOW)),
        ];
        assert_eq!(
            duplicate_sentence(&devices).as_deref(),
            Some("2 older copies of OnePlus CPH2649 are listed.")
        );
        let pair = vec![
            device("a", "Pixel 9", None),
            device("b", "Pixel 9", Some(NOW)),
        ];
        assert_eq!(
            duplicate_sentence(&pair).as_deref(),
            Some("1 older copy of Pixel 9 is listed.")
        );
    }

    #[test]
    fn duplicate_sentence_spans_several_phones_and_is_none_without_duplicates() {
        let devices = vec![
            device("a", "Pixel 9", None),
            device("b", "Pixel 9", None),
            device("c", "Tab", None),
            device("d", "Tab", None),
            device("e", "Tab", None),
        ];
        assert_eq!(
            duplicate_sentence(&devices).as_deref(),
            Some("3 older copies from 2 phones are listed.")
        );
        let distinct = vec![device("a", "Pixel 9", None), device("b", "Tab", None)];
        assert_eq!(duplicate_sentence(&distinct), None);
        assert_eq!(duplicate_sentence(&[]), None);
    }

    #[test]
    fn power_controls_are_off_by_default_and_follow_scope_six() {
        let plain = device("a", "Pixel 9", Some(NOW));
        assert!(!power_controls_on(&plain));
        assert!(!device_row(&plain, NOW).power_controls);

        let granted = device_with_scopes("b", "Pixel 9", Some(NOW), vec![1, 2, 3, 4, 5, 6]);
        assert!(power_controls_on(&granted));
        assert!(device_row(&granted, NOW).power_controls);

        let without_six = device_with_scopes("c", "Tablet", Some(NOW), vec![2, 3, 4, 5]);
        assert!(!power_controls_on(&without_six));
        assert!(!device_row(&without_six, NOW).power_controls);
    }

    #[test]
    fn power_controls_label_is_plain() {
        assert_eq!(POWER_CONTROLS_LABEL, "Power controls");
        assert!(!POWER_CONTROLS_LABEL.contains('!'));
        assert!(!POWER_CONTROLS_LABEL.contains('\u{2014}'));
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
}
