use super::Zone;
use crate::connections::calendar::civil::{DAY, days_from_civil};
use crate::connections::calendar::lines;

const BERLIN: &str = "BEGIN:VTIMEZONE\r\nTZID:Europe/Berlin\r\n\
BEGIN:DAYLIGHT\r\nDTSTART:19700329T020000\r\nTZOFFSETFROM:+0100\r\nTZOFFSETTO:+0200\r\n\
RRULE:FREQ=YEARLY;BYMONTH=3;BYDAY=-1SU\r\nEND:DAYLIGHT\r\n\
BEGIN:STANDARD\r\nDTSTART:19701025T030000\r\nTZOFFSETFROM:+0200\r\nTZOFFSETTO:+0100\r\n\
RRULE:FREQ=YEARLY;BYMONTH=10;BYDAY=-1SU\r\nEND:STANDARD\r\nEND:VTIMEZONE\r\n";

const NEW_YORK: &str = "BEGIN:VTIMEZONE\r\nTZID:America/New_York\r\n\
BEGIN:DAYLIGHT\r\nDTSTART:19700308T020000\r\nTZOFFSETFROM:-0500\r\nTZOFFSETTO:-0400\r\n\
RRULE:FREQ=YEARLY;BYMONTH=3;BYDAY=2SU\r\nEND:DAYLIGHT\r\n\
BEGIN:STANDARD\r\nDTSTART:19701101T020000\r\nTZOFFSETFROM:-0400\r\nTZOFFSETTO:-0500\r\n\
RRULE:FREQ=YEARLY;BYMONTH=11;BYDAY=1SU\r\nEND:STANDARD\r\nEND:VTIMEZONE\r\n";

/// A zone the PC has, for the tests: UTC+1, and UTC+2 from 2026-03-29 01:00 UTC on.
fn pc(utc: i64) -> i32 {
    if utc >= at(2026, 3, 29, 1, 0) {
        7200
    } else {
        3600
    }
}

fn at(y: i64, m: i64, d: i64, h: i64, mi: i64) -> i64 {
    days_from_civil(y, m, d) * DAY + h * 3600 + mi * 60
}

fn zone_of(text: &str) -> Zone {
    Zone::from_vtimezone(&lines::parse(text.as_bytes())).expect("a zone with rules")
}

#[test]
fn utc_has_no_offset() {
    assert_eq!(Zone::Utc.offset_at(at(2026, 7, 1, 12, 0), &pc), 0);
    assert_eq!(
        Zone::Utc.to_utc(at(2026, 7, 1, 12, 0), &pc),
        at(2026, 7, 1, 12, 0)
    );
}

#[test]
fn the_file_says_when_berlin_changes() {
    let berlin = zone_of(BERLIN);
    assert_eq!(berlin.offset_at(at(2026, 3, 29, 0, 59), &pc), 3600);
    assert_eq!(berlin.offset_at(at(2026, 3, 29, 1, 0), &pc), 7200);
    assert_eq!(berlin.offset_at(at(2026, 10, 25, 0, 59), &pc), 7200);
    assert_eq!(berlin.offset_at(at(2026, 10, 25, 1, 0), &pc), 3600);
}

#[test]
fn a_meeting_at_nine_is_at_nine_on_both_sides_of_the_change() {
    let berlin = zone_of(BERLIN);
    assert_eq!(
        berlin.to_utc(at(2026, 3, 20, 9, 0), &pc),
        at(2026, 3, 20, 8, 0)
    );
    assert_eq!(
        berlin.to_utc(at(2026, 4, 20, 9, 0), &pc),
        at(2026, 4, 20, 7, 0)
    );
    assert_eq!(
        berlin.to_utc(at(2026, 12, 20, 9, 0), &pc),
        at(2026, 12, 20, 8, 0)
    );
}

#[test]
fn the_hour_that_is_missing_in_spring_is_moved_forward_by_the_gap() {
    let berlin = zone_of(BERLIN);
    // 02:30 does not exist on 2026-03-29 in Berlin: it is 03:30 CEST.
    assert_eq!(
        berlin.to_utc(at(2026, 3, 29, 2, 30), &pc),
        at(2026, 3, 29, 1, 30)
    );
    // The change itself, 02:00 wall, is the same as 03:00 CEST.
    assert_eq!(
        berlin.to_utc(at(2026, 3, 29, 2, 0), &pc),
        at(2026, 3, 29, 1, 0)
    );
}

