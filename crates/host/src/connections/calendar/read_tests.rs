//! Invented calendars only: made-up names, addresses and meetings. Times are seconds
//! of UTC from `at`; the PC's zone is a fake one, chosen by each test.

use super::{Meeting, next_meetings_with};
use crate::connections::calendar::civil::{DAY, civil_from_days, days_from_civil};
#[cfg(unix)]
use crate::local_time::{CLOCK_TEST, pc_offset};
use crate::local_time::{LocalFields, offset_from_fields};

/// Unix seconds (UTC) of a made-up date and time.
fn at(y: i64, m: i64, d: i64, h: i64, mi: i64) -> i64 {
    days_from_civil(y, m, d) * DAY + h * 3600 + mi * 60
}

/// `YYYY-MM-DD HH:MM` of UTC seconds.
fn utc(secs: i64) -> String {
    let (y, m, d) = civil_from_days(secs.div_euclid(DAY));
    let s = secs.rem_euclid(DAY);
    format!("{y:04}-{m:02}-{d:02} {:02}:{:02}", s / 3600, s % 3600 / 60)
}

/// The start and title of each meeting, in UTC.
fn lines(meetings: &[Meeting]) -> Vec<String> {
    meetings
        .iter()
        .map(|m| format!("{} {}", utc(m.start.unix_timestamp()), m.title))
        .collect()
}

/// The PC is at UTC+0 in these tests.
fn no_offset(_utc: i64) -> i32 {
    0
}

fn read(text: &str, now: i64, until: i64, max: usize) -> Vec<Meeting> {
    next_meetings_with(text.as_bytes(), now, until, max, &no_offset)
}

fn titles(text: &str, now: i64, until: i64) -> Vec<String> {
    lines(&read(text, now, until, 1000))
}

/// A calendar with the file's own zones of Berlin and New York.
const ZONES: &str = "BEGIN:VTIMEZONE\nTZID:Europe/Berlin\n\
BEGIN:DAYLIGHT\nDTSTART:19700329T020000\nTZOFFSETFROM:+0100\nTZOFFSETTO:+0200\n\
RRULE:FREQ=YEARLY;BYMONTH=3;BYDAY=-1SU\nEND:DAYLIGHT\n\
BEGIN:STANDARD\nDTSTART:19701025T030000\nTZOFFSETFROM:+0200\nTZOFFSETTO:+0100\n\
RRULE:FREQ=YEARLY;BYMONTH=10;BYDAY=-1SU\nEND:STANDARD\nEND:VTIMEZONE\n\
BEGIN:VTIMEZONE\nTZID:America/New_York\n\
BEGIN:DAYLIGHT\nDTSTART:19700308T020000\nTZOFFSETFROM:-0500\nTZOFFSETTO:-0400\n\
RRULE:FREQ=YEARLY;BYMONTH=3;BYDAY=2SU\nEND:DAYLIGHT\n\
BEGIN:STANDARD\nDTSTART:19701101T020000\nTZOFFSETFROM:-0400\nTZOFFSETTO:-0500\n\
RRULE:FREQ=YEARLY;BYMONTH=11;BYDAY=1SU\nEND:STANDARD\nEND:VTIMEZONE\n";

/// A whole calendar of the given events (each one a list of lines, joined by LF).
fn cal(events: &str) -> String {
    format!("BEGIN:VCALENDAR\nVERSION:2.0\n{ZONES}{events}END:VCALENDAR\n")
}

fn event(uid: &str, lines: &str) -> String {
    format!("BEGIN:VEVENT\nUID:{uid}\n{lines}\nEND:VEVENT\n")
}

