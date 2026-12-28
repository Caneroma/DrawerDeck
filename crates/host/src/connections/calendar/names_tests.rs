//! Meetings whose zone is named but not explained by the file: the table gives the zone.
//! Invented meetings only; the expected instants were worked out from the tz database.

use super::read_with;
use crate::connections::calendar::civil::{DAY, days_from_civil};
use crate::connections::calendar::zone::named;

/// Unix seconds (UTC) of a made-up date and time.
fn at(y: i64, m: i64, d: i64, h: i64, mi: i64) -> i64 {
    days_from_civil(y, m, d) * DAY + h * 3600 + mi * 60
}

/// A calendar of events with no VTIMEZONE block at all.
fn bare(events: &str) -> String {
    format!("BEGIN:VCALENDAR\nVERSION:2.0\n{events}END:VCALENDAR\n")
}

/// One event at `dt` (local wall time) in the zone `tz`, with extra lines (rules, ...).
fn meeting(uid: &str, tz: &str, dt: &str, extra: &str) -> String {
    format!(
        "BEGIN:VEVENT\nUID:{uid}@calendar.example.test\nSUMMARY:{uid}\nDTSTART;TZID={tz}:{dt}\n{extra}END:VEVENT\n"
    )
}

/// The start of each meeting in the window, in UTC seconds, with the PC's zone `pc`.
fn starts(text: &str, now: i64, until: i64, pc: &dyn Fn(i64) -> i32) -> Vec<i64> {
    read_with(text.as_bytes(), now, until, 1000, pc)
        .0
        .iter()
        .map(|m| m.start.unix_timestamp())
        .collect()
}

/// The reading's flag, with the PC's zone `pc`.
fn flagged(text: &str, now: i64, until: i64, pc: &dyn Fn(i64) -> i32) -> bool {
    read_with(text.as_bytes(), now, until, 1000, pc).1
}

fn berlin_pc(_utc: i64) -> i32 {
    3600
}

fn los_angeles_pc(_utc: i64) -> i32 {
    -8 * 3600
}

/// Meetings at nine in the named zones, with no VTIMEZONE: New York weekly over the spring
/// change (the clock goes forward on 8 March 2026), Kolkata (+5:30), Kathmandu (+5:45),
/// Sydney (+11, then +10), London (+0, then +1), Casablanca (+1, Ramadan at +0) and Berlin.
fn world() -> String {
    bare(
        &[
            meeting(
                "ny",
                "America/New_York",
                "20260302T090000",
                "RRULE:FREQ=WEEKLY;COUNT=3\n",
            ),
            meeting("kolkata", "Asia/Kolkata", "20260601T090000", ""),
            meeting("kathmandu", "Asia/Kathmandu", "20260601T090000", ""),
            meeting("sydney-march", "Australia/Sydney", "20260302T090000", ""),
            meeting("sydney-april", "Australia/Sydney", "20260410T090000", ""),
            meeting("london-march", "Europe/London", "20260327T090000", ""),
            meeting("london-april", "Europe/London", "20260403T090000", ""),
            meeting("casablanca-feb", "Africa/Casablanca", "20260202T090000", ""),
            meeting(
                "casablanca-ramadan",
                "Africa/Casablanca",
                "20260310T090000",
                "",
            ),
            meeting(
                "casablanca-april",
                "Africa/Casablanca",
                "20260401T090000",
                "",
            ),
            meeting("berlin-january", "Europe/Berlin", "20260115T090000", ""),
        ]
        .concat(),
    )
}

