//! The values of the info tiles, from plain data: a disk's free space, an AI limit's
//! window, the days to a date and a time zone. No clock and no reading here: the
//! times and the offset come in as arguments.

use deck_protocol::{
    ChatState, DiskUsage, InfoKind, InfoTone, LinkKind, NetworkReading, NetworkState,
    ProviderUsage, UsageGroup, UsageState, UsageWindow, WindowKind,
};

use super::{
    CalendarState, CalendarView, GithubState, GithubView, ScriptReading, alert, build, chats, city,
    days, disk, first_number, internet, last_line, limit, meeting, newest_chat,
    program_of_provider, reviews, script, today,
};
use crate::chats::ChatView;
use crate::connections::github::parse::{Checks, Graph, Pr};
use crate::macros::info::Period;

const GB: u64 = 1_000_000_000;
const MINUTE_MS: u64 = 60_000;
const HOUR_MS: u64 = 60 * MINUTE_MS;
const DAY_MS: u64 = 24 * HOUR_MS;
/// 2026-12-27 12:00 UTC, a Sunday.
const NOW_MS: u64 = 1_798_372_800_000;

fn disk_of(mount: &str, total_gb: u64, used_gb: u64) -> DiskUsage {
    DiskUsage {
        mount: mount.into(),
        total_bytes: total_gb * GB,
        used_bytes: used_gb * GB,
    }
}

fn window(kind: WindowKind, used: f64, resets_at_ms: u64) -> UsageWindow {
    UsageWindow {
        kind: kind as i32,
        used_percent: used,
        resets_at_ms,
        ..Default::default()
    }
}

fn provider(state: UsageState, updated_at_ms: u64, windows: Vec<UsageWindow>) -> ProviderUsage {
    ProviderUsage {
        id: "claude".into(),
        state: state as i32,
        updated_at_ms,
        groups: vec![UsageGroup {
            id: "plan".into(),
            label: String::new(),
            windows,
        }],
        ..Default::default()
    }
}

fn after(ms: u64) -> u64 {
    NOW_MS + ms
}

#[test]
fn disk_shows_the_percent_used_and_the_free_space_in_whole_gigabytes() {
    let value = disk(&[disk_of("/", 1000, 500)], "/", None, NOW_MS);
    assert_eq!(value.value, "50%");
    assert_eq!(value.line, "500 GB free");
    assert_eq!(value.meter, Some(0.5));
    assert!(!value.warn);
    assert_eq!(value.kind, InfoKind::Ok as i32);
    assert_eq!(value.at_ms, NOW_MS);

    let most = disk(&[disk_of("/", 1000, 880)], "/", None, NOW_MS);
    assert_eq!(most.value, "88%");
    assert_eq!(most.line, "120 GB free");
}

#[test]
fn disk_from_ninety_percent_is_almost_full_and_a_terabyte_is_one_decimal() {
    let full = disk(&[disk_of("/", 1000, 900)], "/", None, NOW_MS);
    assert_eq!(full.value, "90%");
    assert_eq!(full.line, "Almost full");
    let nearly = disk(&[disk_of("/", 1000, 895)], "/", None, NOW_MS);
    assert_eq!(nearly.value, "90%");
    assert_eq!(nearly.line, "Almost full");
    let below = disk(&[disk_of("/", 1000, 889)], "/", None, NOW_MS);
    assert_eq!(below.line, "111 GB free");

    let terabytes = disk(&[disk_of("/", 2000, 800)], "/", None, NOW_MS);
    assert_eq!(terabytes.value, "40%");
    assert_eq!(terabytes.line, "1.2 TB free");
}

#[test]
fn disk_is_the_one_whose_mount_is_the_longest_start_of_the_path() {
    let disks = [disk_of("/", 1000, 100), disk_of("/home", 500, 400)];
    let home = disk(&disks, "/home/me/files", None, NOW_MS);
    assert_eq!(home.value, "80%");
    let root = disk(&disks, "/var/log", None, NOW_MS);
    assert_eq!(root.value, "10%");
    let sibling = disk(&disks, "/home2/x", None, NOW_MS);
    assert_eq!(sibling.value, "10%");
}

#[test]
fn disk_not_found_says_so_and_claims_no_number() {
    let value = disk(&[disk_of("/data", 100, 10)], "/", None, NOW_MS);
    assert_eq!(value.value, "");
    assert_eq!(value.line, "Not found");
    assert_eq!(value.meter, None);
    assert_eq!(value.kind, InfoKind::NoAnswer as i32);
    let empty = disk(
        &[DiskUsage {
            mount: "/".into(),
            total_bytes: 0,
            used_bytes: 0,
        }],
        "/",
        None,
        NOW_MS,
    );
    assert_eq!(empty.kind, InfoKind::NoAnswer as i32);
}

#[test]
fn disk_needs_a_look_only_over_its_warn_percent() {
    let disks = [disk_of("/", 100, 60)];
    assert!(disk(&disks, "/", Some(50), NOW_MS).warn);
    assert!(!disk(&disks, "/", Some(60), NOW_MS).warn);
    assert!(!disk(&disks, "/", None, NOW_MS).warn);
}

