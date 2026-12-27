//! Runs a chat program's command for one read: an argument list and no shell, with
//! `LC_ALL=C`, no input, its output limited to 1 MiB and ended after 2 s. What it
//! prints to stderr is not kept. Only a successful run with output under the limit
//! gives its output.

use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use tokio::io::AsyncReadExt;

use crate::process_tree::{Tree, unseen};

/// The most time one command may take before it is ended.
pub const COMMAND_LIMIT: Duration = Duration::from_secs(2);
/// The most output kept from one command.
pub const OUTPUT_LIMIT: usize = 1024 * 1024;

pub async fn run_capped(program: &Path, args: &[&str]) -> Option<Vec<u8>> {
    run_capped_for(program, args, COMMAND_LIMIT).await
}

/// As `run_capped`, with the time it may take given: the command is ended when it is over.
pub async fn run_capped_for(program: &Path, args: &[&str], limit: Duration) -> Option<Vec<u8>> {
    let mut command = tokio::process::Command::new(program);
    command
        .args(args)
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    unseen(&mut command);
    let mut child = command.spawn().ok()?;
    let stdout = child.stdout.take()?;
    // Declared after the child, so it is dropped first: the whole tree ends while the leader is
    // still there, and then the leader (`kill_on_drop`). The tree is ended when the limit is over,
    // when this future is dropped, or when the output is too long or cannot be read. Once the
    // command has ended by itself, whatever its status, the tree is left alone: its pid is given back
    // to the system then, and what it started is not this read's to end.
    let mut tree = Tree::new(child.id());
    let read = async {
        let mut buffer = Vec::new();
        let mut limited = stdout.take(OUTPUT_LIMIT as u64 + 1);
        limited.read_to_end(&mut buffer).await.ok()?;
        if buffer.len() > OUTPUT_LIMIT {
            return None;
        }
        let status = child.wait().await.ok()?;
        tree.disarm();
        status.success().then_some(buffer)
    };
    tokio::time::timeout(limit, read).await.ok().flatten()
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    /// Runs `/bin/sh -c body` with `args` after it: no file is written, so no test races another's fork.
    #[cfg(unix)]
    fn sh(body: &str, args: &[&str]) -> Option<Vec<u8>> {
        let mut all = vec!["-c", body, "made-up-command"];
        all.extend_from_slice(args);
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("runtime")
            .block_on(run_capped(Path::new("/bin/sh"), &all))
    }

    /// As `sh`, with the time given as the limit.
    #[cfg(unix)]
    fn sh_within(body: &str, args: &[&str], limit: Duration) -> Option<Vec<u8>> {
        let mut all = vec!["-c", body, "made-up-command"];
        all.extend_from_slice(args);
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("runtime")
            .block_on(run_capped_for(Path::new("/bin/sh"), &all, limit))
    }

    /// A program that starts a child, as npm does for `opencode` and `claude`: the child writes
    /// after the limit. When the limit ends the command, the child ends with it, so nothing is written.
    #[cfg(unix)]
    #[test]
    fn a_child_of_a_command_that_is_over_its_limit_is_ended_too() {
        let dir = tempfile::tempdir().expect("temp dir");
        let late = dir.path().join("late");
        let late_text = late.to_string_lossy().into_owned();
        let body = "(sleep 1; printf late > \"$1\") & sleep 30";
        assert_eq!(
            sh_within(body, &[&late_text], Duration::from_millis(300)),
            None
        );
        std::thread::sleep(Duration::from_millis(1500));
        assert!(!late.exists(), "the child wrote after the limit");
    }

    /// A command that ends with an error, as `claude agents --json` does where it fails, and that
    /// leaves a child which writes a moment later: the child is not ended, since the command ended by
    /// itself, so the file is written and the answer is still nothing.
    #[cfg(unix)]
    #[test]
    fn a_command_that_ends_with_an_error_leaves_its_children_alone() {
        let dir = tempfile::tempdir().expect("temp dir");
        let late = dir.path().join("late");
        let late_text = late.to_string_lossy().into_owned();
        let body = "(sleep 1; printf late > \"$1\") </dev/null >/dev/null 2>&1 & exit 3";
        assert_eq!(sh_within(body, &[&late_text], Duration::from_secs(5)), None);
        std::thread::sleep(Duration::from_millis(1500));
        assert!(late.exists(), "the child was ended with its command");
    }

    #[cfg(unix)]
    #[test]
    fn the_output_comes_back_with_the_locale_set_to_c() {
        assert_eq!(
            sh("printf '%s' \"$LC_ALL\"", &[]).as_deref(),
            Some(&b"C"[..])
        );
    }

    #[cfg(unix)]
    #[test]
    fn arguments_are_passed_as_they_are_and_no_shell_reads_them() {
        assert_eq!(
            sh("printf '%s' \"$1\"", &["a; echo injected"]).as_deref(),
            Some(&b"a; echo injected"[..])
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_failing_command_gives_nothing() {
        assert_eq!(sh("echo partial; exit 3", &[]), None);
    }

    #[cfg(unix)]
    #[test]
    fn what_is_printed_to_stderr_is_not_kept() {
        assert_eq!(
            sh("echo secret-looking text >&2", &[]).as_deref(),
            Some(&b""[..])
        );
    }

    #[cfg(unix)]
    #[test]
    fn output_over_one_mebibyte_gives_nothing() {
        assert_eq!(sh("head -c 1100000 /dev/zero", &[]), None);
    }

    #[cfg(unix)]
    #[test]
    fn a_hanging_command_is_ended_at_its_limit() {
        let began = std::time::Instant::now();
        assert_eq!(sh("sleep 30", &[]), None);
        assert!(
            began.elapsed() < COMMAND_LIMIT + Duration::from_secs(2),
            "took {:?}",
            began.elapsed()
        );
    }

    #[test]
    fn a_command_that_is_not_there_gives_nothing() {
        assert_eq!(
            tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .expect("runtime")
                .block_on(run_capped(Path::new("/nonexistent/made-up-command"), &[])),
            None
        );
    }
}
