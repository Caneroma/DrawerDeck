//! The calendar of this PC against a server on 127.0.0.1 with invented meetings: connect,
//! read, the alerts it gives, a failed read that keeps the meetings, and disconnect, which
//! deletes the address. The address is never in any answer or sentence.

use std::sync::Arc;
use std::time::{Duration, Instant};

use super::{Calendar, EVERY, NextMeeting, settings_of};
use crate::alerts::book::Change;
use crate::connections::Connection;
use crate::connections::calendar::alerts::Settings;
use crate::connections::calendar::state::{Status, UNKNOWN_ZONE};
use crate::connections::calendar::test_server::{canned, delayed, serve};

const MIN: u64 = 60_000;
/// 2026-12-26 10:00:00 UTC, in milliseconds (checked with `date -u -d "2026-12-26 10:00" +%s`).
const NOW: u64 = 1_798_279_200_000;
const SECRET: &str = "secret-token-7f3a";

/// A calendar in UTC with one meeting five minutes from `start` and one already over.
fn calendar_text(start_ms: u64) -> String {
    calendar_titled(start_ms, "Team call")
}

/// The same calendar with the title of the first meeting given.
fn calendar_titled(start_ms: u64, title: &str) -> String {
    let stamp = |ms: u64| {
        let secs = (ms / 1000) as i64;
        let (y, m, d) =
            crate::connections::calendar::civil::civil_from_days(secs.div_euclid(86_400));
        let s = secs.rem_euclid(86_400);
        format!(
            "{y:04}{m:02}{d:02}T{:02}{:02}{:02}Z",
            s / 3600,
            s % 3600 / 60,
            s % 60
        )
    };
    format!(
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:call@calendar.example.test\r\nSUMMARY:{}\r\nDTSTART:{}\r\nDTEND:{}\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:over@calendar.example.test\r\nSUMMARY:Over\r\nDTSTART:{}\r\nDTEND:{}\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n",
        title,
        stamp(start_ms),
        stamp(start_ms + 30 * MIN),
        stamp(start_ms - 3 * 60 * MIN),
        stamp(start_ms - 2 * 60 * MIN),
    )
}

fn settings() -> Settings {
    Settings {
        lead_min: 10,
        titles: true,
    }
}

#[tokio::test]
async fn connect_read_alert_and_disconnect_delete_the_address() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir
        .path()
        .join(crate::connections::calendar::address::FILE_NAME);
    let calendar = Calendar::for_tests(Some(path.clone()));
    assert_eq!(calendar.status(), Status::NoAddress);
    assert_eq!(
        calendar.sentence(),
        "No address yet. Paste the secret address of your calendar."
    );

    let start = NOW + 5 * MIN;
    let (addr, _) = serve(vec![canned("200 OK", "", calendar_text(start).as_bytes())]).await;
    calendar
        .connect(&format!("http://{addr}/ical/{SECRET}/basic.ics"))
        .expect("a loopback address in tests");
    assert!(path.exists(), "the address is kept in its own file");
    assert_eq!(calendar.status(), Status::Waiting);
    assert!(
        calendar.read_due(false),
        "a read is due at once, even with nobody watching"
    );

    calendar.fetch_now(NOW).await;
    assert_eq!(calendar.status(), Status::Connected { next: 1 });
    assert!(!calendar.read_due(false), "not again for ten minutes");
    assert_eq!(
        calendar.next(NOW),
        vec![NextMeeting {
            start_ms: start,
            title: "Team call".into()
        }]
    );

    let changes = calendar.changes(NOW, settings());
    assert_eq!(
        changes,
        vec![Change::Soon {
            key: format!("calendar:call@calendar.example.test:{start}"),
            name: "Team call".into(),
            at_ms: start,
            new: true,
        }]
    );

    let settled = calendar.disconnect();
    assert_eq!(
        settled,
        vec![Change::Settle {
            key: format!("calendar:call@calendar.example.test:{start}")
        }]
    );
    assert!(!path.exists(), "disconnect deletes the file");
    assert_eq!(calendar.status(), Status::NoAddress);
    assert!(calendar.next(NOW).is_empty());
}

