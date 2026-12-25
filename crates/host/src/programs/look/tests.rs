use super::*;

fn seen(way: Way, program: Option<usize>, name: &str) -> Seen {
    Seen {
        way,
        program,
        name: name.into(),
        shown: name.into(),
        since_ms: 1_000,
        command: String::new(),
        args: Vec::new(),
    }
}

fn look(seen: Vec<Seen>) -> Look {
    Look {
        seen,
        unread: Vec::new(),
    }
}

fn rec(name: &str) -> Seen {
    seen(Way::Records, None, name)
}

fn started(program: usize, name: &str) -> Seen {
    seen(Way::Running, Some(program), name)
}

fn one(verdict: Verdict) -> Seen {
    match verdict {
        Verdict::One(seen) => seen,
        other => panic!("expected one, got {other:?}"),
    }
}

#[test]
fn a_dictation_started_by_its_keys_is_the_one_program_that_records() {
    let before = look(vec![]);
    let during = [look(vec![rec("dictation")]), look(vec![rec("dictation")])];
    let after = look(vec![]);
    let found = one(compare(&before, &during, &after));
    assert_eq!(found.way, Way::Records);
    assert_eq!(found.name, "dictation");
}

#[test]
fn a_recording_wins_over_the_program_that_was_started_for_it() {
    let before = look(vec![]);
    let during = [
        look(vec![started(1, "dictation"), rec("dictation")]),
        look(vec![started(1, "dictation"), rec("dictation")]),
    ];
    let found = one(compare(
        &before,
        &during,
        &look(vec![started(1, "dictation")]),
    ));
    assert_eq!(found.way, Way::Records);
    assert_eq!(found.program, None);
}

#[test]
fn a_call_with_mic_and_camera_is_one_program_counted_once_by_its_better_way() {
    let during = [
        look(vec![rec("call"), seen(Way::Camera, Some(3), "call")]),
        look(vec![rec("call"), seen(Way::Camera, Some(3), "call")]),
    ];
    let found = one(compare(&look(vec![]), &during, &look(vec![])));
    assert_eq!(found.way, Way::Records);
    assert_eq!(found.name, "call");
}

#[test]
fn a_recorder_that_always_runs_and_shows_nothing_is_no_candidate() {
    let before = look(vec![rec("recorder")]);
    let during = [look(vec![rec("recorder")]), look(vec![rec("recorder")])];
    let after = look(vec![rec("recorder")]);
    assert_eq!(compare(&before, &during, &after), Verdict::Nothing);
}

#[test]
fn a_vpn_that_is_a_listed_program_and_runs_is_the_one() {
    let during = [look(vec![started(2, "vpn")]), look(vec![started(2, "vpn")])];
    let found = one(compare(&look(vec![]), &during, &look(vec![])));
    assert_eq!(found.way, Way::Running);
    assert_eq!(found.program, Some(2));
}

#[test]
fn a_player_that_plays_sound_is_the_one_when_nothing_else_changed() {
    let play = seen(Way::Plays, None, "player");
    let during = [look(vec![play.clone()]), look(vec![play])];
    let found = one(compare(&look(vec![]), &during, &look(vec![])));
    assert_eq!(found.way, Way::Plays);
    assert_eq!(found.name, "player");
}

#[test]
fn two_programs_that_change_at_the_same_time_are_both_named() {
    let during = [
        look(vec![rec("first"), rec("second")]),
        look(vec![rec("first"), rec("second")]),
    ];
    match compare(&look(vec![]), &during, &look(vec![])) {
        Verdict::Several(found) => {
            let names: Vec<&str> = found.iter().map(|seen| seen.name.as_str()).collect();
            assert_eq!(names, ["first", "second"]);
        }
        other => panic!("expected several, got {other:?}"),
    }
}

#[test]
fn nothing_that_changes_is_nothing() {
    let quiet = look(vec![]);
    assert_eq!(
        compare(&quiet, &[look(vec![]), look(vec![])], &quiet),
        Verdict::Nothing
    );
}

#[test]
fn a_program_that_was_on_before_is_no_candidate_when_it_is_still_on() {
    let before = look(vec![started(1, "tool")]);
    let during = [
        look(vec![started(1, "tool")]),
        look(vec![started(1, "tool")]),
    ];
    assert_eq!(
        compare(&before, &during, &look(vec![started(1, "tool")])),
        Verdict::Nothing
    );
}

