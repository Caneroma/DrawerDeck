//! The recordings of one program that count as a microphone, each with its id and
//! whether it is muted. A program is found by its processes, as `mic_users` finds
//! it, and a recording of the PC's own output (a monitor) is no microphone. Only
//! recordings are ever muted here: a source is the microphone itself and is never
//! touched. Nothing here is logged or sent to a device.

#[cfg(target_os = "linux")]
use std::time::Duration;

use serde::{Deserialize, Serialize};

use super::super::running::{self, Process};
use super::{Block, Proc, Sources, blocks, is_own_level, line_of, prop, same_name, stream_pid};
#[cfg(target_os = "linux")]
use super::{linux_process, needs_monitors, pactl, parse_monitors, parse_short_sources, pid_of};
use crate::programs::RunsAs;

/// One recording of a program that counts as a microphone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Capture {
    /// The sound server's index of the recording.
    pub id: u64,
    pub muted: bool,
    /// The properties the sound server keys the recording's mute by; none where it keeps no such memory.
    pub memory: Option<Memory>,
}

/// The recordings of the program `runs_as` that are not paused and read from a
/// microphone, as `pactl list source-outputs` writes them. `clients` is `pactl list
/// clients`, when it was read. None when a recording of the program names no
/// source: then whether it reads the PC's own output cannot be told, so nothing
/// is claimed and nothing is muted.
pub fn captures_in(
    streams: &str,
    clients: Option<&str>,
    lookup: &dyn Fn(u32) -> Option<Proc>,
    runs_as: &RunsAs,
    sources: &Sources,
) -> Option<Vec<Capture>> {
    let clients = clients
        .map(|text| blocks(text, "Client #"))
        .unwrap_or_default();
    let mut found = Vec::new();
    for stream in blocks(streams, "Source Output #") {
        if stream.corked || is_own_level(&stream) || !runs(&stream, &clients, lookup, runs_as) {
            continue;
        }
        // A source that is not known, or whose kind is not known, is not guessed at.
        let index = stream.source?;
        let name = sources.names.as_ref()?.get(&index)?;
        if name.ends_with(".monitor") {
            continue;
        }
        if *sources.monitors.as_ref()?.get(&index)? {
            continue;
        }
        found.push(Capture {
            id: u64::from(stream.index?),
            muted: stream.muted,
            memory: memory_of(&stream),
        });
    }
    Some(found)
}

/// The properties that the sound server keys a recording's mute by, as the
/// recording itself says them. None when the recording names no client.
fn memory_of(stream: &Block) -> Option<Memory> {
    let client = prop(stream, "application.name").or_else(|| prop(stream, "media.name"))?;
    Some(Memory {
        client: client.to_string(),
        id: prop(stream, "application.id").map(str::to_string),
        role: prop(stream, "media.role").map(str::to_string),
        media: prop(stream, "media.name").map(str::to_string),
    })
}

/// The most bytes of one property that a clearing recording is given.
const MAX_PROPERTY_BYTES: usize = 256;

/// What the sound server remembers of a program's recording's mute: a recording
/// that starts with the same properties is muted from the start. Only the
/// properties of the program's own recording are kept, and they are never logged.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Memory {
    /// The client name of the recording (`application.name`).
    pub client: String,
    pub id: Option<String>,
    pub role: Option<String>,
    pub media: Option<String>,
}

impl Memory {
    /// The arguments of a recording of the PC's own output that carries these
    /// properties, one argument each. None when a property is empty, longer than
    /// 256 bytes or has a control character: nothing is run then.
    pub fn parec_args(&self) -> Option<Vec<String>> {
        let mut args = vec![format!("--client-name={}", checked(&self.client)?)];
        for (key, value) in [
            ("application.id", &self.id),
            ("media.role", &self.role),
            ("media.name", &self.media),
        ] {
            if let Some(value) = value {
                args.push(format!("--property={key}={}", checked(value)?));
            }
        }
        args.push("--device=@DEFAULT_MONITOR@".to_string());
        Some(args)
    }
}

/// A property as a single argument may carry it.
fn checked(value: &str) -> Option<&str> {
    let fine = !value.is_empty()
        && value.len() <= MAX_PROPERTY_BYTES
        && !value.chars().any(char::is_control);
    fine.then_some(value)
}