#[test]
fn a_weekly_meeting_with_an_exception_and_a_moved_date() {
    let text = cal(&(event(
        "standup@calendar.example.test",
        "SUMMARY:Standup\nDTSTART;TZID=Europe/Berlin:20260302T090000\nDTEND;TZID=Europe/Berlin:20260302T093000\nRRULE:FREQ=WEEKLY;BYDAY=MO\nEXDATE;TZID=Europe/Berlin:20260309T090000",
    ) + &event(
        "standup@calendar.example.test",
        "SUMMARY:Moved standup\nRECURRENCE-ID;TZID=Europe/Berlin:20260316T090000\nDTSTART;TZID=Europe/Berlin:20260317T110000\nDTEND;TZID=Europe/Berlin:20260317T113000",
    )));
    assert_eq!(
        titles(&text, at(2026, 3, 2, 0, 0), at(2026, 3, 24, 0, 0)),
        [
            "2026-03-02 08:00 Standup",
            "2026-03-17 10:00 Moved standup",
            "2026-03-23 08:00 Standup"
        ]
    );
}

#[test]
fn the_last_friday_of_the_month() {
    let text = cal(&event(
        "close@calendar.example.test",
        "SUMMARY:Month close\nDTSTART:20260130T160000\nRRULE:FREQ=MONTHLY;BYDAY=-1FR",
    ));
    assert_eq!(
        titles(&text, at(2026, 1, 1, 0, 0), at(2026, 6, 1, 0, 0)),
        [
            "2026-01-30 16:00 Month close",
            "2026-02-27 16:00 Month close",
            "2026-03-27 16:00 Month close",
            "2026-04-24 16:00 Month close",
            "2026-05-29 16:00 Month close",
        ]
    );
}

#[test]
fn two_zones_in_one_file_each_keep_their_nine_oclock() {
    let text = cal(&(event(
        "berlin@calendar.example.test",
        "SUMMARY:Berlin desk\nDTSTART;TZID=Europe/Berlin:20260315T090000\nDTEND;TZID=Europe/Berlin:20260315T100000",
    ) + &event(
        "newyork@calendar.example.test",
        "SUMMARY:New York desk\nDTSTART;TZID=America/New_York:20260315T090000\nDTEND;TZID=America/New_York:20260315T100000",
    )));
    assert_eq!(
        titles(&text, at(2026, 3, 15, 0, 0), at(2026, 3, 16, 0, 0)),
        [
            "2026-03-15 08:00 Berlin desk",
            "2026-03-15 13:00 New York desk"
        ]
    );
}

#[test]
fn a_series_that_began_ten_years_ago_is_read_from_now() {
    let text = cal(&event(
        "daily@calendar.example.test",
        "SUMMARY:Review\nDTSTART:20160302T090000\nRRULE:FREQ=DAILY",
    ));
    assert_eq!(
        titles(&text, at(2026, 12, 20, 0, 0), at(2026, 12, 23, 0, 0)),
        [
            "2026-12-20 09:00 Review",
            "2026-12-21 09:00 Review",
            "2026-12-22 09:00 Review"
        ]
    );
}

#[test]
fn a_daily_series_that_began_twenty_five_years_ago_is_read_from_now() {
    let text = cal(&event(
        "old@calendar.example.test",
        "SUMMARY:Old daily\nDTSTART:20010101T090000\nRRULE:FREQ=DAILY",
    ));
    assert_eq!(
        titles(&text, at(2026, 12, 25, 0, 0), at(2026, 12, 26, 0, 0)),
        ["2026-12-25 09:00 Old daily"]
    );
}

#[test]
fn a_meeting_at_nine_stays_at_nine_over_the_spring_change_in_europe() {
    let text = cal(&event(
        "berlin-daily@calendar.example.test",
        "SUMMARY:Desk\nDTSTART;TZID=Europe/Berlin:20260327T090000\nDTEND;TZID=Europe/Berlin:20260327T100000\nRRULE:FREQ=DAILY;COUNT=4",
    ));
    assert_eq!(
        titles(&text, at(2026, 3, 27, 0, 0), at(2026, 4, 1, 0, 0)),
        [
            "2026-03-27 08:00 Desk",
            "2026-03-28 08:00 Desk",
            "2026-03-29 07:00 Desk",
            "2026-03-30 07:00 Desk",
        ]
    );
}

