//! Whether a program records sound right now. On Linux the sound server lists
//! its recordings (`pactl list source-outputs`); each one is traced to the
//! process that makes it, by the ids the server gives, then by what `/proc`
//! says of that process and of its parent, then by the names of the recording.
//! Only a recording counts: a client that stays connected does not. The names of
//! programs are compared, never shown, logged or sent, and no program has a rule
//! of its own.

#![cfg_attr(not(target_os = "linux"), allow(dead_code))]

use std::collections::HashMap;

#[cfg(any(target_os = "linux", windows, test))]
pub mod captures;
#[cfg(any(target_os = "linux", windows, test))]
pub mod mic_users;
#[cfg(any(target_os = "linux", test))]
pub mod sinks;

/// What `/proc` says of one process: the names it may be known by (its
/// `comm`, the file it runs, its first argument's file), and its parent.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Proc {
    pub names: Vec<String>,
    /// The arguments it was started with, without its own program.
    pub args: Vec<String>,
    /// Its control group, where a sandboxed program is named.
    pub cgroup: String,
    pub parent: Option<u32>,
}

/// One entry of a `pactl list` answer: a recording, a client or a source.
#[derive(Debug, Default, PartialEq, Eq)]
struct Block {
    index: Option<u32>,
    client: Option<u32>,
    /// The source a recording reads from.
    source: Option<u32>,
    /// Whether a recording is paused: a missing line says it is not.
    corked: bool,
    /// Whether a recording is muted: a missing line says it is not.
    muted: bool,
    props: HashMap<String, String>,
}

/// The entries that start with `header`, such as `Source Output #`, and their
/// `Client:`, `Source:` and `Corked:` lines and property lines (two tabs, `key = "value"`).
fn blocks(text: &str, header: &str) -> Vec<Block> {
    let mut out: Vec<Block> = Vec::new();
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix(header) {
            out.push(Block {
                index: rest.trim().parse().ok(),
                ..Block::default()
            });
            continue;
        }
        let Some(block) = out.last_mut() else {
            continue;
        };
        if let Some(value) = line.strip_prefix("\tClient: ") {
            block.client = value.trim().parse().ok();
        } else if let Some(value) = line.strip_prefix("\tSource: ") {
            block.source = value.trim().parse().ok();
        } else if let Some(value) = line.strip_prefix("\tCorked: ") {
            block.corked = value.trim() == "yes";
        } else if let Some(value) = line.strip_prefix("\tMute: ") {
            block.muted = value.trim() == "yes";
        } else if let Some(property) = line.strip_prefix("\t\t")
            && let Some((key, value)) = property.split_once(" = ")
        {
            let value = value.trim();
            let value = value
                .strip_prefix('"')
                .and_then(|value| value.strip_suffix('"'))
                .unwrap_or(value);
            block
                .props
                .insert(key.trim().to_string(), value.to_string());
        }
    }
    out
}

fn prop<'a>(block: &'a Block, key: &str) -> Option<&'a str> {
    block.props.get(key).map(String::as_str)
}

/// Whether a recording is DrawerDeck's own mic level: DrawerDeck is no program that uses the mic.
fn is_own_level(stream: &Block) -> bool {
    prop(stream, "application.name") == Some(crate::mic::CLIENT_NAME)
        && prop(stream, "media.name") == Some(crate::mic::STREAM_NAME)
}

/// The process id the recording itself names, or its client names.
fn pid_of(block: &Block) -> Option<u32> {
    prop(block, "application.process.id").and_then(|id| id.parse().ok())
}

/// The id at the end of a name the `cpal` library gives its streams:
/// `cpal-<backend>-<pid>`.
fn cpal_pid(block: &Block) -> Option<u32> {
    let name = prop(block, "application.name")?;
    let rest = name.strip_prefix("cpal-")?;
    rest.rsplit_once('-')?.1.parse().ok()
}