#[test]
fn limit_one_by_one_shows_the_percent_and_the_period_words() {
    let claude = provider(
        UsageState::Ok,
        NOW_MS,
        vec![window(WindowKind::FiveHour, 43.2, after(108 * MINUTE_MS))],
    );
    let value = limit(Some(&claude), Period::FiveHours, 1, None, NOW_MS, 0);
    assert_eq!(value.value, "43%");
    assert_eq!(value.line, "5 hours");
    assert!((value.meter.unwrap() - 0.432).abs() < 1e-9);
    assert_eq!(value.kind, InfoKind::Ok as i32);
    assert_eq!(value.at_ms, NOW_MS);

    let week = provider(
        UsageState::Ok,
        NOW_MS,
        vec![window(WindowKind::Weekly, 12.0, after(3 * 86_400_000))],
    );
    assert_eq!(
        limit(Some(&week), Period::Week, 1, None, NOW_MS, 0).line,
        "This week"
    );
    let month = provider(
        UsageState::Ok,
        NOW_MS,
        vec![window(WindowKind::Monthly, 7.0, 0)],
    );
    assert_eq!(
        limit(Some(&month), Period::Month, 1, None, NOW_MS, 0).line,
        "This month"
    );
}

#[test]
fn limit_two_by_one_says_when_it_resets_in_hours_minutes_or_days() {
    let resets = |ms: u64| {
        let claude = provider(
            UsageState::Ok,
            NOW_MS,
            vec![window(WindowKind::FiveHour, 43.0, after(ms))],
        );
        limit(Some(&claude), Period::FiveHours, 2, None, NOW_MS, 0)
    };
    let value = resets(108 * MINUTE_MS);
    assert_eq!(value.value, "43% used");
    assert_eq!(value.line, "Resets in 1 h 48 min");
    assert!((value.meter.unwrap() - 0.43).abs() < 1e-9);
    assert_eq!(resets(5 * MINUTE_MS).line, "Resets in 5 min");
    assert_eq!(resets(30_000).line, "Resets now");
    assert_eq!(resets(0).line, "Resets now");
    assert_eq!(resets(24 * 60 * MINUTE_MS).line, "Resets in 1 day");
    assert_eq!(resets(3 * 24 * 60 * MINUTE_MS).line, "Resets in 3 days");
}

#[test]
fn limit_two_by_one_without_a_reset_time_shows_the_period_words() {
    let claude = provider(
        UsageState::Ok,
        NOW_MS,
        vec![window(WindowKind::FiveHour, 43.0, 0)],
    );
    let value = limit(Some(&claude), Period::FiveHours, 2, None, NOW_MS, 0);
    assert_eq!(value.line, "5 hours");
}

#[test]
fn limit_takes_the_most_used_window_of_its_kind() {
    let claude = provider(
        UsageState::Ok,
        NOW_MS,
        vec![
            window(WindowKind::Weekly, 30.0, 0),
            window(WindowKind::Weekly, 70.0, 0),
            window(WindowKind::FiveHour, 99.0, 0),
        ],
    );
    assert_eq!(
        limit(Some(&claude), Period::Week, 1, None, NOW_MS, 0).value,
        "70%"
    );
}

#[test]
fn limit_older_than_ten_minutes_or_stale_keeps_the_last_value_and_says_from_when() {
    // 2027-01-15 13:02 UTC is 14:02 on a PC one hour ahead of UTC.
    let utc_1302: u64 = 1_800_018_120_000;
    let old = provider(
        UsageState::Ok,
        utc_1302,
        vec![window(WindowKind::FiveHour, 43.0, 0)],
    );
    let now = utc_1302 + 10 * MINUTE_MS;
    let value = limit(Some(&old), Period::FiveHours, 1, None, now, 3600);
    assert_eq!(value.value, "43%");
    assert_eq!(value.line, "From 14:02");
    assert_eq!(value.kind, InfoKind::Old as i32);
    assert_eq!(value.at_ms, utc_1302);

    let stale = provider(
        UsageState::Stale,
        utc_1302 + MINUTE_MS,
        vec![window(WindowKind::FiveHour, 43.0, 0)],
    );
    let value = limit(
        Some(&stale),
        Period::FiveHours,
        2,
        None,
        utc_1302 + 2 * MINUTE_MS,
        3600,
    );
    assert_eq!(value.value, "43% used");
    assert_eq!(value.line, "From 14:03");
    assert_eq!(value.kind, InfoKind::Old as i32);

    let fresh = provider(
        UsageState::Ok,
        utc_1302,
        vec![window(WindowKind::FiveHour, 43.0, 0)],
    );
    let value = limit(
        Some(&fresh),
        Period::FiveHours,
        1,
        None,
        now - MINUTE_MS,
        3600,
    );
    assert_eq!(value.kind, InfoKind::Ok as i32);
}

