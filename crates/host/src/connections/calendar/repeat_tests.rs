use super::{DAY, Freq, Parsed, Work, occurrences, parse_rule};
use crate::connections::calendar::civil::{civil_from_days, days_from_civil};

/// Wall-clock seconds of a made-up date and time.
fn at(y: i64, m: i64, d: i64, h: i64, mi: i64) -> i64 {
    days_from_civil(y, m, d) * DAY + h * 3600 + mi * 60
}

/// `YYYY-MM-DD HH:MM` for a wall-clock second, to read the tests at a glance.
fn show(secs: i64) -> String {
    let (y, m, d) = civil_from_days(secs.div_euclid(DAY));
    let s = secs.rem_euclid(DAY);
    format!("{y:04}-{m:02}-{d:02} {:02}:{:02}", s / 3600, s % 3600 / 60)
}

/// The occurrences of a rule text that starts at `start`, between `from` and `to`.
fn run(start: i64, rule: &str, from: i64, to: i64) -> Vec<String> {
    let Parsed::Rule(rule) = parse_rule(rule) else {
        panic!("{rule:?} is a rule this reader knows");
    };
    let mut work = Work { left: 10_000_000 };
    occurrences(start, Some(&rule), from, to, &mut work)
        .into_iter()
        .map(show)
        .collect()
}

fn wide(start: i64, rule: &str) -> Vec<String> {
    run(start, rule, start, at(2040, 1, 1, 0, 0))
}

#[test]
fn a_day_with_a_character_that_is_not_ascii_is_unknown_and_does_not_panic() {
    assert!(matches!(
        parse_rule("FREQ=WEEKLY;BYDAY=\u{e9}"),
        Parsed::Unknown
    ));
    assert!(matches!(
        parse_rule("FREQ=WEEKLY;BYDAY=M\u{e9}"),
        Parsed::Unknown
    ));
}

#[test]
fn rules_the_reader_knows_are_read() {
    assert!(
        matches!(parse_rule("FREQ=WEEKLY;COUNT=3"), Parsed::Rule(r) if r.freq == Freq::Weekly && r.count == Some(3))
    );
    assert!(matches!(
        parse_rule("FREQ=MONTHLY;BYDAY=-1FR;WKST=SU"),
        Parsed::Rule(_)
    ));
    assert!(matches!(
        parse_rule("FREQ=YEARLY;BYMONTH=2;BYMONTHDAY=-1;BYSETPOS=-2"),
        Parsed::Rule(_)
    ));
    assert!(
        matches!(parse_rule("FREQ=DAILY;UNTIL=20261231T235959Z"), Parsed::Rule(r) if r.until == Some((at(2026, 12, 31, 23, 59) + 59, true)))
    );
    assert!(
        matches!(parse_rule("FREQ=DAILY;UNTIL=20261231"), Parsed::Rule(r) if r.until == Some((at(2026, 12, 31, 23, 59) + 59, false)))
    );
}

#[test]
fn rules_the_reader_does_not_know_are_unknown() {
    for text in [
        "",
        "COUNT=3",
        "FREQ=HOURLY",
        "FREQ=WEEKLY;BYHOUR=9",
        "FREQ=WEEKLY;BYWEEKNO=5",
        "FREQ=YEARLY;BYYEARDAY=60",
        "FREQ=WEEKLY;RSCALE=CHINESE",
        "FREQ=DAILY;BYDAY=1MO",
        "FREQ=WEEKLY;BYDAY=-1FR",
        "FREQ=WEEKLY;COUNT=0",
        "FREQ=WEEKLY;INTERVAL=0",
        "FREQ=WEEKLY;FREQ=DAILY",
        "FREQ=WEEKLY;BYMONTHDAY=32",
        "FREQ=MONTHLY;BYMONTHDAY=0",
        "FREQ=MONTHLY;BYSETPOS=0",
        "FREQ=WEEKLY;BYDAY=XX",
        "FREQ=WEEKLY;UNTIL=2026-12-31",
        "FREQ=WEEKLY;WKST=XX",
        "FREQ=WEEKLY;BYMONTH=",
    ] {
        assert!(
            matches!(parse_rule(text), Parsed::Unknown),
            "{text:?} is unknown"
        );
    }
}

#[test]
fn daily_with_a_count_counts_the_first_date_too() {
    assert_eq!(
        wide(at(2026, 3, 2, 9, 0), "FREQ=DAILY;COUNT=3"),
        ["2026-03-02 09:00", "2026-03-03 09:00", "2026-03-04 09:00"]
    );
}