#[test]
fn a_program_that_was_turned_off_too_early_to_be_seen_twice_is_no_candidate() {
    let during = [look(vec![]), look(vec![rec("late")]), look(vec![])];
    assert_eq!(
        compare(&look(vec![]), &during, &look(vec![])),
        Verdict::Nothing
    );
}

#[test]
fn a_program_still_on_after_the_change_is_no_candidate() {
    let during = [look(vec![rec("kept")]), look(vec![rec("kept")])];
    assert_eq!(
        compare(&look(vec![]), &during, &look(vec![rec("kept")])),
        Verdict::Nothing
    );
}

#[test]
fn a_helper_that_comes_and_goes_within_the_watching_is_no_candidate() {
    let during = [
        look(vec![]),
        look(vec![seen(Way::Running, None, "helper")]),
        look(vec![]),
    ];
    assert_eq!(
        compare(&look(vec![]), &during, &look(vec![])),
        Verdict::Nothing
    );
}

#[test]
fn a_notification_sound_is_no_candidate() {
    let during = [
        look(vec![]),
        look(vec![seen(Way::Plays, None, "notify")]),
        look(vec![seen(Way::Plays, None, "notify")]),
        look(vec![]),
    ];
    let found = one(compare(&look(vec![]), &during, &look(vec![])));
    assert_eq!(found.name, "notify", "two looks one after the other count");
    let short = [
        look(vec![]),
        look(vec![seen(Way::Plays, None, "notify")]),
        look(vec![]),
    ];
    assert_eq!(
        compare(&look(vec![]), &short, &look(vec![])),
        Verdict::Nothing
    );
}

#[test]
fn an_unlisted_program_that_runs_ranks_below_a_listed_one() {
    let during = [
        look(vec![
            started(0, "listed"),
            seen(Way::Running, None, "desktop-part"),
        ]),
        look(vec![
            started(0, "listed"),
            seen(Way::Running, None, "desktop-part"),
        ]),
    ];
    let found = one(compare(&look(vec![]), &during, &look(vec![])));
    assert_eq!(found.program, Some(0));
}

#[test]
fn a_program_that_plays_sound_ranks_below_one_that_runs() {
    let during = [
        look(vec![
            seen(Way::Plays, None, "player"),
            seen(Way::Running, None, "tool"),
        ]),
        look(vec![
            seen(Way::Plays, None, "player"),
            seen(Way::Running, None, "tool"),
        ]),
    ];
    let found = one(compare(&look(vec![]), &during, &look(vec![])));
    assert_eq!(found.name, "tool");
}

#[test]
fn a_way_the_sound_server_cannot_be_read_in_gives_no_candidate_from_it() {
    let unread = Look {
        seen: vec![rec("dictation")],
        unread: vec![Way::Records],
    };
    let during = [unread.clone(), unread];
    assert_eq!(
        compare(&look(vec![]), &during, &look(vec![])),
        Verdict::Nothing
    );
    let readable = Look {
        seen: vec![rec("dictation")],
        unread: vec![Way::Camera],
    };
    let during = [readable.clone(), readable];
    assert_eq!(
        one(compare(&look(vec![]), &during, &look(vec![]))).name,
        "dictation",
        "the same look with the sound server read is one candidate"
    );
}

#[test]
fn a_way_unread_in_a_look_outside_the_two_that_show_it_does_not_stop_the_candidate() {
    let late_unread = Look {
        seen: Vec::new(),
        unread: vec![Way::Records],
    };
    let during = [
        look(vec![rec("dictation")]),
        look(vec![rec("dictation")]),
        late_unread,
    ];
    assert_eq!(
        one(compare(&look(vec![]), &during, &look(vec![]))).name,
        "dictation",
        "only the two looks that show the program and the looks before and after must read the way"
    );
}

#[test]
fn a_way_unread_before_the_change_names_no_program_from_that_way_but_others_still_count() {
    let before = Look {
        seen: Vec::new(),
        unread: vec![Way::Records],
    };
    let during = [
        look(vec![rec("dictation"), started(0, "tool")]),
        look(vec![rec("dictation"), started(0, "tool")]),
    ];
    assert_eq!(
        one(compare(&before, &during, &look(vec![]))).name,
        "tool",
        "the recording cannot be known to be new when its way was not read before the change"
    );
}

