//! The reader of a file from outside: cut, doubled and mixed-up files, a fixed seed for
//! the made-up ones, and the limits (5 MB, 20000 events, the steps of one rule and the
//! work of a file). Invented calendars only.

use super::{MAX_BYTES, MAX_EVENTS, Meeting, next_meetings_with};
use crate::connections::calendar::civil::{DAY, days_from_civil};

fn at(y: i64, m: i64, d: i64, h: i64, mi: i64) -> i64 {
    days_from_civil(y, m, d) * DAY + h * 3600 + mi * 60
}

fn no_offset(_utc: i64) -> i32 {
    0
}

fn read(bytes: &[u8], now: i64, until: i64, max: usize) -> Vec<Meeting> {
    next_meetings_with(bytes, now, until, max, &no_offset)
}

/// A small xorshift generator with a fixed seed: the same made-up files every run.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

const POOL: &[&str] = &[
    "BEGIN:VEVENT",
    "END:VEVENT",
    "UID:u1@calendar.example.test",
    "UID:u2@calendar.example.test",
    "SUMMARY:Pool\\, title",
    "DTSTART:20260303T100000",
    "DTSTART;TZID=Europe/Berlin:20260303T100000",
    "DTSTART:20260303",
    "DTSTART;TZID=Nowhere/Nothing:20260303T100000Z",
    "DTEND:20260303T110000",
    "DURATION:PT1H",
    "DURATION:P2W",
    "DURATION:garbage",
    "RRULE:FREQ=WEEKLY;COUNT=5",
    "RRULE:FREQ=DAILY;BYDAY=1MO",
    "RRULE:FREQ=YEARLY;BYMONTH=99",
    "RRULE:garbage",
    "RRULE:FREQ=MONTHLY;BYDAY=-1FR;UNTIL=20260701",
    "RRULE:FREQ=MONTHLY;BYMONTHDAY=-31,31,1",
    "RRULE:FREQ=DAILY;COUNT=99999999",
    "RRULE:FREQ=DAILY;INTERVAL=100000",
    "EXDATE:20260310T100000",
    "RDATE:20260311T100000",
    "RECURRENCE-ID:20260305T100000",
    "STATUS:CANCELLED",
    "TRANSP:TRANSPARENT",
    "BEGIN:VTIMEZONE",
    "TZID:Europe/Berlin",
    "BEGIN:DAYLIGHT",
    "END:DAYLIGHT",
    "BEGIN:STANDARD",
    "DTSTART:19701025T030000",
    "TZOFFSETFROM:+0200",
    "TZOFFSETTO:+0100",
    "RRULE:FREQ=YEARLY;BYMONTH=10;BYDAY=-1SU",
    "END:STANDARD",
    "END:VTIMEZONE",
    "BEGIN:VALARM",
    "END:VALARM",
    "garbage line without a colon",
    "\u{e9}\u{1f600}:odd",
    "DTSTART:99991231T235959Z",
    "DTSTART:00000000T000000",
    "DTSTART:20260230T100000",
    "SUMMARY:yyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyy",
];

/// Each meeting is inside the window, in order, with a title of at most 80 characters.
fn check(meetings: &[Meeting], now: i64, until: i64, max: usize) {
    assert!(meetings.len() <= max);
    let mut last = i64::MIN;
    for m in meetings {
        let start = m.start.unix_timestamp();
        assert!(start >= now && start < until, "inside the window");
        assert!(start >= last, "in order");
        assert!(m.end.unix_timestamp() >= start, "no end before its start");
        assert!(!m.title.is_empty() && m.title.chars().count() <= 80);
        last = start;
    }
}