/// Whether `seen` is the name `chosen`: without case, and a process name the
/// kernel cut to 15 characters counts as the whole name.
pub(crate) fn same_name(chosen: &str, seen: &str) -> bool {
    if chosen.is_empty() || seen.is_empty() {
        return false;
    }
    if chosen.eq_ignore_ascii_case(seen) {
        return true;
    }
    seen.len() == 15
        && chosen.len() > 15
        && chosen
            .get(..15)
            .is_some_and(|cut| cut.eq_ignore_ascii_case(seen))
}

/// The most steps above a sound's process that are looked at.
const STEPS_UP: usize = 8;

/// The process `pid` and those above it that may be the same program: the one
/// that started it, and further up for as long as each has a name of `pid`'s,
/// as the helpers of a browser or of a chat program do. A program that another
/// one started is not that other one, past the direct parent.
pub(crate) fn line_of(pid: u32, lookup: &dyn Fn(u32) -> Option<Proc>) -> Vec<Proc> {
    let Some(first) = lookup(pid) else {
        return Vec::new();
    };
    let names = first.names.clone();
    let alike = |process: &Proc| {
        process
            .names
            .iter()
            .any(|name| names.iter().any(|own| same_name(own, name)))
    };
    let parent = first.parent.and_then(lookup);
    let mut line = vec![first];
    line.extend(parent);
    // `line` holds one process more than the steps taken.
    while line.len() <= STEPS_UP {
        let Some(top) = line.last().filter(|top| line.len() > 1 && alike(top)) else {
            break;
        };
        let Some(next) = top.parent.and_then(lookup).filter(|next| alike(next)) else {
            break;
        };
        line.push(next);
    }
    line
}

/// Whether the process `pid`, or one above it, is called `program`.
fn process_is(program: &str, pid: u32, lookup: &dyn Fn(u32) -> Option<Proc>) -> bool {
    line_of(pid, lookup)
        .iter()
        .any(|process| process.names.iter().any(|name| same_name(program, name)))
}

/// The process id a recording names: its own, else its client's, else the one
/// in the name the `cpal` library gives it.
fn stream_pid(stream: &Block, clients: &[Block]) -> Option<u32> {
    let client = stream
        .client
        .and_then(|index| clients.iter().find(|client| client.index == Some(index)));
    pid_of(stream)
        .or_else(|| client.and_then(pid_of))
        .or_else(|| cpal_pid(stream))
}

/// Whether the recording `stream` belongs to a program called `program`.
fn stream_is(
    program: &str,
    stream: &Block,
    clients: &[Block],
    lookup: &dyn Fn(u32) -> Option<Proc>,
) -> bool {
    match stream_pid(stream, clients) {
        Some(pid) => process_is(program, pid, lookup),
        // Without any id, the names of the recording are all there is.
        None => ["application.name", "application.process.binary"]
            .into_iter()
            .filter_map(|key| prop(stream, key))
            .map(|name| name.rsplit('/').next().unwrap_or(name))
            .any(|name| same_name(program, name)),
    }
}

/// The source of each recording of `program` in `streams` (`pactl list
/// source-outputs`) that is not paused: none inside when the recording does not
/// say. `clients` is `pactl list clients`, when it was read.
pub fn recordings_of(
    streams: &str,
    clients: Option<&str>,
    lookup: &dyn Fn(u32) -> Option<Proc>,
    program: &str,
) -> Vec<Option<u32>> {
    let clients = clients
        .map(|text| blocks(text, "Client #"))
        .unwrap_or_default();
    blocks(streams, "Source Output #")
        .iter()
        .filter(|stream| !stream.corked && !is_own_level(stream))
        .filter(|stream| stream_is(program, stream, &clients, lookup))
        .map(|stream| stream.source)
        .collect()
}

/// Whether a recording that is not paused reads from the source `index` in `streams`
/// (`pactl list source-outputs`). DrawerDeck's own mic level is no such recording.
pub fn recording_on(streams: &str, index: u32) -> bool {
    blocks(streams, "Source Output #")
        .iter()
        .any(|stream| !stream.corked && !is_own_level(stream) && stream.source == Some(index))
}