/// The same meetings, in UTC seconds, in order.
const WORLD_STARTS: [i64; 13] = [
    1_768_464_000, // Berlin, 15 January, 09:00 CET
    1_770_019_200, // Casablanca, 2 February, 09:00 +01
    1_772_402_400, // Sydney, 2 March, 09:00 AEDT
    1_772_460_000, // New York, 2 March, 09:00 EST
    1_773_061_200, // New York, 9 March, 09:00 EDT (the clock has gone forward)
    1_773_133_200, // Casablanca, 10 March, 09:00 +00 (Ramadan)
    1_773_666_000, // New York, 16 March, 09:00 EDT
    1_774_602_000, // London, 27 March, 09:00 GMT
    1_775_030_400, // Casablanca, 1 April, 09:00 +01
    1_775_203_200, // London, 3 April, 09:00 BST
    1_775_775_600, // Sydney, 10 April, 09:00 AEST
    1_780_283_700, // Kathmandu, 1 June, 09:00 +05:45
    1_780_284_600, // Kolkata, 1 June, 09:00 +05:30
];

#[test]
fn the_named_zones_give_their_own_times_seen_from_berlin_and_from_los_angeles() {
    let text = world();
    let (now, until) = (at(2026, 1, 1, 0, 0), at(2026, 7, 1, 0, 0));
    assert_eq!(starts(&text, now, until, &berlin_pc), WORLD_STARTS);
    assert_eq!(starts(&text, now, until, &los_angeles_pc), WORLD_STARTS);
    assert!(
        !flagged(&text, now, until, &berlin_pc),
        "every name is known"
    );
}

#[test]
fn a_meeting_near_midnight_is_on_its_own_day_in_each_pc_zone() {
    // 23:30 in New York on 10 March is 03:30 UTC on 11 March.
    let text = bare(&meeting("late", "America/New_York", "20260310T233000", ""));
    let (now, until) = (at(2026, 3, 1, 0, 0), at(2026, 3, 20, 0, 0));
    let start = starts(&text, now, until, &berlin_pc);
    assert_eq!(start, [1_773_199_800]);
    let day = |offset: i64| (start[0] + offset).div_euclid(DAY);
    // In Berlin (+1) it is 04:30 on 11 March; in Los Angeles (-7) it is 20:30 on 10 March.
    assert_eq!(day(3600), days_from_civil(2026, 3, 11));
    assert_eq!(day(-7 * 3600), days_from_civil(2026, 3, 10));
}

#[test]
fn a_weekly_meeting_keeps_its_nine_oclock_over_the_clock_change() {
    let text = bare(&meeting(
        "weekly",
        "America/New_York",
        "20260302T090000",
        "RRULE:FREQ=WEEKLY;COUNT=2\n",
    ));
    let (now, until) = (at(2026, 3, 1, 0, 0), at(2026, 3, 20, 0, 0));
    assert_eq!(
        starts(&text, now, until, &berlin_pc),
        [1_772_460_000, 1_773_061_200]
    );
}

#[test]
fn a_name_with_a_prefix_case_or_a_windows_name_is_found_in_the_table() {
    assert_eq!(named("Europe/Berlin"), named("EUROPE/berlin"));
    assert_eq!(
        named("Europe/Berlin"),
        named("/freeassociation.sourceforge.net/Europe/Berlin")
    );
    assert_eq!(named("W. Europe Standard Time"), named("Europe/Berlin"));
    assert_eq!(named("Eastern Standard Time"), named("America/New_York"));
    assert_eq!(named("India Standard Time"), named("Asia/Kolkata"));
    assert!(named("Mars/Olympus").is_none());
    assert!(
        named("../../etc/passwd").is_none(),
        "a name is a look-up, never a path"
    );
    assert!(
        named(&"A".repeat(300)).is_none(),
        "a very long name is nobody's"
    );
}