#[tokio::test]
async fn a_failed_read_keeps_the_last_meetings_and_says_why() {
    let start = NOW + 5 * MIN;
    let (addr, _) = serve(vec![
        canned("200 OK", "", calendar_text(start).as_bytes()),
        canned("404 Not Found", "", b""),
    ])
    .await;
    let calendar = Calendar::for_tests(None);
    calendar
        .connect(&format!("http://{addr}/ical/{SECRET}/basic.ics"))
        .expect("accepted");
    calendar.fetch_now(NOW).await;
    calendar.fetch_now(NOW + 10 * MIN).await;
    assert_eq!(calendar.status(), Status::WrongAddress);
    assert_eq!(calendar.next(NOW).len(), 1, "the last meetings stay");
    assert!(
        calendar
            .sentence()
            .starts_with("This address does not open a calendar")
    );
}

#[tokio::test]
async fn nothing_that_is_shown_or_said_holds_the_address() {
    let (addr, _) = serve(vec![canned("404 Not Found", "", b"")]).await;
    let calendar = Calendar::for_tests(None);
    let refused = calendar
        .connect(&format!("http://example.test/{SECRET}/basic.ics"))
        .unwrap_err();
    assert!(!refused.contains(SECRET));
    calendar
        .connect(&format!("http://{addr}/ical/{SECRET}/basic.ics"))
        .expect("accepted");
    calendar.fetch_now(NOW).await;
    let shown = format!(
        "{:?} {} {:?}",
        calendar.next(NOW),
        calendar.sentence(),
        calendar.status()
    );
    assert!(!shown.contains(SECRET), "{shown}");
}

#[test]
fn the_settings_come_from_the_connection() {
    assert_eq!(
        settings_of(&Connection::default()),
        Settings {
            lead_min: 10,
            titles: true
        }
    );
    let thirty = Connection {
        lead: Some(30),
        ..Connection::default()
    };
    assert_eq!(settings_of(&thirty).lead_min, 30);
    let odd = Connection {
        lead: Some(7),
        ..Connection::default()
    };
    assert_eq!(
        settings_of(&odd).lead_min,
        10,
        "only 5, 10 and 30 are taken"
    );
    let busy = Connection {
        choices: [("titles".to_string(), false)].into_iter().collect(),
        ..Connection::default()
    };
    assert!(!settings_of(&busy).titles);
}

/// A port on 127.0.0.1 that nothing listens on: a read to it fails at once, with no internet.
fn closed_port() -> u16 {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("a loopback port");
    let port = listener.local_addr().expect("the address").port();
    drop(listener);
    port
}

