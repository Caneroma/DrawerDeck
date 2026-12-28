//! The processes of this PC's user, as one look reads them: each with the
//! program it belongs to, by the same rules as the recordings. A helper of a
//! program counts as that program; DrawerDeck itself never counts.

#![cfg(target_os = "linux")]

use std::collections::HashMap;
use std::path::Path;

use super::super::records::{Proc, mic_users::user_of_pid};
use super::super::{MicUser, Program, clean_name, running};

/// One process of the user, as far as a look needs it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Task {
    pub pid: u32,
    pub proc: Proc,
    /// When it started, in milliseconds since 1970.
    pub started_ms: u64,
    /// Whether it has an open camera device.
    pub video: bool,
}

/// The programs that run now, each once, with since when: the processes that
/// belong to the same program count from the oldest one. Programs that run
/// other things and say nothing of themselves are left out.
pub fn running_users(tasks: &[Task], programs: &[Program], own_pid: u32) -> Vec<(MicUser, u64)> {
    let map = lookup_of(tasks);
    let lookup = |pid| map.get(&pid).cloned();
    let mut found: Vec<(String, MicUser, u64)> = Vec::new();
    for task in tasks.iter().filter(|task| !is_own(task, own_pid)) {
        let Some(user) = attributed(task.pid, &lookup, programs, DEPTH) else {
            continue;
        };
        if user.program.is_none() && running::is_runner(&user.name) {
            continue;
        }
        let key = key_of(&user);
        match found.iter_mut().find(|(known, _, _)| *known == key) {
            Some((_, _, since)) => *since = (*since).min(task.started_ms),
            None => found.push((key, user, task.started_ms)),
        }
    }
    found
        .into_iter()
        .map(|(_, user, since)| (user, since))
        .collect()
}

/// The programs that have a camera device open now, each once.
pub fn camera_users(tasks: &[Task], programs: &[Program], own_pid: u32) -> Vec<MicUser> {
    let map = lookup_of(tasks);
    let lookup = |pid| map.get(&pid).cloned();
    let mut found: Vec<MicUser> = Vec::new();
    for task in tasks
        .iter()
        .filter(|task| task.video && !is_own(task, own_pid))
    {
        let Some(user) = attributed(task.pid, &lookup, programs, DEPTH) else {
            continue;
        };
        if !found.iter().any(|known| key_of(known) == key_of(&user)) {
            found.push(user);
        }
    }
    found
}

/// Each process with a camera device open once: the name its process is known by, and the name of the
/// listed program it belongs to, if any. The app's own processes are left out.
pub fn camera_holders(
    tasks: &[Task],
    programs: &[Program],
    own_pid: u32,
) -> Vec<(String, Option<String>)> {
    let map = lookup_of(tasks);
    let lookup = |pid| map.get(&pid).cloned();
    let mut found: Vec<(String, Option<String>)> = Vec::new();
    for task in tasks
        .iter()
        .filter(|task| task.video && !is_own(task, own_pid))
    {
        let holder = match attributed(task.pid, &lookup, programs, DEPTH) {
            Some(user) => {
                let listed = user
                    .program
                    .and_then(|index| programs.get(index))
                    .map(|program| clean_name(&program.name))
                    .filter(|name| !name.is_empty());
                (user.name, listed)
            }
            None => (task.proc.names.first().cloned().unwrap_or_default(), None),
        };
        if !found.contains(&holder) {
            found.push(holder);
        }
    }
    found
}

/// How many parents up a process is looked at for the program it belongs to.
const DEPTH: u8 = 8;
/// The names of this app's own processes, which never count. Windows reports a
/// process name with its capitals and `.exe` (the short form is kept here), so the
/// comparison ignores case. "deckhost" and "deck-host" are the names of earlier releases.
const OWN_NAMES: [&str; 4] = ["drawerdeck", "deckhost", "deck-host", "deck-desktop"];

