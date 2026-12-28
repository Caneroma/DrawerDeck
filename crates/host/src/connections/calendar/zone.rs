//! What a time is in its zone. A zone is UTC, the PC's own zone (asked for each
//! instant through a function, so tests choose it), the rules of a `VTIMEZONE` of
//! the file, or a name of the table (`named`, from `zones.txt`). A wall-clock time that is missing at a change (spring) moves forward by
//! the gap; one that is twice (autumn) takes its first, earlier time. The rules of a
//! file are worked out for the years 1900 to 2100; outside them the nearest change
//! is used.

use super::civil::{DAY, days_from_civil, parse_offset, parse_stamp};
use super::lines::Prop;
use super::repeat::{Parsed, Work, occurrences, parse_rule};

/// The years whose changes are worked out.
const FIRST_YEAR: i64 = 1900;
const LAST_YEAR: i64 = 2100;
/// What one zone's rules may spend (see `repeat::Work`).
const ZONE_WORK: u64 = 1_000_000;

/// The moment (UTC seconds) from which the offset is `to`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Change {
    pub at: i64,
    pub to: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Zone {
    Utc,
    /// The PC's own zone, asked through the function given to the methods.
    Local,
    /// A file's rules: the changes in order, and the offset before the first one.
    Rules {
        changes: Vec<Change>,
        before: i32,
    },
}

impl Zone {
    /// The zone of one `VTIMEZONE` block, from its STANDARD and DAYLIGHT parts. None when
    /// no part gives a change.
    pub fn from_vtimezone(props: &[Prop]) -> Option<Zone> {
        let mut found: Vec<(i64, i32, i32)> = Vec::new();
        let mut part: Option<Vec<&Prop>> = None;
        for prop in props {
            match (prop.name.as_str(), prop.value.as_str()) {
                ("BEGIN", "STANDARD" | "DAYLIGHT") => part = Some(Vec::new()),
                ("END", "STANDARD" | "DAYLIGHT") => {
                    if let Some(lines) = part.take() {
                        part_changes(&lines, &mut found);
                    }
                }
                _ => {
                    if let Some(lines) = part.as_mut() {
                        lines.push(prop);
                    }
                }
            }
        }
        found.sort_by_key(|(at, _, _)| *at);
        found.dedup_by_key(|(at, _, _)| *at);
        let (_, _, before) = *found.first()?;
        let changes = found.iter().map(|&(at, to, _)| Change { at, to }).collect();
        Some(Zone::Rules { changes, before })
    }

    /// The offset in seconds at a moment (UTC seconds).
    pub fn offset_at(&self, utc: i64, local: &dyn Fn(i64) -> i32) -> i32 {
        match self {
            Zone::Utc => 0,
            Zone::Local => local(utc),
            Zone::Rules { changes, before } => {
                let passed = changes.partition_point(|change| change.at <= utc);
                if passed == 0 {
                    *before
                } else {
                    changes[passed - 1].to
                }
            }
        }
    }

    /// The moment (UTC seconds) of a wall-clock time (seconds counted as if UTC) in this
    /// zone. A time that exists once gives that moment. A time missing at a change gives
    /// the moment that the offset from before the change gives (the gap is kept). A time
    /// that is twice gives the first of the two.
    pub fn to_utc(&self, wall: i64, local: &dyn Fn(i64) -> i32) -> i64 {
        let before = self.offset_at(wall - DAY, local);
        let after = self.offset_at(wall + DAY, local);
        let valid = [before, after]
            .into_iter()
            .filter(|&offset| self.offset_at(wall - i64::from(offset), local) == offset)
            .max();
        match valid {
            Some(offset) => wall - i64::from(offset),
            None => wall - i64::from(before),
        }
    }
}

/// The changes of one STANDARD or DAYLIGHT part: (moment, offset to, offset from).
fn part_changes(lines: &[&Prop], found: &mut Vec<(i64, i32, i32)>) {
    let find = |name: &str| lines.iter().find(|p| p.name == name);
    let (Some(start), Some(from), Some(to)) = (
        find("DTSTART").and_then(|p| parse_stamp(&p.value)),
        find("TZOFFSETFROM").and_then(|p| parse_offset(&p.value)),
        find("TZOFFSETTO").and_then(|p| parse_offset(&p.value)),
    ) else {
        return;
    };
    let rules: Vec<&Prop> = lines
        .iter()
        .copied()
        .filter(|p| p.name == "RRULE")
        .collect();
    // A part with more than one rule, or a rule that is not known, gives its first date only.
    let rule = match rules.as_slice() {
        [only] => match parse_rule(&only.value) {
            Parsed::Rule(rule) => Some(rule),
            Parsed::Unknown => None,
        },
        _ => None,
    };
    let first = days_from_civil(FIRST_YEAR, 1, 1) * DAY;
    let last = days_from_civil(LAST_YEAR, 12, 31) * DAY + DAY - 1;
    let mut work = Work { left: ZONE_WORK };
    let mut walls = occurrences(start.0, rule.as_ref(), first, last, &mut work);
    for prop in lines.iter().filter(|p| p.name == "RDATE") {
        for value in prop.value.split(',') {
            let value = value.split('/').next().unwrap_or_default();
            if let Some((wall, _)) =
                parse_stamp(value).filter(|(wall, _)| (first..=last).contains(wall))
            {
                walls.push(wall);
            }
        }
    }
    for wall in walls {
        found.push((wall - i64::from(from), to, from));
    }
}

/// The table of zones by name (`scripts/gen-zones.py` writes it): a first line naming the
/// tz database version, then `L <id> <before> <at>:<to>...` rule lists and `N <name> <id>`
/// names, lower case, sorted.
const TABLE: &str = include_str!("zones.txt");
/// A longer name is nobody's zone; it is not looked up.
const MAX_NAME_BYTES: usize = 128;

/// The zone the table gives a name: an IANA name or a Windows one. Case does not count, a
/// leading `/` is left out, and when the whole name is not in the table its last three
/// and then two parts are tried. None when nobody knows the name. The name is only compared
/// with the table's lines; it is never a path.
pub fn named(id: &str) -> Option<Zone> {
    if id.len() > MAX_NAME_BYTES {
        return None;
    }
    let id = id.trim().trim_start_matches('/').to_ascii_lowercase();
    let parts: Vec<&str> = id.split('/').collect();
    let mut tries = vec![id.clone()];
    for count in [3, 2] {
        if parts.len() > count {
            tries.push(parts[parts.len() - count..].join("/"));
        }
    }
    let list = tries.iter().find_map(|name| {
        TABLE.lines().find_map(|line| {
            let (key, list) = line.strip_prefix("N ")?.rsplit_once(' ')?;
            (key == name).then_some(list)
        })
    })?;
    rules(list)
}

/// The rule list with this id, as a zone; None when the table's line does not read.
fn rules(list: &str) -> Option<Zone> {
    let body = TABLE.lines().find_map(|line| {
        let (number, body) = line.strip_prefix("L ")?.split_once(' ')?;
        (number == list).then_some(body)
    })?;
    let mut numbers = body.split(' ');
    let before = numbers.next()?.parse().ok()?;
    let changes = numbers
        .map(|pair| {
            let (at, to) = pair.split_once(':')?;
            Some(Change {
                at: at.parse().ok()?,
                to: to.parse().ok()?,
            })
        })
        .collect::<Option<Vec<Change>>>()?;
    Some(Zone::Rules { changes, before })
}

#[cfg(test)]
#[path = "zone_tests.rs"]
mod tests;
