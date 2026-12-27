//! Ending a program and what it started, and the console a program gets. On Unix a program runs
//! in a session of its own, and its whole group is ended with it. On Windows a program that nobody
//! is meant to see gets no console window (`quiet`); a program a person opens may show its own
//! (`detach`). The macros, the OpenCode bell and the chat reads use these functions.

use tokio::process::Command;

/// A session of its own, and none of this app's open files: nothing that ends the
/// app, its terminal or its sockets reaches the program.
#[cfg(unix)]
pub(crate) fn detach(command: &mut Command) {
    // SAFETY: between fork and exec only `setsid` and `close_range` are called,
    // which are system calls that take no lock and no memory.
    unsafe {
        command.pre_exec(|| {
            if libc::setsid() == -1 {
                return Err(std::io::Error::last_os_error());
            }
            // Marked, not closed here: the pipe that reports a failed exec stays.
            // A kernel without this call (before 5.11) leaves them as they are.
            #[cfg(target_os = "linux")]
            libc::syscall(
                libc::SYS_close_range,
                3 as libc::c_uint,
                libc::c_uint::MAX,
                libc::CLOSE_RANGE_CLOEXEC,
            );
            Ok(())
        });
    }
}

/// A console of its own for a program that uses one, and a process group of its own: for a program
/// a person opens, which may show its window.
#[cfg(windows)]
pub(crate) fn detach(command: &mut Command) {
    const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;
    const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
    command.creation_flags(CREATE_NEW_CONSOLE | CREATE_NEW_PROCESS_GROUP);
}

#[cfg(not(any(unix, windows)))]
pub(crate) fn detach(_command: &mut Command) {}

/// No console window for a program that nobody is meant to see, and a process group of its own.
/// Nothing on other systems.
#[cfg(windows)]
pub fn quiet(command: &mut std::process::Command) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
    command.creation_flags(CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP);
}

#[cfg(not(windows))]
pub fn quiet(_command: &mut std::process::Command) {}

/// What a program gets that nobody is meant to see: on Unix a session of its own, as `detach`;
/// on Windows no console window, as `quiet`. Never a console of its own on Windows.
pub(crate) fn unseen(command: &mut Command) {
    #[cfg(unix)]
    detach(command);
    #[cfg(windows)]
    quiet(command.as_std_mut());
    #[cfg(not(any(unix, windows)))]
    let _ = command;
}

/// The whole tree of a program, ended when this is dropped unless it is disarmed. It is dropped
/// before the leader, which must still be there for `taskkill /T` to find what it started.
pub(crate) struct Tree(Option<u32>);

impl Tree {
    pub(crate) fn new(pid: Option<u32>) -> Self {
        Self(pid)
    }

    /// The tree is left alone when it is dropped from now on.
    pub(crate) fn disarm(&mut self) {
        self.0 = None;
    }
}

impl Drop for Tree {
    fn drop(&mut self) {
        kill_tree(self.0);
    }
}

#[cfg(unix)]
pub(crate) fn kill_tree(pid: Option<u32>) {
    let Some(pid) = pid.and_then(|pid| i32::try_from(pid).ok()) else {
        return;
    };
    if pid <= 0 {
        return;
    }
    // SAFETY: the child leads the session of `detach`, so its pid is the group
    // id; a negative pid signals that whole group.
    unsafe {
        libc::kill(-pid, libc::SIGKILL);
    }
}

#[cfg(windows)]
pub(crate) fn kill_tree(pid: Option<u32>) {
    use std::process::Stdio;

    let Some(pid) = pid else {
        return;
    };
    let pid = pid.to_string();
    let mut taskkill = std::process::Command::new("taskkill");
    taskkill
        .args(["/PID", pid.as_str(), "/T", "/F"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    quiet(&mut taskkill);
    let _ = taskkill.status();
}

#[cfg(not(any(unix, windows)))]
pub(crate) fn kill_tree(_pid: Option<u32>) {}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    /// Files outside the tests that start a program and do not call `quiet`, `detach` or `unseen`,
    /// each with its reason. Paths are relative to `crates/`.
    const LEFT_AS_IS: &[(&str, &str)] = &[
        (
            "host/src/health.rs",
            "the Linux input fix through polkit: its spawner exists on Linux only",
        ),
        (
            "host/src/system/linux.rs",
            "the NVIDIA reading of Linux only, not built on Windows",
        ),
        (
            "host/src/programs/records/captures.rs",
            "the PulseAudio capture of Linux only, not built on Windows",
        ),
        (
            "host/src/connections/github/test_program.rs",
            "a test helper that writes the fake gh of the tests",
        ),
        (
            "desktop/src/notices.rs",
            "explorer.exe opens a folder window by design and is a windowed program; xdg-open is Linux",
        ),
    ];

    fn walk(dir: &Path, found: &mut Vec<PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(&path, found);
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                found.push(path);
            }
        }
    }

    /// The source before its tests, which come at the end of a file.
    fn before_tests(text: &str) -> &str {
        text.split("#[cfg(test)]").next().unwrap_or(text)
    }

    #[test]
    fn every_program_that_starts_says_how_it_is_seen() {
        let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let mut files = Vec::new();
        walk(&crates.join("host/src"), &mut files);
        walk(&crates.join("desktop/src"), &mut files);
        assert!(files.len() > 100, "the sources are found: {}", files.len());
        let mut missing = Vec::new();
        for file in files {
            let name = file
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("");
            if name.ends_with("_tests.rs") || name == "tests.rs" {
                continue;
            }
            let relative = file
                .strip_prefix(&crates)
                .unwrap_or(&file)
                .to_string_lossy()
                .replace('\\', "/");
            let text = std::fs::read_to_string(&file).expect("a source file");
            let code = before_tests(&text);
            let starts = code.contains("Command::new(");
            let seen = ["quiet(", "detach(", "unseen("]
                .iter()
                .any(|call| code.contains(call));
            let listed = LEFT_AS_IS.iter().find(|(path, _)| relative == *path);
            match (starts, seen, listed) {
                (true, false, None) => missing.push(relative),
                (true, true, Some(_)) => missing.push(format!("{relative} (listed, but seen)")),
                (false, _, Some(_)) => {
                    missing.push(format!("{relative} (listed, but starts nothing)"))
                }
                _ => {}
            }
        }
        assert!(
            missing.is_empty(),
            "these start a program without quiet, detach or unseen, or are listed wrongly: {missing:#?}"
        );
    }
}
