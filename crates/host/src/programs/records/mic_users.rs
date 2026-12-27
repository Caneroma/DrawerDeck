//! The programs that use a microphone now, each with the name that `records`
//! finds again and, if it is one of the PC's programs, that entry. A program is
//! told by its own process; a helper (a process another program started) is the
//! program that started it. Nothing here is sent to a device or written to the log.

use super::super::running::{self, Process};
use super::super::{MicUser, Program, clean_name, runs_as, webapp};
use super::{
    Block, Proc, Sources, blocks, counts, is_own_level, line_of, prop, same_name, stream_pid,
};
#[cfg(target_os = "linux")]
use super::{linux_process, needs_monitors, pactl, parse_monitors, parse_short_sources, pid_of};

/// The programs that record from a microphone now, one each, in the order of
/// the recordings. A recording of the PC's own output, or a paused one, is none.
/// A recording that cannot be traced to a process is named by its own name.
pub fn mic_users_in(
    streams: &str,
    clients: Option<&str>,
    lookup: &dyn Fn(u32) -> Option<Proc>,
    programs: &[Program],
    sources: &Sources,
) -> Vec<MicUser> {
    let clients = clients
        .map(|text| blocks(text, "Client #"))
        .unwrap_or_default();
    let mut found: Vec<MicUser> = Vec::new();
    for stream in blocks(streams, "Source Output #") {
        if stream.corked || is_own_level(&stream) || !counts(stream.source, sources) {
            continue;
        }
        let Some(user) = user_of(&stream, &clients, lookup, programs) else {
            continue;
        };
        if !found.contains(&user) {
            found.push(user);
        }
    }
    found
}

/// The programs that use a microphone now, as the sound server lists its
/// recordings. None when the recordings cannot be read.
#[cfg(target_os = "linux")]
pub async fn mic_users(programs: &[Program]) -> Option<Vec<MicUser>> {
    let streams = pactl(&["list", "source-outputs"]).await?;
    let needs_clients = blocks(&streams, "Source Output #")
        .iter()
        .any(|stream| pid_of(stream).is_none());
    let clients = match needs_clients {
        true => pactl(&["list", "clients"]).await,
        false => None,
    };
    let names = pactl(&["list", "short", "sources"])
        .await
        .map(|text| parse_short_sources(&text));
    let recorded: Vec<u32> = blocks(&streams, "Source Output #")
        .iter()
        .filter(|stream| !stream.corked)
        .filter_map(|stream| stream.source)
        .collect();
    let monitors = match &names {
        Some(names) if needs_monitors(&recorded, names) => pactl(&["list", "sources"])
            .await
            .map(|text| parse_monitors(&text)),
        _ => None,
    };
    let sources = Sources { names, monitors };
    let lookup = |pid| linux_process(pid);
    Some(mic_users_in(
        &streams,
        clients.as_deref(),
        &lookup,
        programs,
        &sources,
    ))
}

/// The programs that play sound now, from the sound server's playbacks that are
/// not paused. A playback is traced to its program like a recording is.
pub fn playbacks_in(
    text: &str,
    clients: Option<&str>,
    lookup: &dyn Fn(u32) -> Option<Proc>,
    programs: &[Program],
) -> Vec<MicUser> {
    let clients = clients
        .map(|text| blocks(text, "Client #"))
        .unwrap_or_default();
    let mut found: Vec<MicUser> = Vec::new();
    for playback in blocks(text, "Sink Input #") {
        if playback.corked {
            continue;
        }
        let Some(user) = user_of(&playback, &clients, lookup, programs) else {
            continue;
        };
        if !found.contains(&user) {
            found.push(user);
        }
    }
    found
}

/// The programs that play sound now, for choosing the program of a volume: the
/// listed entry, a web app's browser for a web app, and one made of the stream
/// for a program that is in no list, under the name the stream says.
pub fn playing_in(
    text: &str,
    clients: Option<&str>,
    lookup: &dyn Fn(u32) -> Option<Proc>,
    programs: &[Program],
) -> Vec<Program> {
    let listed_clients = clients
        .map(|text| blocks(text, "Client #"))
        .unwrap_or_default();
    let mut found: Vec<Program> = Vec::new();
    for playback in blocks(text, "Sink Input #") {
        if playback.corked {
            continue;
        }
        let Some(user) = user_of(&playback, &listed_clients, lookup, programs) else {
            continue;
        };
        let program = match user.program.and_then(|at| programs.get(at)) {
            Some(program) => {
                webapp::browser_of(program, programs).unwrap_or_else(|| program.clone())
            }
            None => {
                let shown = prop(&playback, "application.name").map(clean_name);
                Program {
                    name: shown
                        .filter(|name| !name.is_empty())
                        .unwrap_or_else(|| clean_name(&user.name)),
                    runs_as: runs_as(&user.name, &[], None),
                    command: user.name,
                    ..Program::default()
                }
            }
        };
        // A program that only runs others (java, python) is in no way told apart.
        let told_apart = !program.runs_as.names.is_empty() || program.runs_as.sandbox.is_some();
        if told_apart
            && !found
                .iter()
                .any(|other| other.command == program.command && other.args == program.args)
        {
            found.push(program);
        }
    }
    found
}

