//! The dates of a repeated meeting: the rules RRULE says (DAILY to YEARLY, with the
//! parts a calendar app writes), counted from the first date. Wall-clock seconds in,
//! wall-clock seconds out. A rule this reader does not know is `Unknown`: then only
//! the first date counts, never a guessed one.
//!
//! Work is limited twice: at most `MAX_STEPS` periods for one rule, and the `Work`
//! budget for the whole file (one unit for each period, each day looked at and each
//! date given back). A COUNT needs every date from the first, so such a rule is read
//! from its first date; any other rule starts at the period before the window.

use super::civil::{
    DAY, Kind, civil_from_days, days_from_civil, days_in_month, parse_stamp, weekday,
};

/// The most periods one rule may go through: a daily rule from 2004 with a count needs about 8400.
pub const MAX_STEPS: u64 = 20_000;
/// The most an interval may be; a larger one is unknown.
const MAX_INTERVAL: i64 = 100_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Freq {
    Daily,
    Weekly,
    Monthly,
    Yearly,
}

/// A rule this reader knows. Weekdays count from Monday = 0; a day with ordinal 0 has
/// no number. `until` is the last wall-clock second and whether it is UTC.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rule {
    pub freq: Freq,
    pub interval: i64,
    pub count: Option<u64>,
    pub until: Option<(i64, bool)>,
    pub by_month: Vec<u32>,
    pub by_month_day: Vec<i32>,
    pub by_day: Vec<(i32, u8)>,
    pub by_set_pos: Vec<i32>,
    pub wkst: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Parsed {
    Rule(Rule),
    Unknown,
}

/// What the reading may still spend. Spent units are never given back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Work {
    pub left: u64,
}

impl Work {
    fn spend(&mut self, units: u64) -> bool {
        if self.left < units {
            self.left = 0;
            return false;
        }
        self.left -= units;
        true
    }
}

const WEEKDAYS: [&str; 7] = ["MO", "TU", "WE", "TH", "FR", "SA", "SU"];

fn weekday_of(text: &str) -> Option<u8> {
    WEEKDAYS
        .iter()
        .position(|day| *day == text)
        .map(|i| i as u8)
}

fn numbers<T: std::str::FromStr>(list: &str, valid: impl Fn(&T) -> bool) -> Option<Vec<T>> {
    let mut out = Vec::new();
    for part in list.split(',') {
        let value: T = part.parse().ok()?;
        if !valid(&value) {
            return None;
        }
        out.push(value);
    }
    if out.is_empty() { None } else { Some(out) }
}

/// Reads an RRULE value. Anything not understood, a repeated part, or a part that is
/// not valid for its frequency makes it `Unknown`.
pub fn parse_rule(value: &str) -> Parsed {
    match read_rule(value) {
        Some(rule) => Parsed::Rule(rule),
        None => Parsed::Unknown,
    }
}

fn read_rule(value: &str) -> Option<Rule> {
    let mut freq = None;
    let mut interval = None;
    let mut count = None;
    let mut until = None;
    let mut by_month = None;
    let mut by_month_day = None;
    let mut by_day: Option<Vec<(i32, u8)>> = None;
    let mut by_set_pos = None;
    let mut wkst = None;
    for part in value.split(';') {
        let (key, val) = part.split_once('=')?;
        let fresh = match key {
            "FREQ" => freq
                .replace(match val {
                    "DAILY" => Freq::Daily,
                    "WEEKLY" => Freq::Weekly,
                    "MONTHLY" => Freq::Monthly,
                    "YEARLY" => Freq::Yearly,
                    _ => return None,
                })
                .is_none(),
            "INTERVAL" => interval
                .replace(
                    val.parse::<i64>()
                        .ok()
                        .filter(|i| (1..=MAX_INTERVAL).contains(i))?,
                )
                .is_none(),
            "COUNT" => count
                .replace(val.parse::<u64>().ok().filter(|c| *c >= 1)?)
                .is_none(),
            "UNTIL" => {
                let (secs, kind) = parse_stamp(val)?;
                let last = if kind == Kind::Date {
                    secs + DAY - 1
                } else {
                    secs
                };
                until.replace((last, kind == Kind::Utc)).is_none()
            }
            "BYMONTH" => by_month
                .replace(numbers::<u32>(val, |m| (1..=12).contains(m))?)
                .is_none(),
            "BYMONTHDAY" => by_month_day
                .replace(numbers::<i32>(val, |d| {
                    (1..=31).contains(d) || (-31..=-1).contains(d)
                })?)
                .is_none(),
            "BYDAY" => {
                let mut days = Vec::new();
                for item in val.split(',') {
                    let cut = item.len().checked_sub(2)?;
                    let (ord_text, day_text) = (item.get(..cut)?, item.get(cut..)?);
                    let weekday = weekday_of(day_text)?;
                    let ord = if ord_text.is_empty() || ord_text == "+" {
                        0
                    } else {
                        let ord: i32 = ord_text.parse().ok()?;
                        if ord == 0 || !(-53..=53).contains(&ord) {
                            return None;
                        }
                        ord
                    };
                    days.push((ord, weekday));
                }
                if days.is_empty() {
                    return None;
                }
                by_day.replace(days).is_none()
            }
            "BYSETPOS" => by_set_pos
                .replace(numbers::<i32>(val, |p| {
                    *p != 0 && (-366..=366).contains(p)
                })?)
                .is_none(),
            "WKST" => wkst.replace(weekday_of(val)?).is_none(),
            _ => return None,
        };
        if !fresh {
            return None;
        }
    }
    let freq = freq?;
    let by_day = by_day.unwrap_or_default();
    if by_day.iter().any(|(ord, _)| *ord != 0) && !matches!(freq, Freq::Monthly | Freq::Yearly) {
        return None;
    }
    Some(Rule {
        freq,
        interval: interval.unwrap_or(1),
        count,
        until,
        by_month: by_month.unwrap_or_default(),
        by_month_day: by_month_day.unwrap_or_default(),
        by_day,
        by_set_pos: by_set_pos.unwrap_or_default(),
        wkst: wkst.unwrap_or(0),
    })
}

