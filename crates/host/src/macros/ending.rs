//! What ending a script ends: the script and what it started that has no window
//! of its own. A program with a window stays, with what belongs to it, and on
//! Linux so does everything that has a session of its own. It is asked kindly
//! first and, three seconds later, ended for good. Windows has no kind way to
//! ask a program without a window, so there it is ended at once.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

#[cfg(target_os = "linux")]
#[path = "ending/linux.rs"]
mod platform;
#[cfg(windows)]
#[path = "ending/windows.rs"]
mod platform;
#[cfg(not(any(target_os = "linux", windows)))]
#[path = "ending/other.rs"]
mod platform;

pub(super) use platform::{end, end_at_once};

/// One process the script started, or the script itself.
#[cfg(any(target_os = "linux", windows, test))]
#[derive(Debug, Default, Clone)]
struct Proc {
    pid: u32,
    parent: u32,
    /// The file it runs, when it can be told.
    exe: Option<PathBuf>,
    /// Its command line.
    args: Vec<u8>,
    /// It has a window of its own, or whether it has one cannot be told.
    windowed: bool,
}

/// The processes to end, the script first. `members` is everything the script
/// started that is still its own, and `leader` the script's process.
/// `still_script` is false once that process has become another program.
///
/// Left are: every program with a window, what it started, other processes of
/// the same program, and what stands between it and the script. A copy of the
/// script that the script made of itself is the script.
#[cfg(any(target_os = "linux", windows, test))]
fn to_end(members: &[Proc], leader: u32, still_script: bool) -> Vec<u32> {
    let script = members.iter().find(|p| p.pid == leader);
    let copy = |p: &Proc| {
        still_script
            && script.is_some_and(|s| !s.args.is_empty() && p.args == s.args && p.exe == s.exe)
    };
    let of = |pid: u32| members.iter().find(|p| p.pid == pid);

    let mut kept: HashSet<u32> = members
        .iter()
        .filter(|p| p.windowed && !(still_script && p.pid == leader) && !copy(p))
        .map(|p| p.pid)
        .collect();
    let programs: HashSet<&Path> = members
        .iter()
        .filter(|p| kept.contains(&p.pid))
        .filter_map(|p| p.exe.as_deref())
        .filter(|&exe| script.and_then(|s| s.exe.as_deref()) != Some(exe))
        .collect();
    kept.extend(
        members
            .iter()
            .filter(|p| p.pid != leader && p.exe.as_deref().is_some_and(|e| programs.contains(e)))
            .map(|p| p.pid),
    );
    // What a kept one started.
    loop {
        let more: Vec<u32> = members
            .iter()
            .filter(|p| p.pid != leader && !kept.contains(&p.pid) && kept.contains(&p.parent))
            .map(|p| p.pid)
            .collect();
        if more.is_empty() {
            break;
        }
        kept.extend(more);
    }
    // What a kept one stands on: ending a starter may take its program with it.
    let above: Vec<u32> = kept
        .iter()
        .flat_map(|&pid| {
            std::iter::successors(of(pid).and_then(|p| of(p.parent)), |p| of(p.parent))
                .take(members.len())
                .take_while(|p| p.pid != leader)
                .filter(|p| !copy(p))
                .map(|p| p.pid)
                .collect::<Vec<_>>()
        })
        .collect();
    kept.extend(above);

    let mut end: Vec<u32> = members
        .iter()
        .map(|p| p.pid)
        .filter(|pid| !kept.contains(pid))
        .collect();
    end.sort_by_key(|&pid| pid != leader);
    end
}

#[cfg(test)]
mod tests {
    use super::*;

    fn proc(pid: u32, parent: u32, exe: &str, args: &str) -> Proc {
        Proc {
            pid,
            parent,
            exe: Some(PathBuf::from(exe)),
            args: args.as_bytes().to_vec(),
            windowed: false,
        }
    }

    fn window(mut p: Proc) -> Proc {
        p.windowed = true;
        p
    }

    fn script() -> Proc {
        proc(10, 1, "/bin/sh", "sh /tmp/a.sh")
    }

    #[test]
    fn everything_without_a_window_is_ended_the_script_first() {
        let members = [
            proc(12, 10, "/bin/sleep", "sleep"),
            script(),
            proc(13, 1, "/usr/bin/ffmpeg", "ffmpeg"),
        ];
        assert_eq!(to_end(&members, 10, true), [10, 12, 13]);
    }

    #[test]
    fn a_window_keeps_its_program_what_it_started_and_what_it_stands_on() {
        let members = [
            script(),
            proc(11, 10, "/usr/bin/starter", "starter"),
            window(proc(12, 11, "/opt/app/app", "app")),
            proc(13, 12, "/opt/app/helper", "helper"),
            // Its own helper that lost its parent is the same program.
            proc(14, 1, "/opt/app/app", "app --type=renderer"),
            proc(15, 10, "/bin/sleep", "sleep"),
            proc(16, 11, "/bin/sleep", "sleep"),
        ];
        assert_eq!(to_end(&members, 10, true), [10, 15, 16]);
    }

    #[test]
    fn a_copy_of_the_script_is_the_script_also_under_a_window() {
        let members = [
            script(),
            // A loop in a copy of the script that opens a window again and again.
            proc(11, 10, "/bin/sh", "sh /tmp/a.sh"),
            window(proc(12, 11, "/usr/bin/dialog", "dialog")),
        ];
        assert_eq!(to_end(&members, 10, true), [10, 11]);
    }

    #[test]
    fn a_script_with_a_window_of_its_own_is_ended_with_its_copies() {
        let members = [
            window(script()),
            window(proc(11, 10, "/bin/sh", "sh /tmp/a.sh")),
        ];
        assert_eq!(to_end(&members, 10, true), [10, 11]);
    }

    #[test]
    fn a_script_that_became_a_program_with_a_window_is_left() {
        let members = [
            window(proc(10, 1, "/usr/bin/editor", "editor")),
            proc(11, 10, "/usr/bin/editor-helper", "helper"),
            proc(12, 1, "/bin/sleep", "sleep"),
        ];
        assert_eq!(to_end(&members, 10, false), [12]);
        // Without a window it is ended, like any other.
        let silent = [proc(10, 1, "/usr/bin/ffmpeg", "ffmpeg")];
        assert_eq!(to_end(&silent, 10, false), [10]);
    }
}