/// The programs that play sound now, as `playing_in` lists them. None when the
/// playbacks cannot be read.
#[cfg(target_os = "linux")]
pub async fn playing(programs: &[Program]) -> Option<Vec<Program>> {
    let playbacks = pactl(&["list", "sink-inputs"]).await?;
    let needs_clients = blocks(&playbacks, "Sink Input #")
        .iter()
        .any(|playback| pid_of(playback).is_none());
    let clients = match needs_clients {
        true => pactl(&["list", "clients"]).await,
        false => None,
    };
    let lookup = |pid| linux_process(pid);
    Some(playing_in(
        &playbacks,
        clients.as_deref(),
        &lookup,
        programs,
    ))
}

/// The programs that play sound now, as the sound server lists its playbacks.
/// None when the playbacks cannot be read.
#[cfg(target_os = "linux")]
pub async fn playback_users(programs: &[Program]) -> Option<Vec<MicUser>> {
    let playbacks = pactl(&["list", "sink-inputs"]).await?;
    let needs_clients = blocks(&playbacks, "Sink Input #")
        .iter()
        .any(|playback| pid_of(playback).is_none());
    let clients = match needs_clients {
        true => pactl(&["list", "clients"]).await,
        false => None,
    };
    let lookup = |pid| linux_process(pid);
    Some(playbacks_in(
        &playbacks,
        clients.as_deref(),
        &lookup,
        programs,
    ))
}

/// The program that makes one recording, or None when its process is gone.
fn user_of(
    stream: &Block,
    clients: &[Block],
    lookup: &dyn Fn(u32) -> Option<Proc>,
    programs: &[Program],
) -> Option<MicUser> {
    let Some(pid) = stream_pid(stream, clients) else {
        // Without any id, the names of the recording are all there is.
        let name = ["application.name", "application.process.binary"]
            .into_iter()
            .filter_map(|key| prop(stream, key))
            .map(|name| name.rsplit('/').next().unwrap_or(name))
            .find(|name| !name.is_empty())?;
        let program = programs.iter().position(|program| {
            program.runs_as.needs.is_empty()
                && program
                    .runs_as
                    .names
                    .iter()
                    .any(|known| same_name(known, name))
        });
        return Some(MicUser {
            name: name.to_string(),
            program,
        });
    };
    user_of_pid(pid, lookup, programs)
}

/// The programs that use a microphone now, from the sessions of the active
/// microphones. None when the sessions cannot be read.
#[cfg(windows)]
pub async fn mic_users(programs: &[Program]) -> Option<Vec<MicUser>> {
    let pids = crate::media::windows::microphone_session_pids()?;
    let mut system = sysinfo::System::new();
    system.refresh_processes_specifics(
        sysinfo::ProcessesToUpdate::All,
        true,
        sysinfo::ProcessRefreshKind::nothing(),
    );
    let lookup = |pid| windows_process(&system, pid);
    let mut found: Vec<MicUser> = Vec::new();
    for pid in pids {
        if let Some(user) = user_of_pid(pid, &lookup, programs)
            && !found.contains(&user)
        {
            found.push(user);
        }
    }
    Some(found)
}

/// A process as the system shows it on Windows: its file name with and without
/// `.exe`, and its parent. Its arguments are not read, so a program that is
/// only told by its arguments is not found there.
#[cfg(windows)]
pub(super) fn windows_process(system: &sysinfo::System, pid: u32) -> Option<Proc> {
    let process = system.process(sysinfo::Pid::from_u32(pid))?;
    let full = process.name().to_string_lossy().into_owned();
    let short = full.strip_suffix(".exe").unwrap_or(&full).to_string();
    Some(Proc {
        names: vec![short, full],
        args: Vec::new(),
        cgroup: String::new(),
        parent: process.parent().map(|parent| parent.as_u32()),
    })
}

/// The program that the process `pid` is, or one above it is, or the
/// process itself by its name. None when the process is gone.
pub fn user_of_pid(
    pid: u32,
    lookup: &dyn Fn(u32) -> Option<Proc>,
    programs: &[Program],
) -> Option<MicUser> {
    let line = line_of(pid, lookup);
    for process in &line {
        if let Some(program) = listed(programs, process) {
            return Some(MicUser {
                name: best_name(&process.names)?,
                program: Some(program),
            });
        }
    }
    Some(MicUser {
        name: best_name(&line.first()?.names)?,
        program: None,
    })
}

/// The place in `programs` of the program that `process` is, by the same rule
/// as the running check.
fn listed(programs: &[Program], process: &Proc) -> Option<usize> {
    let running = Process {
        names: process.names.clone(),
        args: process.args.clone(),
        cgroup: process.cgroup.clone(),
        started: 0,
    };
    programs
        .iter()
        .position(|program| running::is_of(&program.runs_as, &running))
}

/// The name a process is shown by: its longest, since the kernel cuts short
/// names and the file name is the one a person knows. Recognised again as it is.
fn best_name(names: &[String]) -> Option<String> {
    names
        .iter()
        .filter(|name| !name.is_empty())
        .max_by_key(|name| name.len())
        .cloned()
}

#[cfg(test)]
mod tests;