/// The wall-clock seconds of the dates of a series that begins at `start`, between
/// `from` and `to` (both inclusive), in order. The first date is always the first
/// one, whether the rule matches it or not, and it is counted by COUNT. `rule` None
/// gives the first date only.
pub fn occurrences(
    start: i64,
    rule: Option<&Rule>,
    from: i64,
    to: i64,
    work: &mut Work,
) -> Vec<i64> {
    let mut out = Vec::new();
    if start > to {
        return out;
    }
    if start >= from {
        out.push(start);
    }
    let Some(rule) = rule else {
        return out;
    };
    let first = Base::new(start);
    let time_of_day = start.rem_euclid(DAY);
    let to_day = to.div_euclid(DAY);
    let from_day = from.div_euclid(DAY);
    let mut period = if rule.count.is_none() {
        first_period(rule, &first, from_day)
    } else {
        0
    };
    let mut emitted: u64 = 1;
    let mut steps: u64 = 0;
    'periods: while steps < MAX_STEPS {
        steps += 1;
        if !work.spend(1) {
            break;
        }
        let (days_from, days_to) = period_days(rule, &first, period);
        if days_from > to_day {
            break;
        }
        if !work.spend((days_to - days_from + 1) as u64) {
            break;
        }
        let mut set: Vec<i64> = (days_from..=days_to)
            .filter(|&day| matches(rule, &first, day))
            .collect();
        if !rule.by_set_pos.is_empty() {
            set = select_positions(&set, &rule.by_set_pos);
        }
        for day in set {
            let when = day * DAY + time_of_day;
            if when <= start {
                continue;
            }
            emitted += 1;
            if rule.count.is_some_and(|count| emitted > count) {
                break 'periods;
            }
            if when > to {
                break 'periods;
            }
            if when >= from {
                if !work.spend(1) {
                    break 'periods;
                }
                out.push(when);
            }
        }
        period += 1;
    }
    out
}

/// The first date's parts, which the defaults of a rule come from.
struct Base {
    day: i64,
    year: i64,
    month: i64,
    dom: i64,
    weekday: u8,
}

impl Base {
    fn new(start: i64) -> Self {
        let day = start.div_euclid(DAY);
        let (year, month, dom) = civil_from_days(day);
        Self {
            day,
            year,
            month,
            dom,
            weekday: weekday(day),
        }
    }
}

/// The first period to visit when the window is far from the first date. One period
/// before the window is kept, so that no date in it is missed.
fn first_period(rule: &Rule, first: &Base, from_day: i64) -> u64 {
    let interval = rule.interval;
    let behind = |gap: i64, step: i64| -> u64 {
        if gap <= 0 {
            0
        } else {
            ((gap / step) - 1).max(0) as u64
        }
    };
    match rule.freq {
        Freq::Daily => behind(from_day - first.day, interval),
        Freq::Weekly => {
            let start = week_start(first.day, rule.wkst);
            let window = week_start(from_day, rule.wkst);
            behind((window - start) / 7, interval)
        }
        Freq::Monthly => {
            let months = |year: i64, month: i64| year * 12 + month - 1;
            let (y, m, _) = civil_from_days(from_day);
            behind(months(y, m) - months(first.year, first.month), interval)
        }
        Freq::Yearly => {
            let (y, _, _) = civil_from_days(from_day);
            behind(y - first.year, interval)
        }
    }
}