#[test]
fn limit_that_cannot_be_read_says_why_and_claims_no_number() {
    let signed_out = provider(UsageState::AuthRequired, NOW_MS, Vec::new());
    let value = limit(Some(&signed_out), Period::FiveHours, 1, None, NOW_MS, 0);
    assert_eq!(
        (value.value.as_str(), value.line.as_str()),
        ("", "Not signed in")
    );
    assert_eq!(value.kind, InfoKind::NoAnswer as i32);
    assert_eq!(value.meter, None);

    let no_limit = provider(
        UsageState::Ok,
        NOW_MS,
        vec![window(WindowKind::Weekly, 10.0, 0)],
    );
    let value = limit(Some(&no_limit), Period::FiveHours, 1, None, NOW_MS, 0);
    assert_eq!(
        (value.value.as_str(), value.line.as_str()),
        ("", "No such limit")
    );
    assert_eq!(value.kind, InfoKind::NoAnswer as i32);

    let no_numbers = provider(UsageState::Error, NOW_MS, Vec::new());
    let value = limit(Some(&no_numbers), Period::FiveHours, 1, None, NOW_MS, 0);
    assert_eq!(
        (value.value.as_str(), value.line.as_str()),
        ("", "No answer")
    );

    let missing = limit(None, Period::FiveHours, 1, None, NOW_MS, 0);
    assert_eq!(
        (missing.value.as_str(), missing.line.as_str()),
        ("", "No answer")
    );
    assert_eq!(missing.kind, InfoKind::NoAnswer as i32);

    let not_a_number = provider(
        UsageState::Ok,
        NOW_MS,
        vec![window(WindowKind::FiveHour, f64::NAN, 0)],
    );
    let value = limit(Some(&not_a_number), Period::FiveHours, 1, None, NOW_MS, 0);
    assert_eq!(value.kind, InfoKind::NoAnswer as i32);
}

#[test]
fn limit_needs_a_look_only_over_its_warn_percent() {
    let claude = provider(
        UsageState::Ok,
        NOW_MS,
        vec![window(WindowKind::FiveHour, 85.0, 0)],
    );
    assert!(limit(Some(&claude), Period::FiveHours, 1, Some(80), NOW_MS, 0).warn);
    assert!(!limit(Some(&claude), Period::FiveHours, 1, Some(85), NOW_MS, 0).warn);
}

#[test]
fn days_counts_between_the_dates_and_names_the_date() {
    let today = (2026, 12, 27);
    let cases = [
        ((2026, 12, 27), "Today", "Dec 27"),
        ((2026, 12, 28), "1 day", "Dec 28"),
        ((2026, 12, 26), "1 day ago", "Dec 26"),
        ((2026, 12, 31), "4 days", "Dec 31"),
        ((2026, 12, 24), "3 days ago", "Dec 24"),
        ((2027, 1, 8), "12 days", "Jan 8, 2027"),
        ((2028, 2, 29), "429 days", "Feb 29, 2028"),
    ];
    for (target, value, line) in cases {
        let shown = days(target, today, NOW_MS);
        assert_eq!(shown.value, value, "{target:?}");
        assert_eq!(shown.line, line, "{target:?}");
        assert_eq!(shown.kind, InfoKind::Ok as i32);
        assert_eq!(shown.meter, None);
    }
}

#[test]
fn days_counts_a_leap_year_day_and_crosses_years() {
    let shown = days((2028, 2, 29), (2027, 12, 27), NOW_MS);
    assert_eq!(shown.value, "64 days");
    let across = days((2028, 1, 1), (2027, 12, 31), NOW_MS);
    assert_eq!(across.value, "1 day");
    assert_eq!(across.line, "Jan 1, 2028");
}

#[test]
fn city_gives_only_the_zone_and_its_reading_time() {
    let value = city("Europe/Paris", NOW_MS);
    assert_eq!(value.zone, "Europe/Paris");
    assert_eq!(value.value, "");
    assert_eq!(value.line, "");
    assert_eq!(value.kind, InfoKind::Ok as i32);
    assert_eq!(value.at_ms, NOW_MS);
}

#[test]
fn last_line_is_the_last_line_that_is_not_empty_cleaned_and_at_most_60_characters() {
    assert_eq!(
        last_line("a\n3 new mails\n\n  \n"),
        Some("3 new mails".to_string())
    );
    assert_eq!(last_line("only\r\n"), Some("only".to_string()));
    assert_eq!(last_line(""), None);
    assert_eq!(last_line("\n \n"), None);
    // Control characters and direction marks are out; nothing else of the line is.
    assert_eq!(last_line("\u{2066}ok\u{2069}\u{7}"), Some("ok".to_string()));
    let long = "x".repeat(200);
    assert_eq!(last_line(&long).map(|line| line.chars().count()), Some(60));
}

#[test]
fn first_number_is_the_first_number_with_its_sign_and_decimals() {
    let cases = [
        ("3 new mails", Some(3.0)),
        ("-2.5 °C", Some(-2.5)),
        ("v1.2.3", Some(1.2)),
        ("no digits", None),
        ("-", None),
        ("from 7 to -8", Some(7.0)),
        ("12.", Some(12.0)),
    ];
    for (text, want) in cases {
        assert_eq!(first_number(text), want, "{text}");
    }
}