#[test]
fn a_look_that_reads_no_way_at_all_cannot_be_compared() {
    let all = vec![Way::Records, Way::Camera, Way::Running, Way::Plays];
    assert!(!readable(&Look {
        seen: Vec::new(),
        unread: all,
    }));
    assert!(readable(&Look {
        seen: Vec::new(),
        unread: vec![Way::Records],
    }));
}

#[test]
fn a_program_seen_in_two_looks_while_the_change_goes_on_has_appeared_before_the_look_after() {
    let before = look(vec![]);
    let during = [look(vec![rec("dictation")]), look(vec![rec("dictation")])];
    let found = appeared(&before, &during);
    assert_eq!(found.len(), 1, "seen twice, not before: it has appeared");
    assert_eq!(found[0].name, "dictation");
    assert!(
        appeared(&before, &during[..1]).is_empty(),
        "one look alone is not yet a change"
    );
    assert!(
        appeared(&look(vec![rec("dictation")]), &during).is_empty(),
        "what was there before is no change"
    );
}

#[test]
fn a_program_that_is_the_same_in_two_looks_is_the_same_program_and_a_way_is_not() {
    let camera = seen(Way::Camera, None, "dictation");
    assert!(same_program(&rec("dictation"), &rec("dictation")));
    assert!(!same_program(&rec("dictation"), &camera));
}

#[test]
fn a_look_of_one_moment_is_not_enough_to_name_anything() {
    let during = [look(vec![rec("only")])];
    assert_eq!(
        compare(&look(vec![]), &during, &look(vec![])),
        Verdict::Nothing
    );
}

#[cfg(target_os = "linux")]
mod reading {
    use super::super::tasks::{Task, camera_users, read_tasks, running_users};
    use super::super::*;
    use crate::programs::records::Proc;
    use crate::programs::{MicUser, Program};
    use std::path::{Path, PathBuf};

    fn task(pid: u32, parent: Option<u32>, names: &[&str], started_ms: u64) -> Task {
        Task {
            pid,
            proc: Proc {
                names: names.iter().map(|n| n.to_string()).collect(),
                args: Vec::new(),
                cgroup: String::new(),
                parent,
            },
            started_ms,
            video: false,
        }
    }

    fn listed(name: &str, command: &str) -> Program {
        Program {
            name: name.into(),
            command: command.into(),
            runs_as: crate::programs::RunsAs {
                names: vec![command.into()],
                ..Default::default()
            },
            ..Program::default()
        }
    }

    #[test]
    fn a_helper_of_a_listed_program_counts_as_that_program_and_only_once() {
        let programs = [listed("Tunnel", "tunnel")];
        let tasks = [
            task(10, Some(1), &["tunnel"], 5_000),
            task(11, Some(10), &["tunnel-helper"], 6_000),
            task(12, Some(11), &["tunnel-helper"], 7_000),
        ];
        let running = running_users(&tasks, &programs, 99);
        assert_eq!(running.len(), 1, "{running:?}");
        assert_eq!(running[0].0.program, Some(0));
        assert_eq!(running[0].1, 5_000, "since its oldest process");
    }

    #[test]
    fn a_program_that_is_not_in_the_list_is_told_by_its_name_and_the_desktop_is_no_exception() {
        let tasks = [
            task(20, Some(1), &["desktop-part"], 3_000),
            task(21, Some(1), &["sh"], 3_000),
        ];
        let running = running_users(&tasks, &[], 99);
        let names: Vec<(&str, Option<usize>)> = running
            .iter()
            .map(|(user, _)| (user.name.as_str(), user.program))
            .collect();
        assert_eq!(
            names,
            [("desktop-part", None)],
            "a runner that says nothing is left out"
        );
    }

    #[test]
    fn drawerdeck_itself_never_appears_among_the_running_programs() {
        let tasks = [
            task(30, Some(1), &["deck-host"], 1_000),
            task(31, Some(30), &["tunnel"], 2_000),
            task(40, Some(1), &["tool"], 1_000),
        ];
        let running = running_users(&tasks, &[], 30);
        let names: Vec<&str> = running.iter().map(|(user, _)| user.name.as_str()).collect();
        assert_eq!(names, ["tunnel", "tool"]);
        assert!(running_users(&tasks[..1], &[], 30).is_empty());
    }