/// Whether the recording is made by the program: by its process or the one that
/// started it, or, when the recording names no process, by its names.
fn runs(
    stream: &Block,
    clients: &[Block],
    lookup: &dyn Fn(u32) -> Option<Proc>,
    runs_as: &RunsAs,
) -> bool {
    match stream_pid(stream, clients) {
        Some(pid) => process_runs(pid, lookup, runs_as),
        None => {
            runs_as.needs.is_empty()
                && ["application.name", "application.process.binary"]
                    .into_iter()
                    .filter_map(|key| prop(stream, key))
                    .map(|name| name.rsplit('/').next().unwrap_or(name))
                    .any(|name| runs_as.names.iter().any(|known| same_name(known, name)))
        }
    }
}

/// Whether the process `pid`, or one above it (see `line_of`), is the program.
pub(super) fn process_runs(
    pid: u32,
    lookup: &dyn Fn(u32) -> Option<Proc>,
    runs_as: &RunsAs,
) -> bool {
    line_of(pid, lookup).into_iter().any(|process| {
        running::is_of(
            runs_as,
            &Process {
                names: process.names,
                args: process.args,
                cgroup: process.cgroup,
                started: 0,
            },
        )
    })
}

/// The capture sessions of a program on Windows, as `sessions` list them (id,
/// process and mute), with each process read off the system now.
#[cfg(windows)]
pub fn captures_of_sessions(sessions: &[(u64, u32, bool)], runs_as: &RunsAs) -> Vec<Capture> {
    let mut system = sysinfo::System::new();
    system.refresh_processes_specifics(
        sysinfo::ProcessesToUpdate::All,
        true,
        sysinfo::ProcessRefreshKind::nothing(),
    );
    let lookup = |pid| super::mic_users::windows_process(&system, pid);
    captures_in_sessions(sessions, &lookup, runs_as)
}

/// The sessions of the program: those whose process is the program or started it.
#[cfg(any(windows, test))]
pub fn captures_in_sessions(
    sessions: &[(u64, u32, bool)],
    lookup: &dyn Fn(u32) -> Option<Proc>,
    runs_as: &RunsAs,
) -> Vec<Capture> {
    sessions
        .iter()
        .filter(|(_, pid, _)| process_runs(*pid, lookup, runs_as))
        .map(|(id, _, muted)| Capture {
            id: *id,
            muted: *muted,
            memory: None,
        })
        .collect()
}

/// The microphone recordings of the program now, as the sound server lists them.
/// None when they cannot be read, or when a recording's source is not known.
/// The sources are read in full only when one of the recordings needs it.
#[cfg(target_os = "linux")]
pub async fn captures(runs_as: &RunsAs) -> Option<Vec<Capture>> {
    let streams = pactl(&["list", "source-outputs"]).await?;
    let needs_clients = blocks(&streams, "Source Output #")
        .iter()
        .any(|stream| pid_of(stream).is_none());
    let clients = match needs_clients {
        true => pactl(&["list", "clients"]).await,
        false => None,
    };
    let live: Vec<Block> = blocks(&streams, "Source Output #")
        .into_iter()
        .filter(|stream| !stream.corked)
        .collect();
    // Without a recording that is not paused there is nothing to read the sources for.
    if live.is_empty() {
        return Some(Vec::new());
    }
    let names = pactl(&["list", "short", "sources"])
        .await
        .map(|text| parse_short_sources(&text));
    let recorded: Vec<u32> = live.iter().filter_map(|stream| stream.source).collect();
    let monitors = match &names {
        Some(names) if needs_monitors(&recorded, names) => pactl(&["list", "sources"])
            .await
            .map(|text| parse_monitors(&text)),
        _ => None,
    };
    let sources = Sources { names, monitors };
    let lookup = |pid| linux_process(pid);
    captures_in(&streams, clients.as_deref(), &lookup, runs_as, &sources)
}

/// How often the listing is asked for the clearing recording.
#[cfg(target_os = "linux")]
const CLEARING_POLL: Duration = Duration::from_millis(50);
/// How long the clearing recording is held after its mute is set, before it ends.
#[cfg(target_os = "linux")]
const CLEARING_HOLD: Duration = Duration::from_millis(150);
/// The most time a clearing may take in all.
#[cfg(target_os = "linux")]
const CLEARING_WITHIN: Duration = Duration::from_millis(1000);