#[test]
fn a_script_with_a_good_line_shows_it_and_warns_over_its_first_number() {
    let reading = ScriptReading {
        last: Some(("3 new mails", NOW_MS)),
        failures: 0,
        last_try_ms: Some(NOW_MS),
    };
    let value = script(&reading, Some(2), 0).expect("a value");
    assert_eq!(value.value, "3 new mails");
    assert_eq!(value.line, "");
    assert_eq!(value.kind, InfoKind::Ok as i32);
    assert!(value.warn);
    assert_eq!(value.at_ms, NOW_MS);
    assert!(!script(&reading, Some(3), 0).unwrap().warn);
    assert!(!script(&reading, None, 0).unwrap().warn);
}

#[test]
fn a_script_with_no_number_never_warns() {
    let reading = ScriptReading {
        last: Some(("all well", NOW_MS)),
        failures: 0,
        last_try_ms: None,
    };
    assert!(!script(&reading, Some(0), 0).unwrap().warn);
}

#[test]
fn a_failed_try_after_a_value_keeps_the_value_as_old_from_its_time() {
    let reading = ScriptReading {
        last: Some(("-2.5 °C", NOW_MS - 2 * MINUTE_MS)),
        failures: 1,
        last_try_ms: Some(NOW_MS),
    };
    let value = script(&reading, Some(0), 0).expect("a value");
    assert_eq!(value.value, "-2.5 °C");
    assert_eq!(value.kind, InfoKind::Old as i32);
    assert_eq!(value.line, "From 11:58");
    assert!(!value.warn);
    assert_eq!(value.at_ms, NOW_MS - 2 * MINUTE_MS);
}

#[test]
fn a_failed_try_without_a_value_is_no_answer_with_the_time_of_the_try() {
    let reading = ScriptReading {
        last: None,
        failures: 2,
        last_try_ms: Some(NOW_MS),
    };
    let value = script(&reading, Some(1), 0).expect("a value");
    assert_eq!(value.value, "");
    assert_eq!(value.kind, InfoKind::NoAnswer as i32);
    assert_eq!(value.line, "Last try 12:00");
    assert!(!value.warn);
}

#[test]
fn a_script_not_tried_yet_shows_nothing() {
    let reading = ScriptReading {
        last: None,
        failures: 0,
        last_try_ms: None,
    };
    assert!(script(&reading, None, 0).is_none());
}

#[test]
fn the_offset_moves_the_times_of_a_script() {
    let reading = ScriptReading {
        last: None,
        failures: 1,
        last_try_ms: Some(NOW_MS),
    };
    // 12:00 UTC is 13:00 at +1 hour.
    assert_eq!(script(&reading, None, 3600).unwrap().line, "Last try 13:00");
}

const MINUTE: u64 = 60_000;
/// 2027-01-01 09:00 UTC, a Friday.
const FRIDAY_9: u64 = 1_798_794_000_000;

fn pr(repo: &str, number: u64, checks: Checks) -> Pr {
    Pr {
        repo: repo.to_string(),
        number,
        title: "A change".to_string(),
        checks,
    }
}

fn graph() -> Graph {
    Graph {
        reviews: vec![
            pr("acme/notes", 1, Checks::None),
            pr("acme/web", 2, Checks::None),
            pr("other/tool", 3, Checks::None),
        ],
        mine: vec![
            pr("acme/notes", 4, Checks::Passed),
            pr("acme/web", 5, Checks::Pending),
            pr("other/tool", 6, Checks::Failed),
        ],
        ..Default::default()
    }
}

fn github(state: GithubState, reading: Option<(Graph, u64)>, projects: &[&str]) -> GithubView {
    GithubView {
        state,
        reading,
        projects: projects.iter().map(|p| p.to_string()).collect(),
        ..Default::default()
    }
}

fn calendar(
    state: CalendarState,
    read_at: Option<u64>,
    meetings: Vec<(u64, &str)>,
) -> CalendarView {
    CalendarView {
        state,
        read_at_ms: read_at,
        meetings: meetings
            .into_iter()
            .map(|(start, title)| (start, title.to_string()))
            .collect(),
    }
}

#[test]
fn reviews_count_the_pull_requests_in_the_chosen_projects() {
    let view = |projects: &[&str]| github(GithubState::SignedIn, Some((graph(), NOW_MS)), projects);
    let value = reviews(&view(&[]), NOW_MS, 0).expect("a value");
    assert_eq!(
        (value.value.as_str(), value.line.as_str()),
        ("3", "to review")
    );
    assert_eq!(
        reviews(&view(&["acme/notes"]), NOW_MS, 0).unwrap().value,
        "1"
    );
    assert_eq!(
        reviews(&view(&["ACME/Notes", "other/tool"]), NOW_MS, 0)
            .unwrap()
            .value,
        "2"
    );
    let none = github(GithubState::SignedIn, Some((Graph::default(), NOW_MS)), &[]);
    assert_eq!(reviews(&none, NOW_MS, 0).unwrap().value, "0");
}