#[test]
fn a_meeting_at_nine_stays_at_nine_over_the_spring_change_in_america() {
    let text = cal(&event(
        "ny-daily@calendar.example.test",
        "SUMMARY:Desk\nDTSTART;TZID=America/New_York:20260307T090000\nRRULE:FREQ=DAILY;COUNT=3",
    ));
    assert_eq!(
        titles(&text, at(2026, 3, 7, 0, 0), at(2026, 3, 10, 0, 0)),
        [
            "2026-03-07 14:00 Desk",
            "2026-03-08 13:00 Desk",
            "2026-03-09 13:00 Desk"
        ]
    );
}

#[test]
fn cancelled_meetings_are_left_out() {
    let text = cal(&(event(
        "gone@calendar.example.test",
        "SUMMARY:Gone\nDTSTART:20260303T100000\nSTATUS:CANCELLED",
    ) + &event(
        "series-gone@calendar.example.test",
        "SUMMARY:Gone series\nDTSTART:20260303T110000\nRRULE:FREQ=DAILY;COUNT=3\nSTATUS:CANCELLED",
    ) + &event(
        "series@calendar.example.test",
        "SUMMARY:One day off\nDTSTART:20260303T120000\nRRULE:FREQ=DAILY;COUNT=3",
    ) + &event(
        "series@calendar.example.test",
        "SUMMARY:Cancelled one\nRECURRENCE-ID:20260304T120000\nDTSTART:20260304T150000\nSTATUS:CANCELLED",
    )));
    assert_eq!(
        titles(&text, at(2026, 3, 1, 0, 0), at(2026, 3, 10, 0, 0)),
        [
            "2026-03-03 12:00 One day off",
            "2026-03-05 12:00 One day off"
        ]
    );
}

#[test]
fn a_changed_date_of_a_cancelled_series_is_left_out_too() {
    let text = cal(&(event(
        "dropped@calendar.example.test",
        "SUMMARY:Dropped\nDTSTART:20260303T100000\nRRULE:FREQ=DAILY;COUNT=3\nSTATUS:CANCELLED",
    ) + &event(
        "dropped@calendar.example.test",
        "SUMMARY:Dropped moved\nRECURRENCE-ID:20260304T100000\nDTSTART:20260304T150000",
    )));
    assert!(titles(&text, at(2026, 3, 1, 0, 0), at(2026, 3, 10, 0, 0)).is_empty());
}

#[test]
fn transparent_meetings_are_left_out() {
    let text = cal(&(event(
        "free@calendar.example.test",
        "SUMMARY:Free time\nDTSTART:20260303T100000\nTRANSP:TRANSPARENT",
    ) + &event(
        "busy@calendar.example.test",
        "SUMMARY:Busy\nDTSTART:20260303T110000\nTRANSP:OPAQUE",
    )));
    assert_eq!(
        titles(&text, at(2026, 3, 1, 0, 0), at(2026, 3, 10, 0, 0)),
        ["2026-03-03 11:00 Busy"]
    );
}

#[test]
fn whole_day_meetings_are_left_out() {
    let text = cal(&(event(
        "holiday@calendar.example.test",
        "SUMMARY:Holiday\nDTSTART;VALUE=DATE:20260305\nDTEND;VALUE=DATE:20260306",
    ) + &event(
        "timed@calendar.example.test",
        "SUMMARY:Timed\nDTSTART:20260305T100000",
    )));
    assert_eq!(
        titles(&text, at(2026, 3, 1, 0, 0), at(2026, 3, 10, 0, 0)),
        ["2026-03-05 10:00 Timed"]
    );
}

#[test]
fn a_title_is_cleaned_and_kept_to_eighty_characters() {
    let long = "x".repeat(100);
    let text = cal(&(event(
        "a@calendar.example.test",
        "SUMMARY:Plan\\, review\\nnow\\; end\nDTSTART:20260303T100000",
    ) + &event(
        "b@calendar.example.test",
        &format!("SUMMARY:{long}\nDTSTART:20260303T110000"),
    ) + &event(
        "c@calendar.example.test",
        "SUMMARY:   \nDTSTART:20260303T120000",
    ) + &event("d@calendar.example.test", "DTSTART:20260303T130000")));
    let got = read(&text, at(2026, 3, 1, 0, 0), at(2026, 3, 10, 0, 0), 10);
    let titles: Vec<&str> = got.iter().map(|m| m.title.as_str()).collect();
    assert_eq!(titles[0], "Plan, reviewnow; end");
    assert_eq!(titles[1].chars().count(), 80);
    assert_eq!(titles[2], "Meeting");
    assert_eq!(titles[3], "Meeting");
}