#[test]
fn the_hour_that_is_twice_in_autumn_takes_the_earlier_time() {
    let berlin = zone_of(BERLIN);
    // 02:30 on 2026-10-25 happens twice; the first one is CEST.
    assert_eq!(
        berlin.to_utc(at(2026, 10, 25, 2, 30), &pc),
        at(2026, 10, 25, 0, 30)
    );
    assert_eq!(
        berlin.to_utc(at(2026, 10, 25, 2, 0), &pc),
        at(2026, 10, 25, 0, 0)
    );
    // 03:00 happens once, as CET.
    assert_eq!(
        berlin.to_utc(at(2026, 10, 25, 3, 0), &pc),
        at(2026, 10, 25, 2, 0)
    );
}

#[test]
fn new_york_changes_on_its_own_days() {
    let ny = zone_of(NEW_YORK);
    // 2026-03-08 02:00 EST jumps to 03:00 EDT: 02:30 does not exist.
    assert_eq!(ny.offset_at(at(2026, 3, 8, 6, 59), &pc), -18_000);
    assert_eq!(ny.offset_at(at(2026, 3, 8, 7, 0), &pc), -14_400);
    assert_eq!(ny.to_utc(at(2026, 3, 8, 2, 30), &pc), at(2026, 3, 8, 7, 30));
    // 2026-11-01 02:00 EDT falls back to 01:00 EST: 01:30 happens twice; the first is EDT.
    assert_eq!(
        ny.to_utc(at(2026, 11, 1, 1, 30), &pc),
        at(2026, 11, 1, 5, 30)
    );
    assert_eq!(ny.to_utc(at(2026, 7, 1, 12, 0), &pc), at(2026, 7, 1, 16, 0));
    assert_eq!(
        ny.to_utc(at(2026, 12, 1, 12, 0), &pc),
        at(2026, 12, 1, 17, 0)
    );
}

#[test]
fn berlin_and_new_york_differ_in_the_same_week() {
    let berlin = zone_of(BERLIN);
    let ny = zone_of(NEW_YORK);
    // 2026-03-15: New York has changed (EDT, UTC-4), Berlin has not yet (CET, UTC+1).
    assert_eq!(
        berlin.to_utc(at(2026, 3, 15, 9, 0), &pc),
        at(2026, 3, 15, 8, 0)
    );
    assert_eq!(
        ny.to_utc(at(2026, 3, 15, 9, 0), &pc),
        at(2026, 3, 15, 13, 0)
    );
}

#[test]
fn a_zone_with_no_rules_is_not_a_zone() {
    let props = lines::parse(b"BEGIN:VTIMEZONE\r\nTZID:Nowhere/Nothing\r\nEND:VTIMEZONE\r\n");
    assert!(Zone::from_vtimezone(&props).is_none());
}

#[test]
fn the_pc_zone_is_asked_for_each_instant() {
    let local = Zone::Local;
    assert_eq!(local.offset_at(at(2026, 3, 29, 0, 59), &pc), 3600);
    assert_eq!(local.offset_at(at(2026, 3, 29, 1, 0), &pc), 7200);
    // A floating time in the PC's zone: 12:00 on the day it changes is 10:00 UTC.
    assert_eq!(
        local.to_utc(at(2026, 3, 29, 12, 0), &pc),
        at(2026, 3, 29, 10, 0)
    );
}

#[test]
fn before_the_first_change_of_the_file_the_first_offset_is_used() {
    let berlin = zone_of(BERLIN);
    assert_eq!(berlin.offset_at(at(1800, 7, 1, 0, 0), &pc), 3600);
    // Years of the file's rules: summer 1985 is in summer time.
    assert_eq!(berlin.offset_at(at(1985, 7, 1, 12, 0), &pc), 7200);
}

#[test]
fn far_years_never_panic() {
    let berlin = zone_of(BERLIN);
    for year in [1, 1500, 2150, 9999] {
        let _ = berlin.offset_at(at(year, 6, 1, 0, 0), &pc);
        let _ = berlin.to_utc(at(year, 3, 29, 2, 30), &pc);
    }
}