#[test]
fn build_shows_the_worst_state_of_my_pull_requests_in_the_chosen_projects() {
    let with = |mine: Vec<Pr>| {
        github(
            GithubState::SignedIn,
            Some((
                Graph {
                    reviews: Vec::new(),
                    mine,
                    ..Default::default()
                },
                NOW_MS,
            )),
            &[],
        )
    };
    let failed = build(&with(vec![pr("acme/notes", 1, Checks::Failed)]), NOW_MS, 0).unwrap();
    assert_eq!(
        (failed.value.as_str(), failed.line.as_str()),
        ("Failed", "notes")
    );
    assert!(failed.warn);
    let many = build(
        &with(vec![
            pr("acme/notes", 1, Checks::Failed),
            pr("acme/web", 2, Checks::Failed),
            pr("x/tool", 3, Checks::Failed),
            pr("acme/web", 4, Checks::Pending),
        ]),
        NOW_MS,
        0,
    )
    .unwrap();
    assert_eq!(
        (many.value.as_str(), many.line.as_str()),
        ("Failed", "notes, +2 more")
    );
    let running = build(
        &with(vec![
            pr("acme/notes", 1, Checks::Passed),
            pr("acme/web", 2, Checks::Pending),
        ]),
        NOW_MS,
        0,
    )
    .unwrap();
    assert_eq!(
        (running.value.as_str(), running.line.as_str()),
        ("Running", "web")
    );
    assert!(!running.warn);
    let passed = build(&with(vec![pr("acme/notes", 1, Checks::Passed)]), NOW_MS, 0).unwrap();
    assert_eq!(
        (passed.value.as_str(), passed.line.as_str()),
        ("Passed", "")
    );
    let none = build(&with(vec![pr("acme/notes", 1, Checks::None)]), NOW_MS, 0).unwrap();
    assert_eq!((none.value.as_str(), none.line.as_str()), ("No builds", ""));
    let empty = build(&with(Vec::new()), NOW_MS, 0).unwrap();
    assert_eq!(empty.value, "No builds");
    let only_other = build(
        &github(
            GithubState::SignedIn,
            Some((
                Graph {
                    reviews: Vec::new(),
                    mine: vec![pr("other/tool", 1, Checks::Failed)],
                    ..Default::default()
                },
                NOW_MS,
            )),
            &["acme/notes"],
        ),
        NOW_MS,
        0,
    )
    .unwrap();
    assert_eq!(
        only_other.value, "No builds",
        "a project not chosen is not counted"
    );
}

#[test]
fn github_not_signed_in_is_no_answer_and_not_looked_at_shows_nothing() {
    let value = reviews(&github(GithubState::NotSignedIn, None, &[]), NOW_MS, 0).unwrap();
    assert_eq!(
        (value.value.as_str(), value.line.as_str()),
        ("", "Not signed in")
    );
    assert_eq!(value.kind, InfoKind::NoAnswer as i32);
    assert!(reviews(&github(GithubState::NotLookedAt, None, &[]), NOW_MS, 0).is_none());
}

#[test]
fn a_failed_github_look_keeps_its_last_value_until_ten_minutes_then_shows_from() {
    let failed = |at: u64| github(GithubState::Failed, Some((graph(), at)), &[]);
    let fresh = reviews(&failed(NOW_MS - 9 * MINUTE), NOW_MS, 0).unwrap();
    assert_eq!(
        (fresh.value.as_str(), fresh.kind),
        ("3", InfoKind::Ok as i32)
    );
    let old = reviews(&failed(NOW_MS - 10 * MINUTE), NOW_MS, 0).unwrap();
    assert_eq!((old.value.as_str(), old.line.as_str()), ("3", "From 11:50"));
    assert_eq!(old.kind, InfoKind::Old as i32);
    let none = reviews(&github(GithubState::Failed, None, &[]), NOW_MS, 0).unwrap();
    assert_eq!((none.value.as_str(), none.line.as_str()), ("", "No answer"));
    assert_eq!(none.kind, InfoKind::NoAnswer as i32);
}

#[test]
fn calendar_not_connected_and_no_meetings_read_as_the_words_say() {
    let not = meeting(
        &calendar(CalendarState::NotConnected, None, vec![]),
        NOW_MS,
        0,
    )
    .unwrap();
    assert_eq!(
        (not.value.as_str(), not.line.as_str()),
        ("", "Not connected")
    );
    let none = meeting(
        &calendar(CalendarState::Connected, Some(NOW_MS), vec![]),
        NOW_MS,
        0,
    )
    .unwrap();
    assert_eq!(
        (none.value.as_str(), none.line.as_str()),
        ("None", "in the next two days")
    );
    assert_eq!(none.kind, InfoKind::Ok as i32);
    assert!(
        meeting(
            &calendar(CalendarState::NotLookedAt, None, vec![]),
            NOW_MS,
            0
        )
        .is_none()
    );
}