#[test]
fn debug_leaves_the_title_out() {
    let text = cal(&event(
        "secret@calendar.example.test",
        "SUMMARY:Salary talk with Ms Example\nDTSTART:20260303T100000",
    ));
    let got = read(&text, at(2026, 3, 1, 0, 0), at(2026, 3, 10, 0, 0), 10);
    assert_eq!(got.len(), 1);
    assert!(!format!("{:?}", got[0]).contains("Salary"));
}

#[test]
fn the_end_comes_from_dtend_or_duration_or_is_the_start() {
    let text = cal(&(event(
        "end@calendar.example.test",
        "SUMMARY:A\nDTSTART:20260303T100000\nDTEND:20260303T103000",
    ) + &event(
        "dur@calendar.example.test",
        "SUMMARY:B\nDTSTART:20260303T110000\nDURATION:PT45M",
    ) + &event(
        "none@calendar.example.test",
        "SUMMARY:C\nDTSTART:20260303T120000",
    )));
    let got = read(&text, at(2026, 3, 1, 0, 0), at(2026, 3, 10, 0, 0), 10);
    let ends: Vec<i64> = got
        .iter()
        .map(|m| m.end.unix_timestamp() - m.start.unix_timestamp())
        .collect();
    assert_eq!(ends, [1800, 2700, 0]);
}

#[test]
fn the_window_starts_at_now_and_stops_before_until() {
    let text = cal(&(event(
        "edge-start@calendar.example.test",
        "SUMMARY:At now\nDTSTART:20260303T100000",
    ) + &event(
        "edge-end@calendar.example.test",
        "SUMMARY:At until\nDTSTART:20260303T120000",
    )));
    assert_eq!(
        titles(&text, at(2026, 3, 3, 10, 0), at(2026, 3, 3, 12, 0)),
        ["2026-03-03 10:00 At now"]
    );
}

#[test]
fn results_are_in_order_and_at_most_max() {
    let text = cal(&(event(
        "late@calendar.example.test",
        "SUMMARY:Late\nDTSTART:20260303T150000",
    ) + &event(
        "early@calendar.example.test",
        "SUMMARY:Early\nDTSTART:20260303T090000",
    ) + &event(
        "mid@calendar.example.test",
        "SUMMARY:Mid\nDTSTART:20260303T120000",
    )));
    let got = read(&text, at(2026, 3, 1, 0, 0), at(2026, 3, 10, 0, 0), 2);
    assert_eq!(
        lines(&got),
        ["2026-03-03 09:00 Early", "2026-03-03 12:00 Mid"]
    );
    assert!(read(&text, at(2026, 3, 1, 0, 0), at(2026, 3, 10, 0, 0), 0).is_empty());
}

#[test]
fn a_changed_single_date_replaces_its_own_and_only_its_own() {
    let text = cal(&(event(
        "series@calendar.example.test",
        "SUMMARY:Weekly\nDTSTART:20260302T100000\nRRULE:FREQ=WEEKLY;COUNT=3",
    ) + &event(
        "series@calendar.example.test",
        "SUMMARY:Weekly moved\nRECURRENCE-ID:20260309T100000\nDTSTART:20260310T140000",
    )));
    assert_eq!(
        titles(&text, at(2026, 3, 1, 0, 0), at(2026, 4, 1, 0, 0)),
        [
            "2026-03-02 10:00 Weekly",
            "2026-03-10 14:00 Weekly moved",
            "2026-03-16 10:00 Weekly"
        ]
    );
}

#[test]
fn recurrence_dates_and_exceptions_without_a_rule() {
    let text = cal(&event(
        "extra@calendar.example.test",
        "SUMMARY:Extra\nDTSTART:20260303T100000\nRDATE:20260305T100000,20260307T100000/20260307T110000\nEXDATE:20260307T100000",
    ));
    assert_eq!(
        titles(&text, at(2026, 3, 1, 0, 0), at(2026, 3, 10, 0, 0)),
        ["2026-03-03 10:00 Extra", "2026-03-05 10:00 Extra"]
    );
}