/// Waits until the read under way is over (up to five seconds).
async fn settle(calendar: &Calendar) {
    for _ in 0..500 {
        if !calendar.reading() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("the read did not end");
}

fn titles(calendar: &Calendar, now: u64) -> Vec<String> {
    calendar
        .next(now)
        .into_iter()
        .map(|meeting| meeting.title)
        .collect()
}

#[tokio::test]
async fn connect_starts_one_read_at_once_and_nobody_has_to_watch() {
    let start = NOW + 5 * MIN;
    let (addr, heads) = serve(vec![canned("200 OK", "", calendar_text(start).as_bytes())]).await;
    let calendar = Arc::new(Calendar::for_tests(None));
    calendar
        .connect(&format!("http://{addr}/ical/{SECRET}/basic.ics"))
        .expect("accepted");
    calendar.start_read(NOW);
    settle(&calendar).await;
    assert_eq!(calendar.status(), Status::Connected { next: 1 });
    assert_eq!(heads.lock().unwrap().len(), 1, "exactly one read");
    assert!(
        !calendar.read_due_at(false, Instant::now()),
        "a read that worked is not repeated while nobody watches"
    );
}

#[tokio::test]
async fn no_internet_is_tried_again_every_ten_minutes_even_when_nobody_watches() {
    let calendar = Arc::new(Calendar::for_tests(None));
    calendar
        .connect(&format!(
            "http://127.0.0.1:{}/ical/{SECRET}/basic.ics",
            closed_port()
        ))
        .expect("accepted");
    calendar.start_read(NOW);
    settle(&calendar).await;
    assert!(
        calendar
            .sentence()
            .starts_with("No internet now. DrawerDeck tries again in 10 minutes")
    );
    let now = Instant::now();
    assert!(!calendar.read_due_at(false, now + EVERY - Duration::from_secs(5)));
    assert!(calendar.read_due_at(false, now + EVERY + Duration::from_secs(1)));
}

#[tokio::test]
async fn a_wrong_address_is_not_read_again_by_itself_when_nobody_watches() {
    let (addr, _) = serve(vec![canned("404 Not Found", "", b"")]).await;
    let calendar = Arc::new(Calendar::for_tests(None));
    calendar
        .connect(&format!("http://{addr}/ical/{SECRET}/basic.ics"))
        .expect("accepted");
    calendar.start_read(NOW);
    settle(&calendar).await;
    assert_eq!(calendar.status(), Status::WrongAddress);
    let later = Instant::now() + EVERY + Duration::from_secs(1);
    assert!(
        !calendar.read_due_at(false, later),
        "nobody watches: no read"
    );
    assert!(
        calendar.read_due_at(true, later),
        "a device watches: the read comes back"
    );
}

#[tokio::test]
async fn an_answer_for_an_old_address_is_thrown_away() {
    let old = delayed(
        canned(
            "200 OK",
            "",
            calendar_titled(NOW + 5 * MIN, "Old call").as_bytes(),
        ),
        Duration::from_millis(300),
    );
    let (old_addr, _) = serve(vec![old]).await;
    let (new_addr, _) = serve(vec![canned(
        "200 OK",
        "",
        calendar_titled(NOW + 5 * MIN, "New call").as_bytes(),
    )])
    .await;
    let calendar = Arc::new(Calendar::for_tests(None));
    calendar
        .connect(&format!("http://{old_addr}/ical/{SECRET}/basic.ics"))
        .expect("accepted");
    calendar.start_read(NOW);
    calendar
        .connect(&format!("http://{new_addr}/ical/{SECRET}/basic.ics"))
        .expect("accepted");
    calendar.start_read(NOW);
    settle(&calendar).await;
    tokio::time::sleep(Duration::from_millis(600)).await;
    assert_eq!(calendar.status(), Status::Connected { next: 1 });
    assert_eq!(titles(&calendar, NOW), ["New call"]);
}

#[tokio::test]
async fn a_disconnect_during_a_read_leaves_nothing_behind() {
    let slow = delayed(
        canned("200 OK", "", calendar_text(NOW + 5 * MIN).as_bytes()),
        Duration::from_millis(300),
    );
    let (addr, _) = serve(vec![slow]).await;
    let calendar = Arc::new(Calendar::for_tests(None));
    calendar
        .connect(&format!("http://{addr}/ical/{SECRET}/basic.ics"))
        .expect("accepted");
    calendar.start_read(NOW);
    let _ = calendar.disconnect();
    tokio::time::sleep(Duration::from_millis(600)).await;
    assert_eq!(calendar.status(), Status::NoAddress);
    assert!(titles(&calendar, NOW).is_empty());
    assert!(!calendar.reading());
}

#[tokio::test]
async fn a_meeting_in_an_unknown_zone_is_said_in_the_row_until_it_is_disconnected() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir
        .path()
        .join(crate::connections::calendar::address::FILE_NAME);
    let calendar = Calendar::for_tests(Some(path));
    let text = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:mars@calendar.example.test\r\nSUMMARY:Mars call\r\nDTSTART;TZID=Mars/Olympus:20261227T120000\r\nDTEND;TZID=Mars/Olympus:20261227T130000\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
    let (addr, _) = serve(vec![canned("200 OK", "", text.as_bytes())]).await;
    calendar
        .connect(&format!("http://{addr}/ical/{SECRET}/basic.ics"))
        .expect("a loopback address in tests");
    calendar.fetch_now(NOW).await;
    assert_eq!(
        calendar.sentence(),
        format!("Connected, 1 meeting next. {UNKNOWN_ZONE}")
    );
    assert!(
        !calendar.sentence().contains("Mars"),
        "no title and no zone name in the row"
    );
    calendar.disconnect();
    assert_eq!(
        calendar.sentence(),
        "No address yet. Paste the secret address of your calendar."
    );
}