/// Whether another program records from the source `name` now; None when the sound server
/// cannot say.
#[cfg(target_os = "linux")]
pub async fn read_from(name: &str) -> Option<bool> {
    let listed = pactl(&["list", "short", "sources"]).await?;
    let Some(index) = parse_short_sources(&listed)
        .into_iter()
        .find_map(|(index, source)| (source == name).then_some(index))
    else {
        return Some(false);
    };
    let streams = pactl(&["list", "source-outputs"]).await?;
    Some(recording_on(&streams, index))
}

/// What the sound server says about its sources. What could not be read is None.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Sources {
    /// The name of each source by its index (`pactl list short sources`).
    pub names: Option<HashMap<u32, String>>,
    /// Whether each source is a monitor by its properties (`pactl list sources`).
    pub monitors: Option<HashMap<u32, bool>>,
}

/// The name of each source by its index, from `pactl list short sources`: index,
/// then name, tab separated.
pub fn parse_short_sources(text: &str) -> HashMap<u32, String> {
    text.lines()
        .filter_map(|line| {
            let mut fields = line.split('\t');
            let index = fields.next()?.trim().parse().ok()?;
            let name = fields.next()?.trim();
            (!name.is_empty()).then(|| (index, name.to_string()))
        })
        .collect()
}

/// Which sources have the property `device.class = "monitor"`, from `pactl list sources`.
pub fn parse_monitors(text: &str) -> HashMap<u32, bool> {
    blocks(text, "Source #")
        .into_iter()
        .filter_map(|block| {
            let monitor = prop(&block, "device.class") == Some("monitor");
            Some((block.index?, monitor))
        })
        .collect()
}

/// Whether any of these recordings, by their sources, uses a microphone. A
/// recording of the PC's own output does not. A source the listing lacks does
/// not count, but one whose listing could not be read counts: a true answer is
/// better than none. A recording that names no source counts as well.
pub fn counted(sources_of: &[Option<u32>], sources: &Sources) -> bool {
    sources_of.iter().any(|index| counts(*index, sources))
}

fn counts(index: Option<u32>, sources: &Sources) -> bool {
    let (Some(index), Some(names)) = (index, &sources.names) else {
        return true;
    };
    let Some(name) = names.get(&index) else {
        return false;
    };
    if name.ends_with(".monitor") {
        return false;
    }
    let monitor = sources
        .monitors
        .as_ref()
        .and_then(|monitors| monitors.get(&index))
        .copied()
        .unwrap_or(false);
    !monitor
}

/// Whether reading the properties of the sources is needed to decide: a listed
/// source that is not a monitor by its name.
pub(super) fn needs_monitors(indices: &[u32], names: &HashMap<u32, String>) -> bool {
    indices.iter().any(|index| {
        names
            .get(index)
            .is_some_and(|name| !name.ends_with(".monitor"))
    })
}

/// Whether each of `programs` records sound from a microphone now, as the sound
/// server lists its recordings. Each listing is read once for all of them, and
/// the source listings only when a recording of one of them exists. None for
/// each when the recordings cannot be read.
#[cfg(target_os = "linux")]
pub async fn recordings(programs: &[String]) -> Vec<Option<bool>> {
    let Some(streams) = pactl(&["list", "source-outputs"]).await else {
        return vec![None; programs.len()];
    };
    let needs_clients = blocks(&streams, "Source Output #")
        .iter()
        .any(|stream| pid_of(stream).is_none());
    let clients = match needs_clients {
        true => pactl(&["list", "clients"]).await,
        false => None,
    };
    let lookup = |pid| linux_process(pid);
    let found: Vec<Vec<Option<u32>>> = programs
        .iter()
        .map(|program| recordings_of(&streams, clients.as_deref(), &lookup, program))
        .collect();
    if found.iter().all(Vec::is_empty) {
        return vec![Some(false); programs.len()];
    }
    let names = pactl(&["list", "short", "sources"])
        .await
        .map(|text| parse_short_sources(&text));
    let listed: Vec<u32> = found.iter().flatten().flatten().copied().collect();
    let monitors = match &names {
        Some(names) if needs_monitors(&listed, names) => pactl(&["list", "sources"])
            .await
            .map(|text| parse_monitors(&text)),
        _ => None,
    };
    let sources = Sources { names, monitors };
    found
        .iter()
        .map(|sources_of| Some(counted(sources_of, &sources)))
        .collect()
}