/// Clears what the sound server remembers of `memory`'s mute: a recording of the
/// PC's own output with the same properties is started, found by its process id,
/// unmuted, and ended. Nothing reads or changes a microphone. False when the
/// recording cannot be started or found, or when the clearing is cut short.
#[cfg(target_os = "linux")]
pub async fn clear_memory(memory: &Memory) -> bool {
    let Some(args) = memory.parec_args() else {
        return false;
    };
    let mut command = tokio::process::Command::new("parec");
    command
        .args(&args)
        .env("LC_ALL", "C")
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .kill_on_drop(true);
    let Ok(mut child) = command.spawn() else {
        return false;
    };
    let Some(pid) = child.id() else {
        return false;
    };
    let work = async {
        let index = loop {
            // A recording that has already ended (no monitor, no recording) is no clearing.
            if child.try_wait().ok().flatten().is_some() {
                return false;
            }
            if let Some(index) = index_of_process(pid).await {
                break index;
            }
            tokio::time::sleep(CLEARING_POLL).await;
        };
        let unmuted = set_muted(u64::from(index), false).await;
        tokio::time::sleep(CLEARING_HOLD).await;
        unmuted
    };
    // The recording ends when `child` is dropped, which `kill_on_drop` answers for.
    tokio::time::timeout(CLEARING_WITHIN, work)
        .await
        .unwrap_or(false)
}

/// The index of the recording made by the process `pid`, from the listing.
#[cfg(target_os = "linux")]
async fn index_of_process(pid: u32) -> Option<u32> {
    let streams = pactl(&["list", "source-outputs"]).await?;
    blocks(&streams, "Source Output #")
        .into_iter()
        .find(|stream| pid_of(stream) == Some(pid))
        .and_then(|stream| stream.index)
}

