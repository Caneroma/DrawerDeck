//! Dates without a library: day numbers from 1970, the weekday, and the values a
//! calendar file writes (`20260329`, `20260329T020000`, with `Z` for UTC). Times are
//! kept as seconds of the wall clock, counted as if they were UTC. Pure.

/// The seconds in a day.
pub const DAY: i64 = 86_400;

/// How a value of a calendar file says where it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A whole day: `20260329`.
    Date,
    /// A time with no zone: `20260329T020000`.
    Floating,
    /// A time in UTC: `20260329T020000Z`.
    Utc,
}

pub fn is_leap(year: i64) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

pub fn days_in_month(year: i64, month: i64) -> i64 {
    match month {
        2 if is_leap(year) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// The day number of a date: 0 for 1970-01-01, negative before.
pub fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// The year, month and day of a day number.
pub fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

/// The weekday of a day number: 0 for Monday up to 6 for Sunday.
pub fn weekday(days: i64) -> u8 {
    (days + 3).rem_euclid(7) as u8
}

/// The wall-clock seconds of a calendar value and its kind. A whole day is midnight.
/// None when the value is not a real date and time (years 1 to 9999 only).
pub fn parse_stamp(value: &str) -> Option<(i64, Kind)> {
    let (date, time, utc) = match value.len() {
        8 => (value, None, false),
        16 if value.as_bytes()[8] == b'T' && value.ends_with('Z') => {
            (&value[..8], Some(&value[9..15]), true)
        }
        15 if value.as_bytes()[8] == b'T' => (&value[..8], Some(&value[9..15]), false),
        _ => return None,
    };
    if !date.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let year: i64 = date[..4].parse().ok()?;
    let month: i64 = date[4..6].parse().ok()?;
    let day: i64 = date[6..8].parse().ok()?;
    if !(1..=9999).contains(&year) || !(1..=12).contains(&month) {
        return None;
    }
    if !(1..=days_in_month(year, month)).contains(&day) {
        return None;
    }
    let mut secs = days_from_civil(year, month, day) * DAY;
    let kind = match time {
        None => Kind::Date,
        Some(t) => {
            if !t.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            let hour: i64 = t[..2].parse().ok()?;
            let minute: i64 = t[2..4].parse().ok()?;
            let second: i64 = t[4..6].parse().ok()?;
            if hour > 23 || minute > 59 || second > 59 {
                return None;
            }
            secs += hour * 3600 + minute * 60 + second;
            if utc { Kind::Utc } else { Kind::Floating }
        }
    };
    Some((secs, kind))
}

/// An offset such as `+0100` or `-051530`, in seconds.
pub fn parse_offset(value: &str) -> Option<i32> {
    let sign = match value.as_bytes().first()? {
        b'+' => 1,
        b'-' => -1,
        _ => return None,
    };
    let digits = &value[1..];
    if !(digits.len() == 4 || digits.len() == 6) || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let hours: i32 = digits[..2].parse().ok()?;
    let minutes: i32 = digits[2..4].parse().ok()?;
    let seconds: i32 = if digits.len() == 6 {
        digits[4..].parse().ok()?
    } else {
        0
    };
    if minutes > 59 || seconds > 59 {
        return None;
    }
    Some(sign * (hours * 3600 + minutes * 60 + seconds))
}

#[cfg(test)]
#[path = "civil_tests.rs"]
mod tests;