#[test]
fn a_cut_file_gives_what_is_right_in_it_and_never_panics() {
    let file = "BEGIN:VCALENDAR\nBEGIN:VTIMEZONE\nTZID:Europe/Berlin\nBEGIN:STANDARD\nDTSTART:19701025T030000\nTZOFFSETFROM:+0200\nTZOFFSETTO:+0100\nRRULE:FREQ=YEARLY;BYMONTH=10;BYDAY=-1SU\nEND:STANDARD\nEND:VTIMEZONE\n\
BEGIN:VEVENT\nUID:cut@calendar.example.test\nSUMMARY:Café talk\nDTSTART;TZID=Europe/Berlin:20260303T100000\nDTEND;TZID=Europe/Berlin:20260303T110000\nRRULE:FREQ=WEEKLY;COUNT=4\nEXDATE:20260310T100000\nEND:VEVENT\n\
BEGIN:VEVENT\nUID:cut@calendar.example.test\nRECURRENCE-ID:20260317T100000\nDTSTART:20260318T130000\nSUMMARY:Moved\nEND:VEVENT\nEND:VCALENDAR\n";
    let bytes = file.as_bytes();
    let (now, until) = (at(2026, 3, 1, 0, 0), at(2026, 4, 30, 0, 0));
    let whole = read(bytes, now, until, 100);
    assert_eq!(
        whole.len(),
        3,
        "two weekly dates (one excepted) and the moved one"
    );
    for cut in 0..=bytes.len() {
        let got = read(&bytes[..cut], now, until, 100);
        check(&got, now, until, 100);
    }
    let doubled = [bytes, bytes].concat();
    check(&read(&doubled, now, until, 100), now, until, 100);
}

#[test]
fn a_file_with_its_lines_mixed_up_gives_only_correct_meetings() {
    let mut rng = Rng(0x5EED_CAFE_F00D);
    let (now, until) = (at(2026, 1, 1, 0, 0), at(2027, 1, 1, 0, 0));
    for _ in 0..3000 {
        let count = 1 + rng.below(40);
        let mut lines: Vec<&str> = (0..count).map(|_| POOL[rng.below(POOL.len())]).collect();
        if rng.below(3) == 0 {
            let copy = lines.clone();
            lines.extend(copy);
        }
        let mut text = lines.join("\n");
        if rng.below(2) == 0 {
            text = text.replace('\n', "\r\n");
        }
        let mut bytes = text.into_bytes();
        if rng.below(4) == 0 && !bytes.is_empty() {
            let cut = rng.below(bytes.len());
            bytes.truncate(cut);
        }
        if rng.below(10) == 0 {
            let at_byte = rng.below(bytes.len() + 1);
            bytes.insert(at_byte, 0xff);
        }
        let max = 1 + rng.below(20);
        check(&read(&bytes, now, until, max), now, until, max);
    }
}

#[test]
fn the_extreme_years_and_counts_terminate() {
    let text = "BEGIN:VEVENT\nUID:far@calendar.example.test\nDTSTART:19000101T000000\nRRULE:FREQ=DAILY;COUNT=99999999999\nEND:VEVENT\n\
BEGIN:VEVENT\nUID:late@calendar.example.test\nDTSTART:99991231T235959Z\nRRULE:FREQ=YEARLY\nEND:VEVENT\n\
BEGIN:VEVENT\nUID:minute@calendar.example.test\nDTSTART:20260101T000000\nRRULE:FREQ=MINUTELY\nEND:VEVENT\n";
    let got = read(text.as_bytes(), at(2026, 1, 1, 0, 0), i64::MAX, 50);
    check(&got, at(2026, 1, 1, 0, 0), at(9999, 12, 31, 23, 59), 50);
    let late = read(text.as_bytes(), at(9999, 1, 1, 0, 0), i64::MAX, 50);
    check(&late, at(9999, 1, 1, 0, 0), at(9999, 12, 31, 23, 59), 50);
}

#[test]
fn a_duration_too_long_for_a_time_does_not_overflow() {
    let text = "BEGIN:VEVENT\nUID:long@calendar.example.test\nSUMMARY:Long\nDTSTART:20260303T100000\nDURATION:P15250284452471W\nEND:VEVENT\n\
BEGIN:VEVENT\nUID:longer@calendar.example.test\nSUMMARY:Longer\nDTSTART:20260303T100000\nRRULE:FREQ=DAILY;COUNT=2\nDURATION:P15250284452471W\nEND:VEVENT\n";
    let (now, until) = (at(2026, 3, 1, 0, 0), at(2026, 3, 10, 0, 0));
    let got = read(text.as_bytes(), now, until, 10);
    check(&got, now, until, 10);
}

#[test]
fn twenty_thousand_events_are_read_and_no_more() {
    let mut text = String::from("BEGIN:VCALENDAR\n");
    for i in 0..(MAX_EVENTS + 5) {
        text.push_str(&format!(
            "BEGIN:VEVENT\nUID:n{i}@calendar.example.test\nDTSTART:20260303T100000\nEND:VEVENT\n"
        ));
    }
    text.push_str("END:VCALENDAR\n");
    let got = read(
        text.as_bytes(),
        at(2026, 3, 1, 0, 0),
        at(2026, 3, 10, 0, 0),
        usize::MAX,
    );
    assert_eq!(got.len(), MAX_EVENTS);
}

