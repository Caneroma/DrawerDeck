//! One switch for each AI program on the window's handle: on at first, a switch on gives
//! the AI chats right to the devices known now, a switch off takes no right away, and the
//! switch is a choice of the chats connection.

mod common;

use common::{HostOptions, PrePairedDevice, start_harness};
use deck_host::connections::handle::Handle;
use deck_host::connections::{CHATS, chat_choice};
use deck_protocol::Scope;

async fn start() -> (common::Harness, Handle, String, String) {
    let harness = start_harness(HostOptions {
        pre_paired: Some(PrePairedDevice {
            name: "Phone".to_string(),
            public_key_der: common::DeviceCreds::generate().public_key_der,
            scopes: vec![Scope::ChatsRead, Scope::MacrosRead],
        }),
        also_paired: vec![PrePairedDevice {
            name: "Tablet".to_string(),
            public_key_der: common::DeviceCreds::generate().public_key_der,
            scopes: vec![Scope::MacrosRead],
        }],
        ..HostOptions::default()
    })
    .await;
    let phone = harness
        .pre_paired
        .as_ref()
        .expect("phone")
        .device_id
        .clone();
    let tablet = harness.also_paired[0].device_id.clone();
    let handle = Handle::new(harness.alerts.clone(), harness.admin.clone());
    (harness, handle, phone, tablet)
}

fn chats_right(harness: &common::Harness, id: &str) -> bool {
    harness
        .admin
        .paired_devices()
        .into_iter()
        .find(|d| d.id == id)
        .expect("device")
        .chats_read
}

#[tokio::test]
async fn every_program_is_on_at_first_but_codex_and_listed_in_its_order() {
    let (_harness, handle, _phone, _tablet) = start().await;
    let programs = handle.programs();
    let names: Vec<&str> = programs.iter().map(|p| p.name).collect();
    assert_eq!(names, ["Claude Code", "Codex", "OpenCode", "Antigravity"]);
    // Codex is off until it is switched on, also for a store made before it was offered.
    assert!(
        programs
            .iter()
            .all(|p| p.on == (p.name != "Codex") && p.chats == 0)
    );
}

#[tokio::test]
async fn a_program_switched_on_gives_the_chats_right_to_every_device_when_none_sees_them() {
    let (harness, handle, phone, tablet) = start().await;
    handle
        .set_device(CHATS, &phone, false)
        .expect("phone switched off");
    assert!(!chats_right(&harness, &phone) && !chats_right(&harness, &tablet));
    handle
        .set_program("Claude Code", true)
        .expect("switched on");
    assert!(chats_right(&harness, &phone) && chats_right(&harness, &tablet));
    let program = handle
        .programs()
        .into_iter()
        .find(|p| p.name == "Claude Code")
        .expect("program");
    assert!(program.on);
}

#[tokio::test]
async fn a_program_switched_on_keeps_a_device_switched_off_while_another_sees_the_chats() {
    let (harness, handle, phone, tablet) = start().await;
    assert!(chats_right(&harness, &phone) && !chats_right(&harness, &tablet));
    handle
        .set_program("Claude Code", true)
        .expect("switched on");
    assert!(
        !chats_right(&harness, &tablet),
        "a device the person switched off stays off"
    );
    assert!(chats_right(&harness, &phone));
}

#[tokio::test]
async fn a_program_switched_off_takes_no_right_away_not_even_the_last_one() {
    let (harness, handle, phone, tablet) = start().await;
    handle.set_program("OpenCode", false).expect("switched off");
    assert!(chats_right(&harness, &phone), "the right stays");
    assert!(!chats_right(&harness, &tablet));
    handle
        .set_program("Antigravity", false)
        .expect("switched off");
    handle
        .set_program("Claude Code", false)
        .expect("switched off");
    assert!(
        chats_right(&harness, &phone),
        "the last program off keeps the right"
    );
}

#[tokio::test]
async fn the_switch_is_a_choice_of_the_chats_and_is_listed_off() {
    let (_harness, handle, _phone, _tablet) = start().await;
    handle.set_program("OpenCode", false).expect("switched off");
    let chats = handle
        .list()
        .into_iter()
        .find(|c| c.id == CHATS)
        .expect("chats");
    let choice = chat_choice("OpenCode", "on");
    assert!(
        chats.choices.contains(&(choice.clone(), false)),
        "{choice} is off"
    );
    let program = handle
        .programs()
        .into_iter()
        .find(|p| p.name == "OpenCode")
        .expect("program");
    assert!(!program.on);
}

#[tokio::test]
async fn an_unknown_program_is_refused() {
    let (_harness, handle, _phone, _tablet) = start().await;
    assert!(handle.set_program("Notepad", true).is_err());
}
