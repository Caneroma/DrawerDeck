//! The programs that use a microphone now, as `mic_users_in` names them.
//! Each name must be one that `recordings_of` finds again: that is checked for
//! every answer, so that what the window stores is what the button later reads.
//! The programs here are invented; no program of a real PC stands in them.

use std::collections::HashMap;

use super::super::{Proc, Sources, recordings_of};
use super::{MicUser, mic_users_in};
use crate::programs::Program;
use crate::programs::running;

/// A recording as `pactl list source-outputs` writes it. `source` None leaves
/// its source line out.
fn stream(
    index: u32,
    client: u32,
    source: Option<u32>,
    corked: bool,
    props: &[(&str, &str)],
) -> String {
    let mut text = format!(
        "Source Output #{index}\n\tDriver: protocol-native.c\n\tOwner Module: 9\n\tClient: {client}\n"
    );
    if let Some(source) = source {
        text.push_str(&format!("\tSource: {source}\n"));
    }
    text.push_str(&format!(
        "\tCorked: {}\n\tMute: no\n\tProperties:\n",
        if corked { "yes" } else { "no" }
    ));
    for (key, value) in props {
        text.push_str(&format!("\t\t{key} = \"{value}\"\n"));
    }
    text.push_str("\tFormats:\n\t\tpcm\n");
    text
}

/// A client as `pactl list clients` writes it.
fn client(index: u32, props: &[(&str, &str)]) -> String {
    let mut text =
        format!("Client #{index}\n\tDriver: protocol-native.c\n\tOwner Module: 9\n\tProperties:\n");
    for (key, value) in props {
        text.push_str(&format!("\t\t{key} = \"{value}\"\n"));
    }
    text
}

/// A fake `/proc`: each process's id, names and parent.
fn processes(list: &[(u32, &[&str], Option<u32>)]) -> impl Fn(u32) -> Option<Proc> + use<> {
    let table: HashMap<u32, Proc> = list
        .iter()
        .map(|(pid, names, parent)| {
            (
                *pid,
                Proc {
                    names: names.iter().map(|name| name.to_string()).collect(),
                    args: Vec::new(),
                    cgroup: String::new(),
                    parent: *parent,
                },
            )
        })
        .collect();
    move |pid| table.get(&pid).cloned()
}

/// A listed program: what a button starts it with.
fn program(command: &str, args: &[&str]) -> Program {
    let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
    Program {
        runs_as: running::runs_as(command, &args, None),
        command: command.into(),
        args,
        ..Program::default()
    }
}

fn user(name: &str, program: Option<usize>) -> MicUser {
    MicUser {
        name: name.to_string(),
        program,
    }
}

/// Each answer is found again by its name: the recording it came from still counts.
fn recognised_again(
    streams: &str,
    clients: Option<&str>,
    lookup: &dyn Fn(u32) -> Option<Proc>,
    found: &[MicUser],
) {
    for found in found {
        assert!(
            !recordings_of(streams, clients, lookup, &found.name).is_empty(),
            "the name {:?} is not found again",
            found.name
        );
    }
}

#[test]
fn a_recording_by_a_listed_program_is_named_with_its_entry() {
    let streams = stream(1, 40, Some(4), false, &[("application.process.id", "7001")]);
    let lookup = processes(&[(7001, &["dictation-tool"], None)]);
    let programs = [program("other-tool", &[]), program("dictation-tool", &[])];
    let found = mic_users_in(&streams, None, &lookup, &programs, &Sources::default());
    assert_eq!(found, [user("dictation-tool", Some(1))]);
    recognised_again(&streams, None, &lookup, &found);
}

#[test]
fn a_recording_by_a_program_not_in_the_list_is_named_by_its_process() {
    let streams = stream(1, 40, Some(4), false, &[("application.process.id", "7001")]);
    let lookup = processes(&[(7001, &["dictation-tool"], None)]);
    let found = mic_users_in(&streams, None, &lookup, &[], &Sources::default());
    assert_eq!(found, [user("dictation-tool", None)]);
    recognised_again(&streams, None, &lookup, &found);
}

