//! The connections of the New button page: their order, which are on, their cards
//! and the tiles those cards make.

use super::*;
use deck_host::connections::handle::{ChatProgram, Listed};
use deck_host::connections::{CALENDAR, DISCORD, GITHUB, SCRIPTS};

fn listed(id: &'static str, on: bool) -> Listed {
    Listed {
        id,
        on,
        state: String::new(),
        devices: Vec::new(),
        choices: Vec::new(),
        projects: Vec::new(),
        lead: None,
    }
}

fn program(name: &'static str, on: bool) -> ChatProgram {
    ChatProgram {
        name,
        on,
        found: Some(true),
        chats: 0,
    }
}

#[test]
fn the_connections_come_in_the_order_of_the_page() {
    let names: Vec<&str> = Connection::ALL.iter().map(|c| c.name()).collect();
    assert_eq!(
        names,
        [
            "GitHub",
            "Google Calendar",
            "Claude Code",
            "Codex",
            "OpenCode",
            "Antigravity",
            "Your own scripts",
            "OBS",
            "Docker",
            "Steam",
            "Discord"
        ]
    );
}

#[test]
fn only_the_switched_on_connections_are_active_in_that_order() {
    let listed = [
        listed(SCRIPTS, true),
        listed(CALENDAR, false),
        listed(GITHUB, true),
    ];
    let programs = [program("Claude Code", true), program("OpenCode", false)];
    assert_eq!(
        active_of(&listed, &programs, true),
        [Connection::GitHub, Connection::Claude, Connection::Scripts]
    );
}

#[test]
fn discord_is_active_only_when_it_is_switched_on_and_signed_in() {
    let on = [listed(DISCORD, true)];
    assert!(!active_of(&on, &[], false).contains(&Connection::Discord));
    assert_eq!(active_of(&on, &[], true), [Connection::Discord]);
    assert!(active_of(&[listed(DISCORD, false)], &[], true).is_empty());
}

#[test]
fn nothing_is_active_when_nothing_is_switched_on() {
    assert!(active_of(&[], &[], true).is_empty());
    let listed = [listed(GITHUB, false), listed(CALENDAR, false)];
    assert!(active_of(&listed, &[program("Antigravity", false)], true).is_empty());
}

#[test]
fn github_has_its_six_cards_and_the_open_project_last() {
    let cards = Connection::GitHub.cards();
    assert_eq!(cards.len(), 6);
    assert_eq!(cards[5], Card::Open);
    let titles: Vec<&str> = cards
        .iter()
        .filter_map(|card| match card {
            Card::Tile(ready) => Some(ready.title),
            Card::Open | Card::App(_) | Card::Camera => None,
        })
        .collect();
    assert_eq!(
        titles,
        [
            "Pull requests",
            "Reviews",
            "Release",
            "Workflow",
            "Issues and mentions"
        ]
    );
}

#[test]
fn every_tile_of_a_card_is_found_by_its_kind() {
    for connection in Connection::ALL {
        for card in connection.cards() {
            if let Card::Tile(ready) = card {
                let found = ready_of(ready.shows).expect("a card's kind has its look");
                assert_eq!(found.title, ready.title);
            }
        }
    }
    assert_eq!(
        ready_of(Shows::Build).map(|r| r.title),
        Some("Build (GitHub)")
    );
    assert!(ready_of(Shows::Disk).is_none());
}

#[test]
fn the_ai_programs_are_the_chat_providers_and_the_others_are_not() {
    assert_eq!(Connection::Claude.provider(), Some(0));
    assert_eq!(Connection::OpenCode.provider(), Some(1));
    assert_eq!(Connection::Antigravity.provider(), Some(3));
    assert_eq!(Connection::GitHub.provider(), None);
    assert_eq!(Connection::Scripts.provider(), None);
}

#[test]
fn the_look_of_a_connection_is_its_row_on_the_connections_page() {
    let (name, picture, _) = Connection::Claude.look();
    assert_eq!((name, picture), ("Claude Code", "asterisk"));
    assert_eq!(Connection::Calendar.look().1, "calendar-blank");
}

#[test]
fn the_active_connections_are_kept_until_they_are_set_again() {
    set_active(vec![Connection::Calendar]);
    assert_eq!(active_now(), [Connection::Calendar]);
    set_active(Vec::new());
    assert!(active_now().is_empty());
}

#[test]
fn a_game_is_found_by_its_name_and_makes_its_button() {
    let games = [app_pick::Row {
        id: "1001".into(),
        name: "Moss Keep".into(),
        line: String::new(),
    }];
    let found = games_found("moss", &games);
    assert_eq!(found[0].1.title, "Steam: Moss Keep");
    let Lead::Form(made) = &found[0].1.lead else {
        panic!("a press makes the button");
    };
    assert_eq!(made.label, "Moss Keep");
    assert_eq!(made.app.as_ref().expect("the app").target, "1001");
    assert!(games_found("orbit", &games).is_empty());
}

#[test]
fn record_go_live_and_mute_are_found_while_obs_is_on() {
    for (typed, title) in [
        ("record", "OBS: Start or stop recording"),
        ("go live", "OBS: Go live or stop"),
        ("mute", "OBS: Mute a source"),
    ] {
        let titles: Vec<String> = found(typed, &[Connection::Obs])
            .into_iter()
            .map(|(_, found)| found.title)
            .collect();
        assert!(
            titles.iter().any(|found| found == title),
            "{typed}: {titles:?}"
        );
    }
}

#[test]
fn a_voice_channel_is_found_by_its_name_and_its_server_is_its_line() {
    let rows = [app_pick::Row {
        id: "c1".into(),
        name: "Game night".into(),
        line: "Night Owls".into(),
    }];
    let found = channels_found("game", &rows);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].1.title, "Discord: Game night");
    assert_eq!(found[0].1.line, "Night Owls");
    assert!(channels_found("work", &rows).is_empty());
}

#[test]
fn an_ai_program_is_offered_only_when_it_is_on_and_found_on_this_pc() {
    let claude = |on, found| ChatProgram {
        name: "Claude Code",
        on,
        found,
        chats: 0,
    };
    let offered = |program| active_of(&[], &[program], true).contains(&Connection::Claude);
    assert!(offered(claude(true, Some(true))));
    assert!(!offered(claude(true, Some(false))));
    assert!(!offered(claude(true, None)), "the look has not finished");
    assert!(!offered(claude(false, Some(true))));
}
