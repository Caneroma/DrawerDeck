//! The calendar's alerts: a meeting is raised once when its lead time begins, keeps its
//! alert while it is on, and is settled when it is over, moved or gone. A meeting that is
//! already on when it is first seen is not told. Invented meetings and times only.

use super::{CalendarAlerts, Settings, Upcoming};
use crate::alerts::book::Change;

const MIN: u64 = 60_000;
const T0: u64 = 1_800_000_000_000;

fn meeting(uid: &str, start: u64, title: &str) -> Upcoming {
    Upcoming {
        uid: uid.to_string(),
        start_ms: start,
        title: title.to_string(),
    }
}

fn settings(lead_min: u32, titles: bool) -> Settings {
    Settings { lead_min, titles }
}

fn soon(key: &str, name: &str, at_ms: u64, new: bool) -> Change {
    Change::Soon {
        key: key.to_string(),
        name: name.to_string(),
        at_ms,
        new,
    }
}

#[test]
fn a_meeting_is_raised_once_when_its_lead_time_begins() {
    let mut alerts = CalendarAlerts::default();
    let start = T0 + 10 * MIN;
    let upcoming = [meeting("call@calendar.example.test", start, "Team call")];
    let key = "calendar:call@calendar.example.test:1800000600000";
    assert!(
        alerts
            .look(&upcoming, T0 - MIN, settings(10, true))
            .is_empty(),
        "11 minutes ahead: not yet"
    );
    let raised = alerts.look(&upcoming, T0, settings(10, true));
    assert_eq!(
        raised,
        vec![soon(key, "Team call", start, true)],
        "10 minutes ahead is the lead: raised"
    );
    assert!(
        alerts
            .look(&upcoming, T0 + MIN / 2, settings(10, true))
            .is_empty(),
        "the same meeting is not raised again"
    );
}

#[test]
fn the_lead_time_is_the_one_chosen() {
    let start = T0 + 20 * MIN;
    let upcoming = [meeting("a@calendar.example.test", start, "Standup")];
    assert!(
        alerts_at(&upcoming, T0, 10).is_empty(),
        "20 minutes ahead, lead 10: not yet"
    );
    assert_eq!(
        alerts_at(&upcoming, T0, 30).len(),
        1,
        "20 minutes ahead, lead 30: raised now"
    );
    let five = [meeting("b@calendar.example.test", T0 + 4 * MIN, "Quick")];
    assert_eq!(alerts_at(&five, T0, 5).len(), 1);
}

fn alerts_at(upcoming: &[Upcoming], now: u64, lead: u32) -> Vec<Change> {
    CalendarAlerts::default().look(upcoming, now, settings(lead, true))
}

#[test]
fn a_meeting_that_is_already_on_when_first_seen_is_not_told() {
    let mut alerts = CalendarAlerts::default();
    let upcoming = [meeting(
        "late@calendar.example.test",
        T0 - 2 * MIN,
        "Started",
    )];
    assert!(alerts.look(&upcoming, T0, settings(10, true)).is_empty());
}

#[test]
fn the_title_is_said_or_meeting_when_the_title_is_hidden() {
    let start = T0 + 5 * MIN;
    let upcoming = [meeting("c@calendar.example.test", start, "Salary talk")];
    let busy = CalendarAlerts::default().look(&upcoming, T0, settings(10, false));
    assert_eq!(
        busy,
        vec![soon(
            "calendar:c@calendar.example.test:1800000300000",
            "Meeting",
            start,
            true
        )]
    );
}

#[test]
fn an_alert_stays_while_the_meeting_is_on_and_is_settled_five_minutes_after_its_start() {
    let mut alerts = CalendarAlerts::default();
    let start = T0 + 5 * MIN;
    let upcoming = [meeting("d@calendar.example.test", start, "Call")];
    let key = "calendar:d@calendar.example.test:1800000300000";
    assert_eq!(alerts.look(&upcoming, T0, settings(10, true)).len(), 1);
    assert!(
        alerts
            .look(&upcoming, start + MIN, settings(10, true))
            .is_empty(),
        "on: kept, nothing new"
    );
    assert!(
        alerts
            .look(&upcoming, start + 5 * MIN - 1, settings(10, true))
            .is_empty()
    );
    assert_eq!(
        alerts.look(&upcoming, start + 5 * MIN, settings(10, true)),
        vec![Change::Settle {
            key: key.to_string()
        }]
    );
}

#[test]
fn a_moved_meeting_takes_its_alert_along_and_a_cancelled_one_too() {
    let mut alerts = CalendarAlerts::default();
    let first = T0 + 5 * MIN;
    alerts.look(
        &[meeting("e@calendar.example.test", first, "Review")],
        T0,
        settings(10, true),
    );
    let moved = T0 + 20 * MIN;
    let changes = alerts.look(
        &[meeting("e@calendar.example.test", moved, "Review")],
        T0 + MIN,
        settings(30, true),
    );
    assert_eq!(
        changes,
        vec![
            soon(
                &format!("calendar:e@calendar.example.test:{}", T0 + 20 * MIN),
                "Review",
                moved,
                true
            ),
            Change::Settle {
                key: format!("calendar:e@calendar.example.test:{}", T0 + 5 * MIN)
            },
        ]
    );
    let gone = alerts.look(&[], T0 + 2 * MIN, settings(30, true));
    assert_eq!(
        gone,
        vec![Change::Settle {
            key: format!("calendar:e@calendar.example.test:{}", T0 + 20 * MIN)
        }]
    );
}

#[test]
fn a_rename_never_raises_a_meeting_again() {
    let mut alerts = CalendarAlerts::default();
    let start = T0 + 5 * MIN;
    let key = format!("calendar:f@calendar.example.test:{start}");
    alerts.look(
        &[meeting("f@calendar.example.test", start, "Board")],
        T0,
        settings(10, true),
    );
    let renamed = alerts.look(
        &[meeting("f@calendar.example.test", start, "Board")],
        T0 + MIN,
        settings(10, false),
    );
    assert_eq!(
        renamed,
        vec![soon(&key, "Meeting", start, false)],
        "a rename says new: false, so a cleared alert stays cleared"
    );
}

#[test]
fn forgetting_settles_every_alert_and_starts_again() {
    let mut alerts = CalendarAlerts::default();
    let start = T0 + 5 * MIN;
    alerts.look(
        &[meeting("g@calendar.example.test", start, "A")],
        T0,
        settings(10, true),
    );
    let key = format!("calendar:g@calendar.example.test:{start}");
    assert_eq!(alerts.forget(), vec![Change::Settle { key: key.clone() }]);
    assert!(alerts.forget().is_empty());
    assert_eq!(
        alerts
            .look(
                &[meeting("g@calendar.example.test", start, "A")],
                T0,
                settings(10, true)
            )
            .len(),
        1
    );
}
