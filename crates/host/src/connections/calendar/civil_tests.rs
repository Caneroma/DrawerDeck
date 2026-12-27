use super::{
    DAY, Kind, civil_from_days, days_from_civil, days_in_month, is_leap, parse_offset, parse_stamp,
    weekday,
};

#[test]
fn days_count_from_the_first_of_january_1970() {
    assert_eq!(days_from_civil(1970, 1, 1), 0);
    assert_eq!(days_from_civil(1970, 1, 2), 1);
    assert_eq!(days_from_civil(1969, 12, 31), -1);
    assert_eq!(days_from_civil(2026, 12, 26), 20_813);
}

#[test]
fn civil_and_day_numbers_go_back_and_forth_over_two_centuries() {
    let mut day = days_from_civil(1900, 1, 1);
    while day < days_from_civil(2100, 1, 1) {
        let (y, m, d) = civil_from_days(day);
        assert_eq!(days_from_civil(y, m, d), day);
        day += 1;
    }
}

#[test]
fn weekdays_count_from_monday() {
    assert_eq!(weekday(0), 3, "1970-01-01 was a Thursday");
    assert_eq!(weekday(days_from_civil(2026, 12, 26)), 5, "a Saturday");
    assert_eq!(weekday(days_from_civil(2026, 3, 29)), 6, "a Sunday");
    assert_eq!(weekday(-1), 2);
}

#[test]
fn leap_years_and_month_lengths() {
    assert!(is_leap(2000));
    assert!(is_leap(2028));
    assert!(!is_leap(1900));
    assert!(!is_leap(2100));
    assert_eq!(days_in_month(2028, 2), 29);
    assert_eq!(days_in_month(2026, 2), 28);
    assert_eq!(days_in_month(2026, 4), 30);
    assert_eq!(days_in_month(2026, 12), 31);
}

#[test]
fn a_date_time_is_read_as_its_wall_clock_seconds() {
    let (secs, kind) = parse_stamp("20260329T020000").unwrap();
    assert_eq!(kind, Kind::Floating);
    assert_eq!(secs, days_from_civil(2026, 3, 29) * DAY + 2 * 3600);
}

#[test]
fn a_date_is_midnight_and_a_z_makes_it_utc() {
    let (secs, kind) = parse_stamp("20260315").unwrap();
    assert_eq!(
        (secs, kind),
        (days_from_civil(2026, 3, 15) * DAY, Kind::Date)
    );
    let (secs, kind) = parse_stamp("20260315T093000Z").unwrap();
    assert_eq!(kind, Kind::Utc);
    assert_eq!(
        secs,
        days_from_civil(2026, 3, 15) * DAY + 9 * 3600 + 30 * 60
    );
}

#[test]
fn values_that_are_not_real_dates_are_refused() {
    for bad in [
        "",
        "2026-03-29",
        "2026032",
        "20261301T000000",
        "20260230",
        "20260229",
        "20260329T250000",
        "20260329T236000",
        "20260329T235960",
        "20260329T0200",
        "00000101",
        "20260329Tabcdef",
    ] {
        assert_eq!(parse_stamp(bad), None, "{bad:?} is refused");
    }
    assert!(
        parse_stamp("99991231T235959Z").is_some(),
        "the last second of year 9999 is kept"
    );
}

#[test]
fn leap_day_is_read_in_a_leap_year() {
    assert!(parse_stamp("20280229").is_some());
}

#[test]
fn offsets_are_read_with_hours_minutes_and_seconds() {
    assert_eq!(parse_offset("+0100"), Some(3600));
    assert_eq!(parse_offset("-0500"), Some(-18_000));
    assert_eq!(parse_offset("+013045"), Some(3600 + 1800 + 45));
    assert_eq!(parse_offset("0100"), None);
    assert_eq!(parse_offset("+01"), None);
    assert_eq!(parse_offset("+0160"), None);
}
