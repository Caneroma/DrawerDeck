//! Windows: what the script started is found by parent processes, and a window
//! by asking for the windows on screen. There is no kind way to ask a program
//! without a window to close, so what is ended is ended at once.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Threading::{OpenProcess, PROCESS_TERMINATE, TerminateProcess};

use super::{Proc, to_end};

/// Ends the script whose process is `leader`. Its process is never left.
pub(in crate::macros) async fn end(leader: u32, file: PathBuf) -> bool {
    let _ = tokio::task::spawn_blocking(move || {
        // Again, for what was started while the first were ended.
        for _ in 0..3 {
            let targets = to_end(&members(leader), leader, true);
            if targets.is_empty() {
                break;
            }
            targets.into_iter().for_each(terminate);
        }
        drop(file);
    })
    .await;
    false
}

/// For the end of the app: the script's own process.
pub(in crate::macros) fn end_at_once(leader: u32, _file: &Path) {
    terminate(leader);
}

fn terminate(pid: u32) {
    if pid == std::process::id() {
        return;
    }
    // SAFETY: the handle is used for one call and closed.
    unsafe {
        if let Ok(process) = OpenProcess(PROCESS_TERMINATE, false, pid) {
            let _ = TerminateProcess(process, 1);
            let _ = CloseHandle(process);
        }
    }
}

/// The script's process and everything started under it.
fn members(leader: u32) -> Vec<Proc> {
    let mut system = System::new();
    system.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing()
            .with_exe(UpdateKind::Always)
            .with_cmd(UpdateKind::Always),
    );
    let mut children: HashMap<u32, Vec<u32>> = HashMap::new();
    for (pid, process) in system.processes() {
        let Some(parent) = process.parent() else {
            continue;
        };
        // The number of a parent that has ended may be another's by now.
        let older = system
            .process(parent)
            .is_some_and(|p| p.start_time() <= process.start_time());
        if older {
            children
                .entry(parent.as_u32())
                .or_default()
                .push(pid.as_u32());
        }
    }
    let windowed = windowed();
    let mut seen = HashSet::new();
    let mut members = Vec::new();
    let mut next = vec![(leader, 0)];
    while let Some((pid, parent)) = next.pop() {
        let Some(process) = system.process(sysinfo::Pid::from_u32(pid)) else {
            continue;
        };
        if !seen.insert(pid) {
            continue;
        }
        members.push(Proc {
            pid,
            parent,
            exe: process.exe().map(Path::to_path_buf),
            args: process
                .cmd()
                .iter()
                .flat_map(|a| a.as_encoded_bytes().iter().copied().chain([0]))
                .collect(),
            windowed: windowed.contains(&pid),
        });
        next.extend(children.get(&pid).into_iter().flatten().map(|&c| (c, pid)));
    }
    members
}

/// The processes that have a window on screen (see `programs::shown_windows`).
fn windowed() -> HashSet<u32> {
    crate::programs::shown_windows::visible_window_pids()
}