/// The text of one `pactl` listing, or none when it fails or is too slow.
#[cfg(target_os = "linux")]
pub(super) async fn pactl(args: &[&str]) -> Option<String> {
    use crate::media::volume::{COMMAND_TIMEOUT, CommandRunner, ListRunner};
    tokio::time::timeout(COMMAND_TIMEOUT, ListRunner.run("pactl", args))
        .await
        .ok()?
        .ok()
}

/// What `/proc` says of the process `pid`, and of the one that started it.
#[cfg(target_os = "linux")]
pub(super) fn linux_process(pid: u32) -> Option<Proc> {
    let folder = std::path::Path::new("/proc").join(pid.to_string());
    let process = super::linux::process(&folder)?;
    // The fields of `stat` after the name: the state, then the parent's id.
    let parent = std::fs::read_to_string(folder.join("stat"))
        .ok()
        .and_then(|stat| {
            let (_, rest) = stat.rsplit_once(')')?;
            rest.split_whitespace().nth(1)?.parse().ok()
        });
    Some(Proc {
        names: process.names,
        args: process.args,
        cgroup: process.cgroup,
        parent,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A recording as `pactl list source-outputs` writes it, with `client` as its client.
    fn stream(index: u32, client: u32, props: &[(&str, &str)]) -> String {
        let mut text = format!(
            "Source Output #{index}\n\tDriver: protocol-native.c\n\tOwner Module: 9\n\tClient: {client}\n\tSource: 3\n\tCorked: no\n\tMute: no\n\tProperties:\n"
        );
        for (key, value) in props {
            text.push_str(&format!("\t\t{key} = \"{value}\"\n"));
        }
        text.push_str("\tFormats:\n\t\tpcm\n");
        text
    }

    /// A client as `pactl list clients` writes it.
    fn client(index: u32, props: &[(&str, &str)]) -> String {
        let mut text = format!(
            "Client #{index}\n\tDriver: protocol-native.c\n\tOwner Module: 9\n\tProperties:\n"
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

    const NO_PIDS: &[(u32, &[&str], Option<u32>)] = &[];

    #[test]
    fn the_recording_names_its_process_by_its_own_id() {
        let streams = stream(
            1,
            40,
            &[
                ("application.name", "tool-a"),
                ("application.process.id", "7001"),
            ],
        );
        let lookup = processes(&[(7001, &["dictation-tool", "dictation-tool"], None)]);
        assert!(recording(&streams, None, &lookup, "dictation-tool"));
        assert!(!recording(&streams, None, &lookup, "other-tool"));
    }

    #[test]
    fn without_its_own_id_the_recording_takes_the_id_of_its_client() {
        let streams = stream(1, 40, &[("application.name", "tool-b")]);
        let clients = client(
            40,
            &[
                ("application.process.id", "7002"),
                ("application.process.binary", "sound-server"),
                ("other.sec.pid", "1983"),
            ],
        );
        let lookup = processes(&[
            (7002, &["dictation-tool"], None),
            (1983, &["sound-server"], None),
        ]);
        assert!(recording(
            &streams,
            Some(&clients),
            &lookup,
            "dictation-tool"
        ));
        // The sound server's own ids are not the program's.
        assert!(!recording(
            &streams,
            Some(&clients),
            &lookup,
            "sound-server"
        ));
    }

    #[test]
    fn a_process_that_only_starts_the_one_that_records_is_the_program_too() {
        // An AppImage's starter is the parent: the file it runs is the program.
        let streams = stream(
            1,
            40,
            &[
                ("application.name", "tool-c"),
                ("application.process.id", "7003"),
            ],
        );
        let lookup = processes(&[
            (7003, &["tool-c-bin"], Some(7004)),
            (7004, &["dictation-tool"], None),
        ]);
        assert!(recording(&streams, None, &lookup, "dictation-tool"));
        // Its own file name counts as well, when its command name is another.
        let lookup = processes(&[(7003, &["renamed", "dictation-tool"], None)]);
        assert!(recording(&streams, None, &lookup, "dictation-tool"));
    }

    #[test]
    fn a_library_name_with_the_process_id_at_its_end_is_traced_by_that_id() {
        let streams = stream(1, 40, &[("application.name", "cpal-host-7005")]);
        let lookup = processes(&[(7005, &["dictation-tool"], None)]);
        assert!(recording(&streams, None, &lookup, "dictation-tool"));
        assert!(!recording(&streams, None, &lookup, "cpal-host"));
    }

    #[test]
    fn a_recording_with_no_id_at_all_is_known_by_its_names() {
        let streams = stream(
            1,
            40,
            &[
                ("application.name", "dictation-tool"),
                ("application.process.binary", "/opt/tools/other"),
            ],
        );
        assert!(recording(
            &streams,
            None,
            &processes(NO_PIDS),
            "Dictation-Tool"
        ));
        let streams = stream(
            1,
            40,
            &[("application.process.binary", "/opt/tools/dictation-tool")],
        );
        assert!(recording(
            &streams,
            None,
            &processes(NO_PIDS),
            "dictation-tool"
        ));
    }

    #[test]
    fn a_client_alone_is_no_recording() {
        let clients = client(40, &[("application.process.id", "7002")]);
        let lookup = processes(&[(7002, &["dictation-tool"], None)]);
        assert!(!recording("", Some(&clients), &lookup, "dictation-tool"));
    }

    #[test]
    fn a_known_id_whose_process_is_gone_is_no_recording_and_does_not_fall_back_to_names() {
        let streams = stream(
            1,
            40,
            &[
                ("application.name", "dictation-tool"),
                ("application.process.id", "7009"),
            ],
        );
        assert!(!recording(
            &streams,
            None,
            &processes(NO_PIDS),
            "dictation-tool"
        ));
    }

    #[test]
    fn names_are_cut_by_the_kernel_at_fifteen_characters() {
        let streams = stream(1, 40, &[("application.process.id", "7006")]);
        let lookup = processes(&[(7006, &["long-dictation-"], None)]);
        assert!(recording(&streams, None, &lookup, "long-dictation-tool"));
        assert!(!recording(&streams, None, &lookup, "long-dictation"));
    }

    #[test]
    fn two_programs_that_record_at_once_are_each_seen() {
        let streams = format!(
            "{}{}",
            stream(1, 40, &[("application.process.id", "7001")]),
            stream(2, 41, &[("application.process.id", "7010")])
        );
        let lookup = processes(&[(7001, &["call-tool"], None), (7010, &["note-tool"], None)]);
        assert!(recording(&streams, None, &lookup, "call-tool"));
        assert!(recording(&streams, None, &lookup, "note-tool"));
        assert!(!recording(&streams, None, &lookup, "video-tool"));
    }

    #[test]
    fn a_recording_that_has_ended_is_no_recording_at_all() {
        let lookup = processes(&[(7001, &["dictation-tool"], None)]);
        assert!(!recording("", None, &lookup, "dictation-tool"));
        // An entry with nothing that names a process is no recording either.
        assert!(!recording(
            "Source Output #3\n",
            None,
            &lookup,
            "dictation-tool"
        ));
    }

    /// A recording from source `source`, paused or not, as `pactl` writes it.
    fn stream_from(
        index: u32,
        client: u32,
        source: Option<u32>,
        corked: bool,
        props: &[(&str, &str)],
    ) -> String {
        let text = stream(index, client, props).replace(
            "\tCorked: no\n",
            if corked {
                "\tCorked: yes\n"
            } else {
                "\tCorked: no\n"
            },
        );
        match source {
            Some(source) => text.replace("\tSource: 3\n", &format!("\tSource: {source}\n")),
            None => text.replace("\tSource: 3\n", ""),
        }
    }

    /// Whether a recording of `program` counts when nothing about the sources is known.
    fn recording(
        streams: &str,
        clients: Option<&str>,
        lookup: &dyn Fn(u32) -> Option<Proc>,
        program: &str,
    ) -> bool {
        counted(
            &recordings_of(streams, clients, lookup, program),
            &Sources::default(),
        )
    }

    #[test]
    fn a_paused_recording_is_no_recording() {
        let lookup = processes(&[(7001, &["dictation-tool"], None)]);
        let paused = stream_from(1, 40, Some(3), true, &[("application.process.id", "7001")]);
        assert!(!recording(&paused, None, &lookup, "dictation-tool"));
        let running = stream_from(1, 40, Some(3), false, &[("application.process.id", "7001")]);
        assert!(recording(&running, None, &lookup, "dictation-tool"));
    }

    #[test]
    fn a_recording_from_the_pcs_own_output_is_no_microphone() {
        let lookup = processes(&[(7001, &["dictation-tool"], None)]);
        let sources = Sources {
            names: Some(HashMap::from([
                (3, "speakers.monitor".to_string()),
                (4, "usb-mic".to_string()),
            ])),
            monitors: None,
        };
        let monitor = stream_from(1, 40, Some(3), false, &[("application.process.id", "7001")]);
        let listed = recordings_of(&monitor, None, &lookup, "dictation-tool");
        assert_eq!(listed, [Some(3)]);
        assert!(!counted(&listed, &sources));
        let mic = stream_from(1, 40, Some(4), false, &[("application.process.id", "7001")]);
        assert!(counted(
            &recordings_of(&mic, None, &lookup, "dictation-tool"),
            &sources
        ));
    }

    #[test]
    fn a_source_the_listing_lacks_is_no_microphone_and_a_listing_that_failed_counts() {
        let lookup = processes(&[(7001, &["dictation-tool"], None)]);
        let streams = stream_from(1, 40, Some(9), false, &[("application.process.id", "7001")]);
        let listed = recordings_of(&streams, None, &lookup, "dictation-tool");
        let read = Sources {
            names: Some(HashMap::from([(3, "usb-mic".to_string())])),
            monitors: None,
        };
        assert!(
            !counted(&listed, &read),
            "the list was read and index 9 is not in it"
        );
        let failed = Sources::default();
        assert!(counted(&listed, &failed), "the list could not be read");
    }

    #[test]
    fn a_source_whose_properties_say_monitor_is_no_microphone() {
        let lookup = processes(&[(7001, &["dictation-tool"], None)]);
        let streams = stream_from(1, 40, Some(5), false, &[("application.process.id", "7001")]);
        let listed = recordings_of(&streams, None, &lookup, "dictation-tool");
        let names = Some(HashMap::from([(5, "line-out".to_string())]));
        let monitor = Sources {
            names: names.clone(),
            monitors: Some(HashMap::from([(5, true)])),
        };
        assert!(!counted(&listed, &monitor));
        let not_monitor = Sources {
            names,
            monitors: Some(HashMap::from([(5, false)])),
        };
        assert!(counted(&listed, &not_monitor));
    }

    #[test]
    fn a_recording_without_a_source_line_counts_because_it_cannot_be_told() {
        let lookup = processes(&[(7001, &["dictation-tool"], None)]);
        let streams = stream_from(1, 40, None, false, &[("application.process.id", "7001")]);
        let listed = recordings_of(&streams, None, &lookup, "dictation-tool");
        assert_eq!(listed, [None]);
        let read = Sources {
            names: Some(HashMap::from([(3, "usb-mic".to_string())])),
            monitors: None,
        };
        assert!(counted(&listed, &read));
    }

    #[test]
    fn the_short_listing_gives_each_name_by_index_and_the_long_one_the_monitors() {
        let short = "0\tspeakers.monitor\tmodule-x\ts16le\tRUNNING\n1\tusb-mic\tmodule-y\ts16le\tSUSPENDED\n";
        assert_eq!(
            parse_short_sources(short),
            HashMap::from([
                (0, "speakers.monitor".to_string()),
                (1, "usb-mic".to_string())
            ])
        );
        let listing = "Source #0\n\tName: out\n\tProperties:\n\t\tdevice.class = \"monitor\"\n\
                       Source #1\n\tName: mic\n\tProperties:\n\t\tdevice.class = \"sound\"\n";
        assert_eq!(
            parse_monitors(listing),
            HashMap::from([(0, true), (1, false)])
        );
    }
}