#[test]
fn an_interval_skips_periods() {
    assert_eq!(
        wide(at(2026, 3, 2, 9, 0), "FREQ=DAILY;INTERVAL=2;COUNT=3"),
        ["2026-03-02 09:00", "2026-03-04 09:00", "2026-03-06 09:00"]
    );
}

#[test]
fn weekly_by_day_lists_the_days_of_each_week() {
    assert_eq!(
        wide(at(2026, 3, 2, 9, 0), "FREQ=WEEKLY;BYDAY=MO,WE;COUNT=4"),
        [
            "2026-03-02 09:00",
            "2026-03-04 09:00",
            "2026-03-09 09:00",
            "2026-03-11 09:00"
        ]
    );
}

#[test]
fn weekly_without_a_day_repeats_the_weekday_of_the_first_date() {
    assert_eq!(
        wide(at(2026, 3, 2, 9, 0), "FREQ=WEEKLY;COUNT=2"),
        ["2026-03-02 09:00", "2026-03-09 09:00"]
    );
}

#[test]
fn the_first_date_counts_even_when_the_rule_does_not_match_it() {
    assert_eq!(
        wide(at(2026, 3, 3, 9, 0), "FREQ=WEEKLY;BYDAY=MO;COUNT=2"),
        ["2026-03-03 09:00", "2026-03-09 09:00"]
    );
}

#[test]
fn the_week_starts_on_wkst() {
    let start = at(2026, 3, 2, 9, 0);
    assert_eq!(
        wide(start, "FREQ=WEEKLY;INTERVAL=2;BYDAY=SU,MO;WKST=SU;COUNT=4"),
        [
            "2026-03-02 09:00",
            "2026-03-15 09:00",
            "2026-03-16 09:00",
            "2026-03-29 09:00"
        ]
    );
    assert_eq!(
        wide(start, "FREQ=WEEKLY;INTERVAL=2;BYDAY=SU,MO;WKST=MO;COUNT=4"),
        [
            "2026-03-02 09:00",
            "2026-03-08 09:00",
            "2026-03-16 09:00",
            "2026-03-22 09:00"
        ]
    );
}

#[test]
fn last_friday_of_the_month() {
    assert_eq!(
        wide(at(2026, 1, 30, 18, 0), "FREQ=MONTHLY;BYDAY=-1FR;COUNT=4"),
        [
            "2026-01-30 18:00",
            "2026-02-27 18:00",
            "2026-03-27 18:00",
            "2026-04-24 18:00"
        ]
    );
}

#[test]
fn second_tuesday_of_the_month() {
    assert_eq!(
        wide(at(2026, 1, 13, 10, 0), "FREQ=MONTHLY;BYDAY=2TU;COUNT=2"),
        ["2026-01-13 10:00", "2026-02-10 10:00"]
    );
}

#[test]
fn negative_month_day_is_counted_from_the_end() {
    assert_eq!(
        wide(at(2026, 1, 31, 8, 0), "FREQ=MONTHLY;BYMONTHDAY=-1;COUNT=3"),
        ["2026-01-31 08:00", "2026-02-28 08:00", "2026-03-31 08:00"]
    );
}

#[test]
fn a_monthly_rule_from_the_31st_skips_the_short_months() {
    assert_eq!(
        wide(at(2026, 1, 31, 8, 0), "FREQ=MONTHLY;COUNT=3"),
        ["2026-01-31 08:00", "2026-03-31 08:00", "2026-05-31 08:00"]
    );
}

#[test]
fn by_set_pos_picks_from_the_month() {
    assert_eq!(
        wide(
            at(2026, 1, 30, 12, 0),
            "FREQ=MONTHLY;BYDAY=MO,TU,WE,TH,FR;BYSETPOS=-1;COUNT=3"
        ),
        ["2026-01-30 12:00", "2026-02-27 12:00", "2026-03-31 12:00"]
    );
}

#[test]
fn yearly_by_month_and_day_of_the_week() {
    assert_eq!(
        wide(
            at(2026, 11, 1, 7, 0),
            "FREQ=YEARLY;BYMONTH=11;BYDAY=1SU;COUNT=3"
        ),
        ["2026-11-01 07:00", "2027-11-07 07:00", "2028-11-05 07:00"]
    );
}