/// The Monday, or `wkst`, on or before a day.
fn week_start(day: i64, wkst: u8) -> i64 {
    day - (weekday(day) as i64 - wkst as i64).rem_euclid(7)
}

/// The first and the last day of period number `k`, counted from the first date's period.
fn period_days(rule: &Rule, first: &Base, k: u64) -> (i64, i64) {
    let steps = k as i64 * rule.interval;
    match rule.freq {
        Freq::Daily => {
            let day = first.day + steps;
            (day, day)
        }
        Freq::Weekly => {
            let start = week_start(first.day, rule.wkst) + 7 * steps;
            (start, start + 6)
        }
        Freq::Monthly => {
            let index = first.year * 12 + first.month - 1 + steps;
            let (year, month) = (index.div_euclid(12), index.rem_euclid(12) + 1);
            let first_day = days_from_civil(year, month, 1);
            (first_day, first_day + days_in_month(year, month) - 1)
        }
        Freq::Yearly => {
            let year = first.year + steps;
            (days_from_civil(year, 1, 1), days_from_civil(year, 12, 31))
        }
    }
}

/// Whether a day is one of the dates of the rule.
fn matches(rule: &Rule, first: &Base, day: i64) -> bool {
    let (year, month, dom) = civil_from_days(day);
    let wd = weekday(day);
    let yearly = rule.freq == Freq::Yearly;
    let monthly = rule.freq == Freq::Monthly;
    if !rule.by_month.is_empty() && !rule.by_month.contains(&(month as u32)) {
        return false;
    }
    if yearly
        && rule.by_month.is_empty()
        && rule.by_month_day.is_empty()
        && rule.by_day.is_empty()
        && month != first.month
    {
        return false;
    }
    if !rule.by_month_day.is_empty() {
        let last = days_in_month(year, month);
        let hit = rule.by_month_day.iter().any(|&d| {
            if d > 0 {
                d as i64 == dom
            } else {
                last + d as i64 + 1 == dom
            }
        });
        if !hit {
            return false;
        }
    }
    if (monthly || yearly)
        && rule.by_month_day.is_empty()
        && rule.by_day.is_empty()
        && dom != first.dom
    {
        return false;
    }
    if rule.freq == Freq::Weekly && rule.by_day.is_empty() && wd != first.weekday {
        return false;
    }
    if !rule.by_day.is_empty() {
        let hit = rule
            .by_day
            .iter()
            .any(|&(ord, day_wd)| day_wd == wd && (ord == 0 || ordinal_matches(rule, day, ord)));
        if !hit {
            return false;
        }
    }
    true
}

/// Whether a day is the `ord`th (or, negative, the last) such weekday of its month, or of
/// its year when the rule is yearly without a month.
fn ordinal_matches(rule: &Rule, day: i64, ord: i32) -> bool {
    let (year, month, dom) = civil_from_days(day);
    let (position, from_end) = if rule.freq == Freq::Yearly && rule.by_month.is_empty() {
        let first_day = days_from_civil(year, 1, 1);
        let days_in_year = days_from_civil(year + 1, 1, 1) - first_day;
        let doy = day - first_day + 1;
        ((doy - 1) / 7 + 1, (days_in_year - doy) / 7 + 1)
    } else {
        let dim = days_in_month(year, month);
        ((dom - 1) / 7 + 1, (dim - dom) / 7 + 1)
    };
    if ord > 0 {
        position == ord as i64
    } else {
        from_end == -ord as i64
    }
}

/// The dates of a period picked by BYSETPOS, in order, without repeats.
fn select_positions(set: &[i64], positions: &[i32]) -> Vec<i64> {
    let n = set.len() as i64;
    let mut picked: Vec<i64> = positions
        .iter()
        .filter_map(|&p| {
            let index = if p > 0 { p as i64 - 1 } else { n + p as i64 };
            (0..n).contains(&index).then(|| set[index as usize])
        })
        .collect();
    picked.sort_unstable();
    picked.dedup();
    picked
}

#[cfg(test)]
#[path = "repeat_tests.rs"]
mod tests;
