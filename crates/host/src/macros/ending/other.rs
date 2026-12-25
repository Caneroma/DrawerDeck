//! Other systems: the script's process group, asked first and then ended.

use std::path::{Path, PathBuf};
use std::time::Duration;

fn signal(leader: u32, signal: i32) {
    if let Ok(group) = i32::try_from(leader)
        && group > 1
    {
        // SAFETY: the script leads a session, so its id is its group's.
        unsafe { libc::kill(-group, signal) };
    }
}

pub(in crate::macros) async fn end(leader: u32, _file: PathBuf) -> bool {
    signal(leader, libc::SIGTERM);
    tokio::time::sleep(Duration::from_secs(3)).await;
    signal(leader, libc::SIGKILL);
    false
}

pub(in crate::macros) fn end_at_once(leader: u32, _file: &Path) {
    if let Ok(pid) = i32::try_from(leader) {
        // SAFETY: a signal to the script's own process.
        unsafe { libc::kill(pid, libc::SIGKILL) };
    }
}