#[test]
fn yearly_from_the_29th_of_february_keeps_to_leap_years() {
    assert_eq!(
        wide(at(2024, 2, 29, 6, 0), "FREQ=YEARLY;COUNT=3"),
        ["2024-02-29 06:00", "2028-02-29 06:00", "2032-02-29 06:00"]
    );
}

#[test]
fn until_is_read_as_the_last_day_when_it_is_a_date() {
    let Parsed::Rule(rule) = parse_rule("FREQ=DAILY;UNTIL=20260304") else {
        panic!("a rule this reader knows");
    };
    let (until, utc) = rule.until.expect("an until");
    assert!(!utc);
    assert_eq!(show(until), "2026-03-04 23:59");
}

#[test]
fn a_window_far_from_the_first_date_gives_its_dates_only() {
    assert_eq!(
        run(
            at(2026, 3, 2, 9, 0),
            "FREQ=DAILY",
            at(2026, 6, 1, 0, 0),
            at(2026, 6, 3, 0, 0)
        ),
        ["2026-06-01 09:00", "2026-06-02 09:00"]
    );
}

#[test]
fn a_series_that_began_ten_years_ago_is_still_there() {
    assert_eq!(
        run(
            at(2016, 3, 2, 9, 0),
            "FREQ=DAILY",
            at(2026, 12, 20, 0, 0),
            at(2026, 12, 23, 0, 0)
        ),
        ["2026-12-20 09:00", "2026-12-21 09:00", "2026-12-22 09:00"]
    );
}

#[test]
fn a_daily_series_that_began_twenty_five_years_ago_is_still_there() {
    assert_eq!(
        run(
            at(2001, 1, 1, 9, 0),
            "FREQ=DAILY",
            at(2026, 12, 25, 0, 0),
            at(2026, 12, 26, 0, 0)
        ),
        ["2026-12-25 09:00"]
    );
}

#[test]
fn a_count_that_ended_long_ago_gives_nothing_now() {
    assert!(
        run(
            at(2001, 1, 1, 9, 0),
            "FREQ=DAILY;COUNT=10",
            at(2026, 12, 1, 0, 0),
            at(2026, 12, 31, 0, 0)
        )
        .is_empty()
    );
}

#[test]
fn a_rule_that_never_matches_stops_at_the_step_limit() {
    let Parsed::Rule(rule) = parse_rule("FREQ=YEARLY;BYMONTH=2;BYMONTHDAY=30") else {
        panic!("a rule this reader knows");
    };
    let mut work = Work { left: u64::MAX };
    let got = occurrences(
        at(2026, 1, 1, 9, 0),
        Some(&rule),
        at(2026, 1, 1, 0, 0),
        at(9999, 12, 31, 0, 0),
        &mut work,
    );
    assert_eq!(got.len(), 1, "only the first date");
    assert!(
        work.left > 0,
        "the reading stopped by its own limit, not the budget"
    );
}

#[test]
fn the_work_budget_stops_the_reading_without_a_panic() {
    let Parsed::Rule(rule) = parse_rule("FREQ=DAILY") else {
        panic!("a rule this reader knows");
    };
    let mut work = Work { left: 20 };
    let got = occurrences(
        at(2026, 1, 1, 9, 0),
        Some(&rule),
        at(2026, 1, 1, 0, 0),
        at(2030, 1, 1, 0, 0),
        &mut work,
    );
    assert!(got.len() < 20);
    assert_eq!(work.left, 0);
}

#[test]
fn an_occurrence_runs_to_the_last_second_of_the_year_9999_and_no_further() {
    let Parsed::Rule(rule) = parse_rule("FREQ=YEARLY") else {
        panic!("a rule this reader knows");
    };
    let mut work = Work { left: 1_000_000 };
    let got = occurrences(
        at(9998, 12, 31, 9, 0),
        Some(&rule),
        at(9998, 12, 31, 0, 0),
        at(9999, 12, 31, 23, 59),
        &mut work,
    );
    assert_eq!(got.len(), 2, "the first date and the one in 9999");
}

#[test]
fn a_daily_rule_that_began_in_2004_is_read_up_to_its_count_in_the_window() {
    // 8389 days from 2004-01-01 to 2026-12-20: more periods than one rule may have stepped
    // through before, and the count reaches the window.
    assert_eq!(
        run(
            at(2004, 1, 1, 9, 0),
            "FREQ=DAILY;COUNT=9000",
            at(2026, 12, 20, 0, 0),
            at(2026, 12, 22, 0, 0)
        ),
        ["2026-12-20 09:00", "2026-12-21 09:00"]
    );
}