#[test]
fn only_the_first_five_megabytes_are_read() {
    assert_eq!(MAX_BYTES, 5 * 1024 * 1024);
    let before = "BEGIN:VEVENT\nUID:first@calendar.example.test\nSUMMARY:First\nDTSTART:20260303T100000\nEND:VEVENT\n";
    // The padded event ends one byte before the limit, so it is read; the one after it is cut.
    let frame = "BEGIN:VEVENT\nUID:padding@calendar.example.test\nDESCRIPTION:\nDTSTART:20260303T110000\nEND:VEVENT\n";
    let padding = format!(
        "BEGIN:VEVENT\nUID:padding@calendar.example.test\nDESCRIPTION:{}\nDTSTART:20260303T110000\nEND:VEVENT\n",
        "x".repeat(MAX_BYTES - before.len() - frame.len() - 1)
    );
    let after = "BEGIN:VEVENT\nUID:after@calendar.example.test\nSUMMARY:After the limit\nDTSTART:20260303T120000\nEND:VEVENT\n";
    let text = format!("{before}{padding}{after}");
    let got = read(
        text.as_bytes(),
        at(2026, 3, 1, 0, 0),
        at(2026, 3, 10, 0, 0),
        10,
    );
    let titles: Vec<&str> = got.iter().map(|m| m.title.as_str()).collect();
    assert_eq!(
        titles,
        ["First", "Meeting"],
        "the padded event is read, the one after the limit is not"
    );
    assert_eq!(padding.len() + before.len(), MAX_BYTES - 1);
}

#[test]
fn many_series_share_one_work_budget_and_stop() {
    let mut text = String::new();
    for i in 0..20_000 {
        text.push_str(&format!("BEGIN:VEVENT\nUID:busy{i}@calendar.example.test\nSUMMARY:Busy {i}\nDTSTART:19000101T000000\nRRULE:FREQ=DAILY\nEND:VEVENT\n"));
    }
    let (now, until) = (at(2026, 1, 1, 0, 0), at(9999, 1, 1, 0, 0));
    let got = read(text.as_bytes(), now, until, 25);
    check(&got, now, until, 25);
    assert_eq!(got.len(), 25);
}

/// The timing of a 5 MB file with many series: run it in a release build with
/// `cargo test --release -p deck-host -- --ignored five_megabytes_in_under_a_second --nocapture`.
#[test]
#[ignore]
fn five_megabytes_in_under_a_second() {
    let mut rng = Rng(0xD15C_0DE5);
    let mut text = String::from("BEGIN:VCALENDAR\n");
    let mut size = 0;
    let mut events = 0;
    while size < MAX_BYTES && events < MAX_EVENTS {
        let rule = match rng.below(5) {
            0 => "RRULE:FREQ=DAILY",
            1 => "RRULE:FREQ=WEEKLY;BYDAY=MO,WE,FR",
            2 => "RRULE:FREQ=MONTHLY;BYDAY=-1FR",
            3 => "RRULE:FREQ=YEARLY;BYMONTH=3;BYDAY=2SU",
            _ => "RRULE:FREQ=DAILY;INTERVAL=3;UNTIL=20400101T000000Z",
        };
        let day = 1 + rng.below(28);
        let block = format!(
            "BEGIN:VEVENT\nUID:bulk{events}@calendar.example.test\nSUMMARY:Bulk {events}\nDTSTART;TZID=Europe/Berlin:2000{:02}{day:02}T090000\nDTEND:2000{:02}{day:02}T100000\n{rule}\nEXDATE:20260401T090000\nDESCRIPTION:{}\nEND:VEVENT\n",
            1 + rng.below(12),
            1 + rng.below(12),
            "z".repeat(rng.below(200))
        );
        size += block.len();
        events += 1;
        text.push_str(&block);
    }
    text.push_str("END:VCALENDAR\n");
    let (now, until) = (at(2026, 12, 26, 0, 0), at(2027, 12, 26, 0, 0));
    let started = std::time::Instant::now();
    let got = read(text.as_bytes(), now, until, 50);
    let took = started.elapsed();
    eprintln!(
        "{} bytes, {} events, {} meetings in {:?}",
        text.len(),
        events,
        got.len(),
        took
    );
    check(&got, now, until, 50);
    if !cfg!(debug_assertions) {
        assert!(took.as_secs_f64() < 1.0, "took {took:?}");
    }
}