/// Mutes or unmutes the recording with the id `id`. False when the sound server
/// refuses it or does not answer. Only a recording is addressed: never a source.
#[cfg(target_os = "linux")]
pub async fn set_muted(id: u64, muted: bool) -> bool {
    let Ok(index) = u32::try_from(id) else {
        return false;
    };
    let index = index.to_string();
    let flag = if muted { "1" } else { "0" };
    pactl(&["set-source-output-mute", &index, flag])
        .await
        .is_some()
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    /// DrawerDeck's own mic level is no capture of a program, even when it is named like one.
    #[test]
    fn drawerdeck_own_mic_level_is_no_capture_of_a_program() {
        let streams = "Source Output #5\n\tSource: 4\n\tCorked: no\n\tMute: no\n\tProperties:\n\t\tapplication.name = \"DrawerDeck\"\n\t\tmedia.name = \"Mic level\"\n\t\tapplication.process.id = \"7100\"\n";
        let lookup = processes(&[(7100, &["deck-host"], None)]);
        let sources = Sources {
            names: Some(HashMap::from([(4, "mic.usb".to_string())])),
            monitors: Some(HashMap::from([(4, false)])),
        };
        let found = captures_in(streams, None, &lookup, &program("deck-host"), &sources);
        assert_eq!(found, Some(Vec::new()));
    }

    #[test]
    fn capture_sessions_are_the_programs_own_by_process() {
        let lookup = processes(&[(7001, &["call-tool"], None), (7002, &["other-tool"], None)]);
        let sessions = [(1, 7001, false), (2, 7002, true), (3, 7001, true)];
        assert_eq!(
            captures_in_sessions(&sessions, &lookup, &program("call-tool")),
            vec![
                Capture {
                    id: 1,
                    muted: false,
                    memory: None
                },
                Capture {
                    id: 3,
                    muted: true,
                    memory: None
                },
            ]
        );
    }

    /// A recording as `pactl list source-outputs` writes it: index, client, source,
    /// whether paused and muted, and its properties.
    fn stream(
        index: u32,
        source: Option<u32>,
        corked: bool,
        muted: bool,
        props: &[(&str, &str)],
    ) -> String {
        let mut text = format!(
            "Source Output #{index}\n\tDriver: protocol-native.c\n\tClient: 40\n{}\tCorked: {}\n\tMute: {}\n\tProperties:\n",
            source.map_or(String::new(), |source| format!("\tSource: {source}\n")),
            if corked { "yes" } else { "no" },
            if muted { "yes" } else { "no" },
        );
        for (key, value) in props {
            text.push_str(&format!("\t\t{key} = \"{value}\"\n"));
        }
        text
    }

    /// The processes that a fake `/proc` has: id, names, parent.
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

    fn program(name: &str) -> RunsAs {
        RunsAs {
            names: vec![name.to_string()],
            ..RunsAs::default()
        }
    }

    /// Sources as the listing has them: 3 is a microphone, 4 the PC's own output.
    fn sources() -> Sources {
        Sources {
            names: Some(HashMap::from([
                (3, "usb-mic".to_string()),
                (4, "speakers.monitor".to_string()),
            ])),
            monitors: Some(HashMap::from([(3, false), (4, true)])),
        }
    }

    fn captures(
        streams: &str,
        lookup: &dyn Fn(u32) -> Option<Proc>,
        of: &RunsAs,
    ) -> Option<Vec<Capture>> {
        captures_in(streams, None, lookup, of, &sources())
    }

    #[test]
    fn only_the_recordings_of_the_program_are_its_captures_with_their_mute() {
        let lookup = processes(&[(7001, &["call-tool"], None), (7002, &["other-tool"], None)]);
        let streams = format!(
            "{}{}{}",
            stream(
                10,
                Some(3),
                false,
                false,
                &[("application.process.id", "7001")]
            ),
            stream(
                11,
                Some(3),
                false,
                true,
                &[("application.process.id", "7001")]
            ),
            stream(
                12,
                Some(3),
                false,
                true,
                &[("application.process.id", "7002")]
            ),
        );
        assert_eq!(
            captures(&streams, &lookup, &program("call-tool")),
            Some(vec![
                Capture {
                    id: 10,
                    muted: false,
                    memory: None
                },
                Capture {
                    id: 11,
                    muted: true,
                    memory: None
                },
            ]),
            "the other program's recording is not this one's"
        );
    }

    #[test]
    fn a_recording_of_the_pcs_own_output_is_not_a_microphone() {
        let lookup = processes(&[(7001, &["call-tool"], None)]);
        let monitor = stream(
            10,
            Some(4),
            false,
            false,
            &[("application.process.id", "7001")],
        );
        assert_eq!(
            captures(&monitor, &lookup, &program("call-tool")),
            Some(vec![])
        );
    }

    #[test]
    fn a_paused_recording_is_not_a_capture() {
        let lookup = processes(&[(7001, &["call-tool"], None)]);
        let paused = stream(
            10,
            Some(3),
            true,
            false,
            &[("application.process.id", "7001")],
        );
        assert_eq!(
            captures(&paused, &lookup, &program("call-tool")),
            Some(vec![])
        );
    }

    #[test]
    fn a_recording_is_traced_by_its_client_or_by_the_process_that_started_it() {
        let lookup = processes(&[
            (7001, &["call-tool-bin"], Some(7002)),
            (7002, &["call-tool"], None),
        ]);
        let streams = stream(
            10,
            Some(3),
            false,
            false,
            &[("application.process.id", "7001")],
        );
        assert_eq!(
            captures(&streams, &lookup, &program("call-tool")),
            Some(vec![Capture {
                id: 10,
                muted: false,
                memory: None
            }]),
            "the starter of the recording is the program"
        );
        let client_only =
            "Source Output #11\n\tClient: 40\n\tSource: 3\n\tCorked: no\n\tMute: no\n";
        let clients = "Client #40\n\tProperties:\n\t\tapplication.process.id = \"7002\"\n";
        assert_eq!(
            captures_in(
                client_only,
                Some(clients),
                &lookup,
                &program("call-tool"),
                &sources()
            ),
            Some(vec![Capture {
                id: 11,
                muted: false,
                memory: None
            }])
        );
    }

    #[test]
    fn a_recording_with_no_process_id_is_known_by_its_names_only_without_arguments_to_tell_it() {
        let lookup = processes(&[]);
        let named = stream(
            10,
            Some(3),
            false,
            false,
            &[("application.name", "call-tool")],
        );
        assert_eq!(
            captures(&named, &lookup, &program("call-tool")),
            Some(vec![Capture {
                id: 10,
                muted: false,
                memory: Some(Memory {
                    client: "call-tool".into(),
                    id: None,
                    role: None,
                    media: None,
                }),
            }])
        );
        let mut needs_arguments = program("call-tool");
        needs_arguments.needs = vec!["--room".to_string()];
        assert_eq!(captures(&named, &lookup, &needs_arguments), Some(vec![]));
    }

    #[test]
    fn a_recording_that_names_no_source_is_not_guessed_at() {
        let lookup = processes(&[(7001, &["call-tool"], None)]);
        let sourceless = stream(
            10,
            None,
            false,
            false,
            &[("application.process.id", "7001")],
        );
        assert_eq!(captures(&sourceless, &lookup, &program("call-tool")), None);
        let other_program = processes(&[(7001, &["other-tool"], None)]);
        assert_eq!(
            captures(&sourceless, &other_program, &program("call-tool")),
            Some(vec![]),
            "a recording of another program is no reason to give up"
        );
    }
}