#[test]
fn a_meeting_today_tomorrow_or_later_says_when_it_starts() {
    let two_hours_on = NOW_MS + 2 * 3_600_000;
    let today = calendar(
        CalendarState::Connected,
        Some(NOW_MS),
        vec![(two_hours_on, "Team call")],
    );
    let shown = meeting(&today, NOW_MS, 0).unwrap();
    assert_eq!(
        (shown.value.as_str(), shown.line.as_str()),
        ("14:00", "Team call")
    );

    let tomorrow = calendar(
        CalendarState::Connected,
        Some(NOW_MS),
        vec![(NOW_MS + 21 * 3_600_000, "Team call")],
    );
    let shown = meeting(&tomorrow, NOW_MS, 0).unwrap();
    assert_eq!(
        (shown.value.as_str(), shown.line.as_str()),
        ("Tomorrow", "09:00, Team call")
    );

    let later = calendar(
        CalendarState::Connected,
        Some(NOW_MS),
        vec![(FRIDAY_9, "Team call")],
    );
    let shown = meeting(&later, NOW_MS, 0).unwrap();
    assert_eq!(
        (shown.value.as_str(), shown.line.as_str()),
        ("Friday", "09:00, Team call")
    );
}

#[test]
fn a_meeting_is_said_in_the_pc_clock_and_a_begun_one_is_passed_over() {
    let start = NOW_MS + 2 * 3_600_000;
    let view = calendar(
        CalendarState::Connected,
        Some(NOW_MS),
        vec![(start, "Team call")],
    );
    assert_eq!(meeting(&view, NOW_MS, 3600).unwrap().value, "15:00");
    let begun = calendar(
        CalendarState::Connected,
        Some(NOW_MS),
        vec![(NOW_MS - MINUTE, "Gone")],
    );
    assert_eq!(meeting(&begun, NOW_MS, 0).unwrap().value, "None");
}

#[test]
fn a_failed_calendar_read_is_ok_for_thirty_minutes_then_old() {
    let failed = |read: u64| {
        calendar(
            CalendarState::Failed,
            Some(read),
            vec![(NOW_MS + 2 * 3_600_000, "Team call")],
        )
    };
    let fresh = meeting(&failed(NOW_MS - 29 * MINUTE), NOW_MS, 0).unwrap();
    assert_eq!(
        (fresh.value.as_str(), fresh.kind),
        ("14:00", InfoKind::Ok as i32)
    );
    let old = meeting(&failed(NOW_MS - 30 * MINUTE), NOW_MS, 0).unwrap();
    assert_eq!(old.line, "From 11:30");
    assert_eq!(old.kind, InfoKind::Old as i32);
    let never = meeting(&calendar(CalendarState::Failed, None, vec![]), NOW_MS, 0).unwrap();
    assert_eq!(
        (never.line.as_str(), never.kind),
        ("No answer", InfoKind::NoAnswer as i32)
    );
}

#[test]
fn a_reading_older_than_ten_minutes_is_old_even_when_the_last_look_worked() {
    let signed_in = github(
        GithubState::SignedIn,
        Some((graph(), NOW_MS - 11 * MINUTE)),
        &[],
    );
    let old = reviews(&signed_in, NOW_MS, 0).unwrap();
    assert_eq!((old.value.as_str(), old.line.as_str()), ("3", "From 11:49"));
    assert_eq!(old.kind, InfoKind::Old as i32);
    let fresh = github(
        GithubState::SignedIn,
        Some((graph(), NOW_MS - 9 * MINUTE)),
        &[],
    );
    assert_eq!(
        reviews(&fresh, NOW_MS, 0).unwrap().kind,
        InfoKind::Ok as i32
    );
}

#[test]
fn a_calendar_read_older_than_thirty_minutes_is_old_even_when_connected() {
    let connected = calendar(
        CalendarState::Connected,
        Some(NOW_MS - 31 * MINUTE),
        vec![(NOW_MS + 2 * 3_600_000, "Team call")],
    );
    let old = meeting(&connected, NOW_MS, 0).unwrap();
    assert_eq!(old.line, "From 11:29");
    assert_eq!(old.kind, InfoKind::Old as i32);
    let fresh = calendar(
        CalendarState::Connected,
        Some(NOW_MS - 29 * MINUTE),
        vec![(NOW_MS + 2 * 3_600_000, "Team call")],
    );
    assert_eq!(
        meeting(&fresh, NOW_MS, 0).unwrap().kind,
        InfoKind::Ok as i32
    );
}

#[test]
fn a_script_line_of_70_characters_shows_60_of_them() {
    let line: String = (0..70).map(|n| char::from(b'a' + (n % 26) as u8)).collect();
    let shown = last_line(&line).expect("a line");
    assert_eq!(shown.chars().count(), 60);
    assert_eq!(shown, line.chars().take(60).collect::<String>());
}

fn chat(program: &'static str, title: &str, state: ChatState, since_ms: u64) -> ChatView {
    ChatView {
        id: 1,
        program,
        title: title.into(),
        state,
        since_ms,
    }
}