#[test]
fn a_rule_that_is_not_known_gives_only_the_first_date() {
    let text = cal(&event(
        "hourly@calendar.example.test",
        "SUMMARY:Hourly\nDTSTART:20260303T100000\nRRULE:FREQ=HOURLY;COUNT=5",
    ));
    assert_eq!(
        titles(&text, at(2026, 3, 1, 0, 0), at(2026, 3, 10, 0, 0)),
        ["2026-03-03 10:00 Hourly"]
    );
}

#[test]
fn until_ends_the_series() {
    let text = cal(&event(
        "until@calendar.example.test",
        "SUMMARY:Ends\nDTSTART:20260302T080000\nRRULE:FREQ=DAILY;UNTIL=20260304T080000Z",
    ));
    assert_eq!(
        titles(&text, at(2026, 3, 1, 0, 0), at(2026, 3, 10, 0, 0)),
        [
            "2026-03-02 08:00 Ends",
            "2026-03-03 08:00 Ends",
            "2026-03-04 08:00 Ends"
        ]
    );
}

#[test]
fn a_zone_the_file_does_not_hold_is_the_pc_zone() {
    let text = cal(&(event(
        "unknown@calendar.example.test",
        "SUMMARY:Elsewhere\nDTSTART;TZID=Mars/Olympus:20260303T090000",
    ) + &event(
        "floating@calendar.example.test",
        "SUMMARY:Floating\nDTSTART:20260303T090000",
    )));
    let two_hours = |_utc: i64| 7200;
    let got = next_meetings_with(
        text.as_bytes(),
        at(2026, 3, 1, 0, 0),
        at(2026, 3, 10, 0, 0),
        10,
        &two_hours,
    );
    assert_eq!(
        lines(&got),
        ["2026-03-03 07:00 Floating", "2026-03-03 07:00 Elsewhere"],
        "same start: by UID"
    );
}

#[test]
fn a_file_with_no_events_gives_nothing() {
    assert!(read("", 0, DAY, 10).is_empty());
    assert!(read(&cal(""), 0, DAY, 10).is_empty());
    assert!(read("BEGIN:VCALENDAR\r\nEND:VCALENDAR\r\n", 0, DAY, 10).is_empty());
}

#[test]
fn a_window_that_is_empty_or_backwards_gives_nothing() {
    let text = cal(&event(
        "x@calendar.example.test",
        "SUMMARY:X\nDTSTART:20260303T100000",
    ));
    assert!(read(&text, at(2026, 3, 3, 0, 0), at(2026, 3, 3, 0, 0), 10).is_empty());
    assert!(read(&text, at(2026, 3, 4, 0, 0), at(2026, 3, 3, 0, 0), 10).is_empty());
}

#[test]
fn a_rule_that_never_matches_gives_only_its_first_date() {
    let text = cal(&event(
        "never@calendar.example.test",
        "SUMMARY:Never\nDTSTART:20260303T100000\nRRULE:FREQ=YEARLY;BYMONTH=2;BYMONTHDAY=30",
    ));
    assert_eq!(
        titles(&text, at(2026, 3, 1, 0, 0), at(9999, 12, 31, 0, 0)),
        ["2026-03-03 10:00 Never"]
    );
}

#[test]
fn a_file_with_crlf_lines_and_folded_lines_reads_the_same() {
    let text = "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:folded@calendar.example.test\r\nSUMMARY:Team\r\n  sync\r\nDTSTART:20260303T100000Z\r\nDTEND:20260303T103000Z\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
    assert_eq!(
        titles(text, at(2026, 3, 1, 0, 0), at(2026, 3, 10, 0, 0)),
        ["2026-03-03 10:00 Team sync"]
    );
}