    #[test]
    fn every_name_this_app_has_run_under_is_its_own() {
        // The current name, the names earlier releases ran under, the GUI program's name,
        // and Windows' capitals and `.exe` ending.
        for own in [
            "drawerdeck",
            "deck-host",
            "deck-desktop",
            "DrawerDeck",
            "DeckHost",
        ] {
            let tasks = [task(30, Some(1), &[own], 1_000)];
            assert!(running_users(&tasks, &[], 99).is_empty(), "{own}");
        }
    }

    #[test]
    fn a_program_with_a_camera_open_is_a_camera_user_and_one_without_is_not() {
        let programs = [listed("Call", "call")];
        let mut tasks = [
            task(50, Some(1), &["call"], 1_000),
            task(51, Some(1), &["other"], 1_000),
        ];
        tasks[0].video = true;
        let users = camera_users(&tasks, &programs, 99);
        assert_eq!(users.len(), 1, "{users:?}");
        assert_eq!(users[0].program, Some(0));
        assert_eq!(users[0].name, "call");
    }

    #[test]
    fn the_processes_of_the_user_are_read_with_their_parents_and_start_times_and_camera_devices() {
        let dir = tempfile::tempdir().expect("a folder");
        let proc: PathBuf = dir.path().join("proc");
        std::fs::create_dir_all(proc.join("self")).expect("self");
        std::fs::write(proc.join("stat"), "cpu 1 2 3\nbtime 1000\n").expect("stat");
        let folder = |pid: u32, comm: &str, state: char, ppid: u32| {
            let folder = proc.join(pid.to_string());
            std::fs::create_dir_all(folder.join("fd")).expect("fd");
            std::fs::write(folder.join("comm"), format!("{comm}\n")).expect("comm");
            std::fs::write(folder.join("cmdline"), comm).expect("cmdline");
            let rest = format!("{ppid} {}7 0 0\n", "0 ".repeat(17));
            std::fs::write(
                folder.join("stat"),
                format!("{pid} ({comm}) {state} {rest}"),
            )
            .expect("stat");
            folder
        };
        let call = folder(60, "call", 'S', 1);
        folder(61, "dead", 'Z', 1);
        let video = call.join("fd").join("3");
        let _ = std::fs::remove_file(&video);
        std::os::unix::fs::symlink("/dev/video0", &video).expect("camera link");
        let read = read_tasks(&proc).expect("the processes");
        let call_task = read.iter().find(|t| t.pid == 60).expect("call");
        assert_eq!(call_task.proc.parent, Some(1));
        assert!(call_task.video);
        assert!(
            read.iter().all(|t| t.pid != 61),
            "a process that ended is not one"
        );
        assert_eq!(
            call_task.started_ms,
            1_000 * 1000 + 7 * 1000 / super::super::tasks::ticks()
        );
        let _ = MicUser {
            name: String::new(),
            program: None,
        };
        assert!(read_tasks(Path::new("/nothing/here")).is_none());
    }

    #[test]
    fn a_paused_playback_is_no_player_and_a_playing_one_is_traced_by_its_client() {
        let playbacks = "Sink Input #4\n\tClient: 2\n\tSink: 0\n\tCorked: yes\n\tProperties:\n\t\tapplication.process.id = \"500\"\n\nSink Input #5\n\tClient: 2\n\tSink: 0\n\tCorked: no\n\tProperties:\n\t\tapplication.name = \"x\"\n";
        let clients = "Client #2\n\tProperties:\n\t\tapplication.process.id = \"600\"\n";
        let tasks = [
            task(500, Some(1), &["paused"], 1_000),
            task(600, Some(1), &["player"], 1_000),
        ];
        let lookup = super::super::tasks::lookup_of(&tasks);
        let found = crate::programs::records::mic_users::playbacks_in(
            playbacks,
            Some(clients),
            &|pid| lookup.get(&pid).cloned(),
            &[],
        );
        assert_eq!(
            found,
            [MicUser {
                name: "player".into(),
                program: None
            }]
        );
    }