const CLAUDE: &str = "Claude Code";

#[test]
fn chats_count_the_working_and_the_waiting_of_one_program() {
    let views = [
        chat(CLAUDE, "Fix the sign", ChatState::Working, NOW_MS),
        chat(CLAUDE, "Review", ChatState::Working, NOW_MS),
        chat(CLAUDE, "Plan", ChatState::NeedsYou, NOW_MS),
        chat("OpenCode", "Other", ChatState::NeedsYou, NOW_MS),
        chat(CLAUDE, "Old", ChatState::Done, NOW_MS),
    ];
    let value = chats(&views, CLAUDE, NOW_MS, 2);
    assert_eq!(value.value, "3");
    assert_eq!(value.line, "2 work, 1 waits");
    assert_eq!(value.tone, InfoTone::Waits as i32);
    let working_only = chats(&views[..2], CLAUDE, NOW_MS, 2);
    assert_eq!(working_only.line, "2 work");
    assert_eq!(working_only.tone, InfoTone::Running as i32);
}

#[test]
fn chats_with_none_left_say_no_chat_now() {
    let value = chats(
        &[chat(CLAUDE, "Old", ChatState::Done, NOW_MS)],
        CLAUDE,
        NOW_MS,
        2,
    );
    assert_eq!(value.value, "0");
    assert_eq!(value.line, "No chat now");
    assert_eq!(value.tone, InfoTone::Later as i32);
    assert_eq!(chats(&[], CLAUDE, NOW_MS, 2).line, "No chat now");
}

#[test]
fn newest_chat_is_the_title_and_its_state_in_words() {
    let title = "x".repeat(70);
    let views = [
        chat(CLAUDE, "Older", ChatState::Working, NOW_MS - 5 * MINUTE_MS),
        chat(CLAUDE, &title, ChatState::NeedsYou, NOW_MS),
        chat(
            "Antigravity",
            "Elsewhere",
            ChatState::Failed,
            NOW_MS + MINUTE_MS,
        ),
    ];
    let value = newest_chat(&views, CLAUDE, NOW_MS);
    assert_eq!(value.value, "x".repeat(60));
    assert_eq!(value.line, "Waiting for your answer");
    assert_eq!(value.tone, InfoTone::Waits as i32);
    let done = newest_chat(
        &[chat(
            CLAUDE,
            "Done one",
            ChatState::Done,
            NOW_MS - 5 * MINUTE_MS,
        )],
        CLAUDE,
        NOW_MS,
    );
    assert_eq!(done.line, "Done, 5 min ago");
    assert_eq!(done.tone, InfoTone::Good as i32);
    for (state, line) in [
        (ChatState::Working, "Working"),
        (ChatState::Stopped, "Stopped"),
        (ChatState::Failed, "Failed"),
    ] {
        assert_eq!(
            newest_chat(&[chat(CLAUDE, "t", state, NOW_MS)], CLAUDE, NOW_MS).line,
            line
        );
    }
    let none = newest_chat(&[], CLAUDE, NOW_MS);
    assert_eq!(none.value, "");
    assert_eq!(none.line, "No chat now");
}

#[test]
fn a_provider_word_names_its_chat_program() {
    assert_eq!(program_of_provider("claude"), Some("Claude Code"));
    assert_eq!(program_of_provider("opencode"), Some("OpenCode"));
    assert_eq!(program_of_provider("antigravity"), Some("Antigravity"));
    assert_eq!(program_of_provider("gemini"), None);
}

fn today_view(meetings: Vec<(u64, String)>) -> CalendarView {
    CalendarView {
        state: CalendarState::Connected,
        read_at_ms: Some(NOW_MS),
        meetings,
    }
}

#[test]
fn today_counts_the_meetings_of_today_that_are_left() {
    let view = today_view(vec![
        (NOW_MS - MINUTE_MS, "Passed".into()),
        (NOW_MS + HOUR_MS, "Team call".into()),
        (NOW_MS + 2 * HOUR_MS, "Review".into()),
        (NOW_MS + 2 * DAY_MS, "Later".into()),
    ]);
    let value = today(&view, NOW_MS, 0, 2).expect("a reading");
    assert_eq!(value.value, "2");
    assert_eq!(value.line, "left today");
    assert_eq!(value.kind, InfoKind::Ok as i32);
}

#[test]
fn today_with_none_left_says_so_and_a_stale_or_failed_read_is_old_or_no_answer() {
    let none = today(&today_view(Vec::new()), NOW_MS, 0, 2).expect("a reading");
    assert_eq!(none.value, "0");
    assert_eq!(none.line, "None left today");
    let old = CalendarView {
        read_at_ms: Some(NOW_MS - 31 * MINUTE_MS),
        ..today_view(vec![(NOW_MS + HOUR_MS, "Call".into())])
    };
    let stale = today(&old, NOW_MS, 0, 2).expect("a reading");
    assert_eq!(stale.kind, InfoKind::Old as i32);
    assert_eq!(stale.line, "From 11:29");
    let failed = CalendarView {
        state: CalendarState::Failed,
        read_at_ms: None,
        meetings: Vec::new(),
    };
    assert_eq!(
        today(&failed, NOW_MS, 0, 2).expect("a reading").kind,
        InfoKind::NoAnswer as i32
    );
    let waiting = CalendarView {
        state: CalendarState::NotLookedAt,
        read_at_ms: None,
        meetings: Vec::new(),
    };
    assert_eq!(today(&waiting, NOW_MS, 0, 2), None);
}