#[cfg(test)]
mod memory_tests {
    use super::*;

    fn props_stream(props: &[(&str, &str)]) -> String {
        let mut text = String::from(
            "Source Output #10\n\tClient: 40\n\tSource: 3\n\tCorked: no\n\tMute: yes\n\tProperties:\n",
        );
        for (key, value) in props {
            text.push_str(&format!("\t\t{key} = \"{value}\"\n"));
        }
        text
    }

    fn lookup_call_tool(pid: u32) -> Option<Proc> {
        (pid == 7001).then(|| Proc {
            names: vec!["call-tool".to_string()],
            ..Proc::default()
        })
    }

    #[test]
    fn a_recording_carries_the_properties_its_mute_is_remembered_by() {
        let streams = props_stream(&[
            ("application.name", "call-tool"),
            ("application.id", "org.call"),
            ("media.role", "communication"),
            ("media.name", "Call"),
            ("application.process.id", "7001"),
        ]);
        let found = captures_in(
            &streams,
            None,
            &lookup_call_tool,
            &RunsAs {
                names: vec!["call-tool".into()],
                ..RunsAs::default()
            },
            &sources_with_monitor(),
        );
        assert_eq!(
            found,
            Some(vec![Capture {
                id: 10,
                muted: true,
                memory: Some(Memory {
                    client: "call-tool".into(),
                    id: Some("org.call".into()),
                    role: Some("communication".into()),
                    media: Some("Call".into()),
                }),
            }])
        );
    }

    #[test]
    fn the_clearing_recording_is_a_monitor_and_never_a_capture_of_the_program() {
        // The clearing recording names the program but reads the PC's own output.
        let streams = props_stream(&[
            ("application.name", "call-tool"),
            ("application.process.id", "7001"),
        ])
        .replace("\tSource: 3\n", "\tSource: 4\n");
        let found = captures_in(
            &streams,
            None,
            &lookup_call_tool,
            &RunsAs {
                names: vec!["call-tool".into()],
                ..RunsAs::default()
            },
            &sources_with_monitor(),
        );
        assert_eq!(found, Some(vec![]));
    }

    #[test]
    fn the_clearing_recording_is_made_with_each_property_as_one_argument() {
        let memory = Memory {
            client: "call-tool".into(),
            id: Some("org.call".into()),
            role: Some("communication".into()),
            media: None,
        };
        assert_eq!(
            memory.parec_args(),
            Some(vec![
                "--client-name=call-tool".to_string(),
                "--property=application.id=org.call".to_string(),
                "--property=media.role=communication".to_string(),
                "--device=@DEFAULT_MONITOR@".to_string(),
            ])
        );
    }

    #[test]
    fn a_property_too_long_or_with_a_control_character_gives_no_clearing_at_all() {
        let long = "x".repeat(257);
        let too_long = Memory {
            client: long,
            id: None,
            role: None,
            media: None,
        };
        assert_eq!(too_long.parec_args(), None);
        let control = Memory {
            client: "call\ntool".into(),
            id: None,
            role: None,
            media: None,
        };
        assert_eq!(control.parec_args(), None);
        let empty = Memory {
            client: String::new(),
            id: None,
            role: None,
            media: None,
        };
        assert_eq!(empty.parec_args(), None);
        let media_long = Memory {
            client: "call".into(),
            id: None,
            role: None,
            media: Some("y".repeat(256)),
        };
        assert!(media_long.parec_args().is_some(), "256 bytes is the most");
    }

    fn sources_with_monitor() -> Sources {
        Sources {
            names: Some(std::collections::HashMap::from([
                (3, "usb-mic".to_string()),
                (4, "speakers.monitor".to_string()),
            ])),
            monitors: Some(std::collections::HashMap::from([(3, false), (4, true)])),
        }
    }
}