#[test]
fn a_name_with_its_own_vtimezone_is_read_from_the_file() {
    // The file's own rules (a fixed +02:00 for a zone the table does not know) win, and the
    // meeting is then not counted as an unknown zone.
    let zone = "BEGIN:VTIMEZONE\nTZID:Mars/Olympus\nBEGIN:STANDARD\nDTSTART:19700101T000000\n\
TZOFFSETFROM:+0200\nTZOFFSETTO:+0200\nEND:STANDARD\nEND:VTIMEZONE\n";
    let text = bare(&format!(
        "{zone}{}",
        meeting("olympus", "Mars/Olympus", "20260303T090000", "")
    ));
    let (now, until) = (at(2026, 3, 1, 0, 0), at(2026, 3, 10, 0, 0));
    assert_eq!(
        starts(&text, now, until, &los_angeles_pc),
        [at(2026, 3, 3, 7, 0)]
    );
    assert!(!flagged(&text, now, until, &los_angeles_pc));
}

#[test]
fn an_unknown_name_counts_as_the_pc_zone_and_is_flagged() {
    let text = bare(&meeting("elsewhere", "Mars/Olympus", "20260303T090000", ""));
    let (now, until) = (at(2026, 3, 1, 0, 0), at(2026, 3, 10, 0, 0));
    // The PC is at +2: the meeting is at 07:00 UTC, as the PC's zone gives.
    let pc_plus_two = |_utc: i64| 7200;
    assert_eq!(
        starts(&text, now, until, &pc_plus_two),
        [at(2026, 3, 3, 7, 0)]
    );
    assert!(flagged(&text, now, until, &pc_plus_two));
}

#[test]
fn an_unknown_name_outside_the_days_read_is_not_flagged() {
    let text = bare(&meeting("later", "Mars/Olympus", "20260903T090000", ""));
    let (now, until) = (at(2026, 3, 1, 0, 0), at(2026, 3, 10, 0, 0));
    assert!(!flagged(&text, now, until, &berlin_pc));
}

#[test]
fn an_unknown_name_is_one_flag_and_the_known_ones_are_not() {
    let text = bare(&format!(
        "{}{}",
        meeting("known", "America/New_York", "20260303T090000", ""),
        meeting("unknown", "../../etc/passwd", "20260303T090000", "")
    ));
    let (now, until) = (at(2026, 3, 1, 0, 0), at(2026, 3, 10, 0, 0));
    assert!(flagged(&text, now, until, &berlin_pc));
    let text = bare(&meeting("known", "America/New_York", "20260303T090000", ""));
    assert!(!flagged(&text, now, until, &berlin_pc));
}

#[test]
fn many_names_and_very_long_names_stop_at_the_limit_without_a_panic() {
    let mut events = String::new();
    for i in 0..200 {
        events += &meeting(
            &format!("n{i}"),
            &format!("Nowhere/Zone{i}"),
            "20260303T090000",
            "",
        );
    }
    events += &meeting("long", &"L".repeat(5000), "20260303T090000", "");
    let text = bare(&events);
    let (now, until) = (at(2026, 3, 1, 0, 0), at(2026, 3, 10, 0, 0));
    let found = read_with(text.as_bytes(), now, until, 1000, &berlin_pc).0;
    assert_eq!(found.len(), 201);
    assert!(flagged(&text, now, until, &berlin_pc));
}

#[test]
fn the_table_reads_and_every_name_points_to_a_list_it_holds() {
    let text = include_str!("zones.txt");
    let mut lines = text.lines();
    assert!(
        lines
            .next()
            .is_some_and(|first| first.starts_with("# tzdata "))
    );
    let lists: Vec<&str> = text
        .lines()
        .filter_map(|line| line.strip_prefix("L ")?.split_once(' ').map(|(id, _)| id))
        .collect();
    let mut names = 0;
    for line in text.lines().filter_map(|line| line.strip_prefix("N ")) {
        let (name, list) = line.rsplit_once(' ').expect("a name and its list");
        assert_eq!(name, name.to_ascii_lowercase(), "names are lower case");
        assert!(
            lists.contains(&list),
            "{name} points to a list the table holds"
        );
        names += 1;
    }
    assert!(names > 600, "the names of the tz database are there");
    assert!(text.len() < 150 * 1024);
}