#[test]
fn alert_is_the_last_words_of_the_own_scripts_and_their_age() {
    let words = "w".repeat(70);
    let value = alert(
        &[
            (NOW_MS - HOUR_MS, "Older".into()),
            (NOW_MS - 5 * MINUTE_MS, words),
        ],
        NOW_MS,
    );
    assert_eq!(value.value, "w".repeat(60));
    assert_eq!(value.line, "5 min ago");
    let none = alert(&[], NOW_MS);
    assert_eq!(none.value, "");
    assert_eq!(none.line, "No alert yet");
}

#[test]
fn on_a_one_wide_tile_the_chats_line_names_the_part_that_waits_and_today_says_left() {
    let views = [
        chat(CLAUDE, "Fix", ChatState::Working, NOW_MS),
        chat(CLAUDE, "Plan", ChatState::NeedsYou, NOW_MS),
    ];
    let narrow = chats(&views, CLAUDE, NOW_MS, 1);
    assert_eq!(
        (narrow.value.as_str(), narrow.line.as_str()),
        ("2", "1 waits")
    );
    let working = chats(&views[..1], CLAUDE, NOW_MS, 1);
    assert_eq!(
        (working.value.as_str(), working.line.as_str()),
        ("1", "1 work")
    );
    let meetings = today_view(vec![
        (NOW_MS + HOUR_MS, "Call".into()),
        (NOW_MS + 2 * HOUR_MS, "Review".into()),
    ]);
    let left = today(&meetings, NOW_MS, 0, 1).expect("a reading");
    assert_eq!((left.value.as_str(), left.line.as_str()), ("2", "left"));
    let none = today(&today_view(Vec::new()), NOW_MS, 0, 1).expect("a reading");
    assert_eq!(
        (none.value.as_str(), none.line.as_str()),
        ("0", "none left")
    );
}

/// A network reading of `state`, with an answer of `answer` ms and offline since `since_ms`.
fn network(state: NetworkState, answer: Option<f64>, since_ms: u64) -> NetworkReading {
    NetworkReading {
        link: LinkKind::Cable as i32,
        state: state as i32,
        answer_ms: answer,
        offline_since_ms: since_ms,
    }
}

#[test]
fn internet_works_shows_the_answer_time_in_green() {
    let value = internet(&network(NetworkState::Works, Some(12.4), 0), NOW_MS, 0, 2).unwrap();
    assert_eq!(value.value, "Works");
    assert_eq!(value.line, "12 ms");
    assert_eq!(value.tone, InfoTone::Good as i32);
    assert!(!value.warn);
    assert_eq!(value.kind, InfoKind::Ok as i32);
    assert_eq!(value.at_ms, NOW_MS);
}

#[test]
fn internet_slow_shows_the_answer_time_in_amber() {
    let value = internet(&network(NetworkState::Slow, Some(240.0), 0), NOW_MS, 0, 2).unwrap();
    assert_eq!(value.value, "Slow");
    assert_eq!(value.line, "240 ms");
    assert_eq!(value.tone, InfoTone::Waits as i32);
}

#[test]
fn internet_offline_says_since_when_in_the_pc_clock_and_claims_no_time() {
    // 12:00 UTC, which is 13:00 on the PC with an offset of one hour.
    let value = internet(
        &network(NetworkState::Offline, None, NOW_MS),
        NOW_MS,
        3_600,
        2,
    )
    .unwrap();
    assert_eq!(value.value, "No internet");
    assert_eq!(value.line, "Since 13:00");
    assert_eq!(value.tone, InfoTone::Failed as i32);
    assert_eq!(value.at_ms, NOW_MS);
}

#[test]
fn internet_not_read_yet_has_no_value() {
    assert_eq!(
        internet(&network(NetworkState::Unspecified, None, 0), NOW_MS, 0, 2),
        None
    );
}

#[test]
fn internet_with_a_number_that_is_not_there_claims_no_time() {
    let value = internet(&network(NetworkState::Works, None, 0), NOW_MS, 0, 2).unwrap();
    assert_eq!(value.value, "Works");
    assert_eq!(value.line, "");
}

#[test]
fn internet_one_wide_has_no_room_for_no_internet_and_says_off() {
    let value = internet(&network(NetworkState::Offline, None, NOW_MS), NOW_MS, 0, 1).unwrap();
    assert_eq!(value.value, "Off");
    assert_eq!(value.line, "Since 12:00");
    assert_eq!(value.tone, InfoTone::Failed as i32);
}