fn is_own(task: &Task, own_pid: u32) -> bool {
    task.pid == own_pid
        || task
            .proc
            .names
            .iter()
            .any(|name| OWN_NAMES.iter().any(|own| name.eq_ignore_ascii_case(own)))
}

pub(super) fn lookup_of(tasks: &[Task]) -> HashMap<u32, Proc> {
    tasks
        .iter()
        .map(|task| (task.pid, task.proc.clone()))
        .collect()
}

/// What makes two users the same program: its place in the list, else its name.
fn key_of(user: &MicUser) -> String {
    match user.program {
        Some(index) => format!("program {index}"),
        None => user.name.to_lowercase(),
    }
}

/// The program that the process `pid` belongs to. A helper that is not listed,
/// but whose parent of the same name is, or which has a listed parent, is that
/// program; otherwise the process is known by its own name.
fn attributed(
    pid: u32,
    lookup: &dyn Fn(u32) -> Option<Proc>,
    programs: &[Program],
    depth: u8,
) -> Option<MicUser> {
    let user = user_of_pid(pid, lookup, programs)?;
    if user.program.is_some() || depth == 0 {
        return Some(user);
    }
    let parent = lookup(pid)?.parent?;
    match attributed(parent, lookup, programs, depth - 1) {
        Some(up) if up.program.is_some() || up.name.eq_ignore_ascii_case(&user.name) => Some(up),
        _ => Some(user),
    }
}

/// The processes of the user that runs this app, read from `proc`. None when
/// `proc` cannot be read.
#[cfg(target_os = "linux")]
pub fn read_tasks(proc: &Path) -> Option<Vec<Task>> {
    use std::os::unix::fs::MetadataExt;
    let own = std::fs::metadata(proc.join("self")).ok()?.uid();
    let booted: u64 = std::fs::read_to_string(proc.join("stat"))
        .ok()?
        .lines()
        .find_map(|line| line.strip_prefix("btime "))
        .and_then(|seconds| seconds.trim().parse().ok())?;
    let ticks = ticks();
    let mut tasks = Vec::new();
    for entry in std::fs::read_dir(proc).ok()?.flatten() {
        let Some(pid) = entry
            .file_name()
            .to_str()
            .and_then(|n| n.parse::<u32>().ok())
        else {
            continue;
        };
        if entry.metadata().map_or(true, |m| m.uid() != own) {
            continue;
        }
        let folder = entry.path();
        let Ok(stat) = std::fs::read_to_string(folder.join("stat")) else {
            continue;
        };
        // The name stands in brackets and may hold anything; the fields follow it.
        let Some((_, rest)) = stat.rsplit_once(')') else {
            continue;
        };
        let mut fields = rest.split_whitespace();
        if matches!(fields.next(), Some("Z" | "X" | "x") | None) {
            continue;
        }
        let parent: Option<u32> = fields.next().and_then(|f| f.parse().ok());
        // The start time is the 22nd field of `stat`: the 20th after the name.
        let started: u64 = fields.nth(17).and_then(|f| f.parse().ok()).unwrap_or(0);
        let Some(process) = super::super::linux::process(&folder) else {
            continue;
        };
        let video = std::fs::read_dir(folder.join("fd")).is_ok_and(|fds| {
            fds.flatten().any(|fd| {
                std::fs::read_link(fd.path())
                    .is_ok_and(|target| target.to_string_lossy().starts_with("/dev/video"))
            })
        });
        tasks.push(Task {
            pid,
            proc: Proc {
                names: process.names,
                args: process.args,
                cgroup: process.cgroup,
                parent,
            },
            started_ms: booted * 1000 + started * 1000 / ticks,
            video,
        });
    }
    Some(tasks)
}

/// The clock ticks a second of the system's process start times is in.
#[cfg(target_os = "linux")]
pub fn ticks() -> u64 {
    // SAFETY: `sysconf` only reads a setting of the system.
    let ticks = unsafe { libc::sysconf(libc::_SC_CLK_TCK) };
    u64::try_from(ticks).ok().filter(|t| *t > 0).unwrap_or(100)
}