#[test]
fn a_name_cut_by_the_kernel_is_stored_in_full_and_found_again() {
    let streams = stream(1, 40, Some(4), false, &[("application.process.id", "7006")]);
    // The kernel's short name, and the file name of the same process.
    let lookup = processes(&[(7006, &["long-dictation-", "long-dictation-tool"], None)]);
    let found = mic_users_in(&streams, None, &lookup, &[], &Sources::default());
    assert_eq!(found, [user("long-dictation-tool", None)]);
    recognised_again(&streams, None, &lookup, &found);
    // Only the short name is known: it is stored as it is.
    let lookup = processes(&[(7006, &["long-dictation-"], None)]);
    let found = mic_users_in(&streams, None, &lookup, &[], &Sources::default());
    assert_eq!(found, [user("long-dictation-", None)]);
    recognised_again(&streams, None, &lookup, &found);
}

#[test]
fn a_listed_program_whose_name_is_cut_is_found_by_the_cut_name() {
    let streams = stream(1, 40, Some(4), false, &[("application.process.id", "7006")]);
    let lookup = processes(&[(7006, &["long-dictation-"], None)]);
    let programs = [program("long-dictation-tool", &[])];
    let found = mic_users_in(&streams, None, &lookup, &programs, &Sources::default());
    assert_eq!(found, [user("long-dictation-", Some(0))]);
    recognised_again(&streams, None, &lookup, &found);
}

#[test]
fn a_program_started_by_a_wrapper_is_named_by_itself_and_a_listed_wrapper_by_its_name() {
    let streams = stream(1, 40, Some(4), false, &[("application.process.id", "7003")]);
    let lookup = processes(&[
        (7003, &["dictation-tool"], Some(7004)),
        (7004, &["wrapper-script"], None),
    ]);
    let found = mic_users_in(&streams, None, &lookup, &[], &Sources::default());
    assert_eq!(found, [user("dictation-tool", None)]);
    recognised_again(&streams, None, &lookup, &found);
    // The wrapper is the listed program: its name is the one that is stored.
    let programs = [program("wrapper-script", &[])];
    let found = mic_users_in(&streams, None, &lookup, &programs, &Sources::default());
    assert_eq!(found, [user("wrapper-script", Some(0))]);
    recognised_again(&streams, None, &lookup, &found);
}

#[test]
fn a_program_that_runs_from_a_file_outside_the_list_is_named_by_the_file() {
    // An AppImage: the command name differs from the file the person knows.
    let streams = stream(1, 40, Some(4), false, &[("application.process.id", "7008")]);
    let lookup = processes(&[(7008, &["sketch-bin", "Sketch-1.AppImage"], None)]);
    let found = mic_users_in(&streams, None, &lookup, &[], &Sources::default());
    assert_eq!(found, [user("Sketch-1.AppImage", None)]);
    recognised_again(&streams, None, &lookup, &found);
}

#[test]
fn a_helper_of_a_listed_program_is_shown_as_that_program() {
    let streams = stream(1, 40, Some(4), false, &[("application.process.id", "7020")]);
    let lookup = processes(&[
        (7020, &["helper-tool"], Some(7021)),
        (7021, &["launcher-app"], None),
    ]);
    let programs = [program("launcher-app", &[])];
    let found = mic_users_in(&streams, None, &lookup, &programs, &Sources::default());
    assert_eq!(found, [user("launcher-app", Some(0))]);
    recognised_again(&streams, None, &lookup, &found);
}

#[test]
fn a_recording_whose_id_is_only_on_its_client_is_found_by_that_id() {
    let streams = stream(
        1,
        40,
        Some(4),
        false,
        &[("application.name", "dictation-tool")],
    );
    let clients = client(40, &[("application.process.id", "7030")]);
    let lookup = processes(&[(7030, &["dictation-tool"], None)]);
    let found = mic_users_in(&streams, Some(&clients), &lookup, &[], &Sources::default());
    assert_eq!(found, [user("dictation-tool", None)]);
    recognised_again(&streams, Some(&clients), &lookup, &found);
}

#[test]
fn a_recording_with_no_id_is_named_by_its_own_name() {
    let streams = stream(
        1,
        40,
        Some(4),
        false,
        &[("application.name", "dictation-tool")],
    );
    let lookup = processes(&[]);
    let programs = [program("dictation-tool", &[])];
    let found = mic_users_in(&streams, None, &lookup, &programs, &Sources::default());
    assert_eq!(found, [user("dictation-tool", Some(0))]);
    recognised_again(&streams, None, &lookup, &found);
    let found = mic_users_in(&streams, None, &lookup, &[], &Sources::default());
    assert_eq!(found, [user("dictation-tool", None)]);
}