    #[test]
    fn the_assembled_look_names_each_way_and_says_which_one_is_unread() {
        let programs = [listed("Notes", "notes")];
        let user = MicUser {
            name: "notes".into(),
            program: Some(0),
        };
        let look = assemble(
            7_000,
            &programs,
            Some(vec![(user.clone(), 4_000)]),
            None,
            Some(vec![user.clone()]),
            Some(vec![MicUser {
                name: "desktop-part".into(),
                program: None,
            }]),
        );
        assert_eq!(look.unread, [Way::Records]);
        let running = look
            .seen
            .iter()
            .find(|s| s.way == Way::Running)
            .expect("running");
        assert_eq!(running.shown, "Notes");
        assert_eq!(running.command, "notes");
        assert_eq!(running.since_ms, 4_000);
        let camera = look
            .seen
            .iter()
            .find(|s| s.way == Way::Camera)
            .expect("camera");
        assert_eq!(camera.since_ms, 7_000, "a camera is since the look");
        let plays = look
            .seen
            .iter()
            .find(|s| s.way == Way::Plays)
            .expect("plays");
        assert!(!plays.listed());
        assert!(
            plays.command.is_empty() && plays.args.is_empty(),
            "only a running program has a command"
        );
    }
}

#[cfg(target_os = "linux")]
#[test]
#[ignore = "times one look over this PC's processes; only reads /proc"]
fn one_look_over_this_pcs_processes_is_timed() {
    let own = std::process::id();
    let started = std::time::Instant::now();
    let tasks = super::tasks::read_tasks(std::path::Path::new("/proc")).expect("/proc is read");
    let running = super::tasks::running_users(&tasks, &[], own);
    let cameras = super::tasks::camera_users(&tasks, &[], own);
    let took = started.elapsed();
    eprintln!(
        "processes {} running {} cameras {} took {:?}",
        tasks.len(),
        running.len(),
        cameras.len(),
        took
    );
}

#[cfg(target_os = "linux")]
#[test]
#[ignore = "times one look over 400 pretended processes; writes only in a temporary folder"]
fn one_look_over_400_processes_is_timed() {
    let dir = tempfile::tempdir().expect("a folder");
    let proc = dir.path().join("proc");
    std::fs::create_dir_all(proc.join("self")).expect("self");
    std::fs::write(proc.join("stat"), "cpu 1 2 3\nbtime 1000\n").expect("stat");
    for pid in 1..=400u32 {
        let folder = proc.join(pid.to_string());
        std::fs::create_dir_all(folder.join("fd")).expect("fd");
        std::fs::write(folder.join("comm"), format!("tool-{}\n", pid % 40)).expect("comm");
        std::fs::write(folder.join("cmdline"), format!("tool-{} --run", pid % 40))
            .expect("cmdline");
        let rest = format!("{} {}7 0 0\n", pid / 2, "0 ".repeat(17));
        std::fs::write(
            folder.join("stat"),
            format!("{pid} (tool-{}) S {rest}", pid % 40),
        )
        .expect("stat");
    }
    let started = std::time::Instant::now();
    let tasks = super::tasks::read_tasks(&proc).expect("the pretended processes");
    let running = super::tasks::running_users(&tasks, &[], 0);
    let cameras = super::tasks::camera_users(&tasks, &[], 0);
    let took = started.elapsed();
    eprintln!(
        "pretended processes {} running {} cameras {} took {:?}",
        tasks.len(),
        running.len(),
        cameras.len(),
        took
    );
}

#[test]
fn a_candidate_is_stored_in_the_way_that_finds_it_again() {
    use crate::macros::When;
    let mut running = started(2, "Tunnel");
    running.command = "tunnel".into();
    running.args = vec!["--quiet".into()];
    assert_eq!(
        when_of(&running),
        When::Running {
            command: "tunnel".into(),
            args: vec!["--quiet".into()]
        }
    );
    assert_eq!(
        when_of(&rec("dictation")),
        When::Records {
            program: "dictation".into()
        }
    );
    assert_eq!(
        when_of(&seen(Way::Camera, Some(1), "call")),
        When::Camera {
            program: "call".into()
        }
    );
    assert_eq!(
        when_of(&seen(Way::Plays, None, "player")),
        When::Plays {
            program: "player".into()
        }
    );
}
