//! The playback streams of one program (`pactl list sink-inputs`) as a level
//! button of a program finds them. Invented programs only; a recording is never
//! one of them.

use std::collections::HashMap;

use super::super::Proc;
use super::{SinkInput, sink_inputs_in};
use crate::programs::RunsAs;

fn proc_named(name: &str, parent: Option<u32>) -> Proc {
    Proc {
        names: vec![name.to_string()],
        args: Vec::new(),
        cgroup: String::new(),
        parent,
    }
}

/// A playback as `pactl list sink-inputs` writes it.
fn playback(index: u32, pid: Option<u32>, percent: u32, corked: bool) -> String {
    let mut text = format!(
        "Sink Input #{index}\n\tDriver: PipeWire\n\tCorked: {}\n\tVolume: front-left: {} /  {percent}% / -20.00 dB,   front-right: {} /  {percent}% / -20.00 dB\n\tBalance: 0.00\n\tProperties:\n",
        if corked { "yes" } else { "no" },
        percent * 655,
        percent * 655,
    );
    if let Some(pid) = pid {
        text.push_str(&format!("\t\tapplication.process.id = \"{pid}\"\n"));
    }
    text.push_str("\t\tapplication.name = \"Playback\"\n");
    text
}

fn lookup(processes: HashMap<u32, Proc>) -> impl Fn(u32) -> Option<Proc> {
    move |pid| processes.get(&pid).cloned()
}

fn spotify() -> RunsAs {
    RunsAs {
        names: vec!["spotify".to_string()],
        needs: Vec::new(),
        sandbox: None,
    }
}

#[test]
fn only_the_playing_streams_of_the_program_are_listed_with_their_levels() {
    let text = [
        playback(10, Some(100), 45, false),
        playback(11, Some(200), 80, false),
        playback(12, Some(100), 30, true),
        playback(13, Some(100), 60, false),
    ]
    .concat();
    let processes = HashMap::from([
        (100, proc_named("spotify", None)),
        (200, proc_named("firefox", None)),
    ]);
    let found = sink_inputs_in(&text, &lookup(processes), &spotify());
    assert_eq!(
        found,
        vec![
            SinkInput {
                id: 10,
                volume: Some(0.45)
            },
            SinkInput {
                id: 13,
                volume: Some(0.60)
            },
        ]
    );
}

#[test]
fn a_helper_started_by_the_program_counts_as_the_program() {
    let text = playback(21, Some(300), 50, false);
    let processes = HashMap::from([
        (300, proc_named("helper", Some(100))),
        (100, proc_named("spotify", None)),
    ]);
    let found = sink_inputs_in(&text, &lookup(processes), &spotify());
    assert_eq!(
        found,
        vec![SinkInput {
            id: 21,
            volume: Some(0.5)
        }]
    );
}

#[test]
fn a_stream_whose_process_is_not_known_is_not_the_programs() {
    let text = playback(31, None, 50, false);
    let found = sink_inputs_in(&text, &lookup(HashMap::new()), &spotify());
    assert!(found.is_empty(), "{found:?}");
}

#[test]
fn no_streams_is_an_empty_list() {
    assert!(sink_inputs_in("", &lookup(HashMap::new()), &spotify()).is_empty());
}

/// A process with the arguments it was started with.
fn started(name: &str, args: &[&str], parent: Option<u32>) -> Proc {
    Proc {
        args: args.iter().map(|arg| arg.to_string()).collect(),
        ..proc_named(name, parent)
    }
}

/// The program's command is written in small letters, its process and its sound
/// are not, and the sound comes from a helper without the program's arguments.
#[test]
fn a_program_is_found_without_regard_to_capitals_by_the_arguments_of_a_process_above() {
    let text = playback(41, Some(500), 70, false);
    let runs_as = crate::programs::runs_as(
        "/usr/bin/discord",
        &["--url".to_string(), "--".to_string()],
        None,
    );
    let processes = HashMap::from([
        (500, started("Discord", &["--type=renderer"], Some(400))),
        (400, started("Discord", &["--url", "--"], None)),
    ]);
    let found = sink_inputs_in(&text, &lookup(processes), &runs_as);
    assert_eq!(found.iter().map(|s| s.id).collect::<Vec<_>>(), [41]);
}

#[test]
fn a_child_several_steps_below_is_found_while_the_processes_between_have_its_name() {
    let text = playback(42, Some(1), 50, false);
    let chain = |steps: u32| {
        let mut processes: HashMap<u32, Proc> = (1..=steps)
            .map(|pid| (pid, proc_named("spotify", Some(pid + 1))))
            .collect();
        // Only the top one carries the argument that the program is known by.
        processes.insert(steps + 1, started("spotify", &["--own"], None));
        lookup(processes)
    };
    let needs = RunsAs {
        needs: vec!["--own".to_string()],
        ..spotify()
    };
    assert_eq!(sink_inputs_in(&text, &chain(1), &needs).len(), 1);
    assert_eq!(sink_inputs_in(&text, &chain(8), &needs).len(), 1);
    assert!(sink_inputs_in(&text, &chain(9), &needs).is_empty());
}

#[test]
fn a_program_started_by_another_is_not_that_other_program() {
    // A player started from an editor's terminal.
    let text = playback(43, Some(10), 50, false);
    let processes = HashMap::from([
        (10, proc_named("player", Some(11))),
        (11, proc_named("shell", Some(12))),
        (12, proc_named("editor", None)),
    ]);
    let editor = crate::programs::runs_as("editor", &[], None);
    assert!(sink_inputs_in(&text, &lookup(processes), &editor).is_empty());
}