#[test]
fn a_paused_recording_and_one_of_the_pcs_own_output_are_no_program() {
    let lookup = processes(&[(7001, &["dictation-tool"], None)]);
    let paused = stream(1, 40, Some(4), true, &[("application.process.id", "7001")]);
    assert!(mic_users_in(&paused, None, &lookup, &[], &Sources::default()).is_empty());
    let monitor = stream(1, 40, Some(3), false, &[("application.process.id", "7001")]);
    let sources = Sources {
        names: Some(HashMap::from([(3, "speakers.monitor".to_string())])),
        monitors: None,
    };
    assert!(mic_users_in(&monitor, None, &lookup, &[], &sources).is_empty());
}

#[test]
fn a_program_with_two_recordings_is_one_entry_and_the_entries_keep_their_order() {
    let streams = format!(
        "{}{}{}",
        stream(1, 40, Some(4), false, &[("application.process.id", "7001")]),
        stream(2, 41, Some(4), false, &[("application.process.id", "7001")]),
        stream(3, 42, Some(4), false, &[("application.process.id", "7010")]),
    );
    let lookup = processes(&[
        (7001, &["dictation-tool"], None),
        (7010, &["call-tool"], None),
    ]);
    let programs = [program("call-tool", &[]), program("dictation-tool", &[])];
    let found = mic_users_in(&streams, None, &lookup, &programs, &Sources::default());
    assert_eq!(
        found,
        [user("dictation-tool", Some(1)), user("call-tool", Some(0))]
    );
    recognised_again(&streams, None, &lookup, &found);
}

#[test]
fn a_recording_whose_process_has_ended_is_no_program() {
    let streams = stream(1, 40, Some(4), false, &[("application.process.id", "7009")]);
    let lookup = processes(&[]);
    assert!(mic_users_in(&streams, None, &lookup, &[], &Sources::default()).is_empty());
}

#[test]
fn what_plays_now_is_listed_as_the_program_a_volume_would_be_for() {
    let playback = |index: u32, pid: u32, corked: &str| {
        format!(
            "Sink Input #{index}\n\tDriver: PipeWire\n\tCorked: {corked}\n\tProperties:\n\t\tapplication.process.id = \"{pid}\"\n\t\tapplication.name = \"Sketch Sound\"\n"
        )
    };
    let text = [
        playback(1, 100, "no"),
        // A second stream of the same program, and one that is paused.
        playback(2, 100, "no"),
        playback(3, 200, "yes"),
        // A program that is in no list.
        playback(4, 300, "no"),
        // One that only runs others: nothing would find it again.
        playback(5, 400, "no"),
    ]
    .concat();
    let lookup = processes(&[
        (100, &["made-player"], None),
        (200, &["paused-player"], None),
        (300, &["sketch-bin"], None),
        (400, &["java"], None),
    ]);
    let programs = [Program {
        name: "Made Player".into(),
        ..program("made-player", &[])
    }];
    let found = super::playing_in(&text, None, &lookup, &programs);
    let found: Vec<(&str, &str)> = found
        .iter()
        .map(|p| (p.name.as_str(), p.command.as_str()))
        .collect();
    assert_eq!(
        found,
        [
            ("Made Player", "made-player"),
            ("Sketch Sound", "sketch-bin")
        ]
    );
}

/// DrawerDeck's own mic level is a recording of the PC's own process, not a program that uses the mic.
#[test]
fn drawerdeck_own_mic_level_is_no_program_that_uses_the_mic() {
    let streams = stream(
        1,
        40,
        Some(4),
        false,
        &[
            ("application.name", "DrawerDeck"),
            ("media.name", "Mic level"),
            ("application.process.id", "7100"),
        ],
    );
    let lookup = processes(&[(7100, &["deck-host"], None)]);
    let programs = [program("deck-host", &[])];
    let found = mic_users_in(&streams, None, &lookup, &programs, &Sources::default());
    assert!(found.is_empty(), "no user: {found:?}");
    let recorded = recordings_of(&streams, None, &lookup, "deck-host");
    assert!(
        recorded.is_empty(),
        "no recording of the program: {recorded:?}"
    );
}