#[test]
fn an_alarm_inside_an_event_does_not_change_the_event() {
    let text = cal(&event(
        "alarm@calendar.example.test",
        "SUMMARY:With alarm\nDTSTART:20260303T100000\nBEGIN:VALARM\nSUMMARY:Alarm words\nTRIGGER:-PT10M\nACTION:DISPLAY\nEND:VALARM",
    ));
    assert_eq!(
        titles(&text, at(2026, 3, 1, 0, 0), at(2026, 3, 10, 0, 0)),
        ["2026-03-03 10:00 With alarm"]
    );
}

/// The local fields of a made-up moment with the given UTC offset, in seconds.
fn fields_at(utc: i64, offset: i64) -> LocalFields {
    let local = utc + offset;
    let (year, month, day) = civil_from_days(local.div_euclid(DAY));
    let secs = local.rem_euclid(DAY);
    LocalFields {
        year,
        month,
        day,
        hour: secs / 3600,
        minute: secs % 3600 / 60,
        second: secs % 60,
    }
}

#[test]
fn an_offset_of_five_and_a_half_hours_is_read_from_the_fields() {
    let utc = at(2026, 12, 27, 12, 0);
    assert_eq!(offset_from_fields(fields_at(utc, 19_800), utc), 19_800);
}

#[test]
fn a_negative_offset_across_midnight_and_the_turn_of_the_year_is_read() {
    // 03:00 UTC on 1 January is 19:00 on 31 December at UTC-8.
    let utc = at(2027, 1, 1, 3, 0);
    let local = LocalFields {
        year: 2026,
        month: 12,
        day: 31,
        hour: 19,
        minute: 0,
        second: 0,
    };
    assert_eq!(offset_from_fields(local, utc), -28_800);
    assert_eq!(offset_from_fields(fields_at(utc, -28_800), utc), -28_800);
}

#[test]
fn utc_itself_is_an_offset_of_zero() {
    let utc = at(2026, 6, 15, 8, 30);
    assert_eq!(offset_from_fields(fields_at(utc, 0), utc), 0);
}

#[test]
fn summer_time_is_one_hour_more_than_the_winter_offset() {
    let winter = at(2026, 1, 15, 10, 0);
    let summer = at(2026, 7, 15, 10, 0);
    let winter_offset = offset_from_fields(fields_at(winter, 3_600), winter);
    let summer_offset = offset_from_fields(fields_at(summer, 7_200), summer);
    assert_eq!(winter_offset, 3_600);
    assert_eq!(summer_offset, 7_200);
    assert_eq!(summer_offset - winter_offset, 3_600);
}

#[test]
fn a_moment_before_1970_is_read_without_a_panic() {
    // 1969-12-31 23:30 UTC is 00:30 on 1 January 1970 at UTC+1.
    let utc = -1_800;
    assert_eq!(offset_from_fields(fields_at(utc, 3_600), utc), 3_600);
}

#[test]
fn absurd_fields_and_moments_give_zero_and_no_panic() {
    let far = LocalFields {
        year: 9_000_000_000,
        month: 1,
        day: 1,
        hour: 0,
        minute: 0,
        second: 0,
    };
    assert_eq!(offset_from_fields(far, 0), 0);
    let bad_month = LocalFields { month: 13, ..far };
    assert_eq!(offset_from_fields(bad_month, 0), 0);
    let ok = LocalFields {
        year: 2026,
        month: 1,
        day: 1,
        hour: 0,
        minute: 0,
        second: 0,
    };
    assert_eq!(offset_from_fields(ok, i64::MIN), 0);
    assert_eq!(offset_from_fields(ok, i64::MAX), 0);
}

#[test]
fn the_pc_offset_agrees_with_the_runtime_on_this_machine() {
    let utc = at(2026, 7, 1, 12, 0);
    #[cfg(unix)]
    {
        let _lock = CLOCK_TEST.lock().unwrap_or_else(|e| e.into_inner());
        let time = utc as libc::time_t;
        // SAFETY: `localtime_r` writes into the zeroed `tm` of this test only.
        let gmtoff = unsafe {
            let mut tm: libc::tm = std::mem::zeroed();
            assert!(!libc::localtime_r(&time, &mut tm).is_null());
            tm.tm_gmtoff as i32
        };
        assert_eq!(pc_offset(utc), gmtoff);
    }
    #[cfg(not(unix))]
    {
        let _ = utc;
    }
}
