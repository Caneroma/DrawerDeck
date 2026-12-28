//! Runs `gh` with an explicit argument list (never a shell), a cleaned environment, a time
//! limit and a size limit. Its output is returned to the caller and never logged; an error
//! keeps the text of a failure only so that `state` can sort it, and it is never shown.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use tokio::io::AsyncReadExt;
use tokio::process::Command;

/// The longest one call to `gh` may take.
pub const TIMEOUT: Duration = Duration::from_secs(20);
/// The most output of one call that is kept.
pub const OUTPUT_LIMIT: usize = 256 * 1024;
const STDERR_LIMIT: u64 = 64 * 1024;
/// The variables of the PC that `gh` needs; everything else is left out.
const KEPT: &[&str] = &[
    "PATH",
    "HOME",
    "USER",
    "LOGNAME",
    "LANG",
    "LC_ALL",
    "XDG_CONFIG_HOME",
    "XDG_DATA_HOME",
    "XDG_STATE_HOME",
    "XDG_CACHE_HOME",
    "SSL_CERT_FILE",
    "SSL_CERT_DIR",
    "USERPROFILE",
    "APPDATA",
    "LOCALAPPDATA",
    "SYSTEMROOT",
    "TEMP",
    "TMP",
    "PATHEXT",
    // Read by `docker`, the other tool a link runs with this environment.
    "DOCKER_HOST",
    "DOCKER_CONTEXT",
];

/// The output of a failed call, kept only for `parse` to read. Its `Debug` never shows it.
#[derive(Clone, PartialEq, Eq)]
pub struct Withheld(pub String);

impl std::fmt::Debug for Withheld {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("<withheld>")
    }
}

/// What went wrong with a call. The text of a failure is kept only for `state` to sort, and
/// the output of a failed call only for `parse`: an answer can stand beside a failure.
#[derive(Clone, PartialEq, Eq)]
pub enum CliError {
    NotInstalled,
    Spawn,
    TimedOut,
    TooLarge,
    Exit {
        code: Option<i32>,
        stderr: String,
        stdout: Withheld,
    },
}

/// The text of a failure never shows in a Debug output: it can name a project or an account.
impl std::fmt::Debug for CliError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotInstalled => f.write_str("NotInstalled"),
            Self::Spawn => f.write_str("Spawn"),
            Self::TimedOut => f.write_str("TimedOut"),
            Self::TooLarge => f.write_str("TooLarge"),
            Self::Exit { code, .. } => f
                .debug_struct("Exit")
                .field("code", code)
                .field("stderr", &"<withheld>")
                .field("stdout", &"<withheld>")
                .finish(),
        }
    }
}

/// Reads a stream to its end, keeping the first `limit` bytes; the rest is read and dropped.
async fn keep_first<R: tokio::io::AsyncRead + Unpin>(mut reader: R, limit: u64) -> Vec<u8> {
    let mut kept = Vec::new();
    let mut buffer = [0u8; 8192];
    loop {
        match reader.read(&mut buffer).await {
            Ok(0) | Err(_) => return kept,
            Ok(read) => {
                let room = (limit as usize).saturating_sub(kept.len());
                kept.extend_from_slice(&buffer[..read.min(room)]);
            }
        }
    }
}

/// Finds `gh` on this search path. A file that cannot be run does not count.
pub fn find_in(path: Option<&OsStr>) -> Option<PathBuf> {
    find_among(NAMES, path)
}

/// Finds the first of `names` on this search path that can be run.
pub fn find_among(names: &[&str], path: Option<&OsStr>) -> Option<PathBuf> {
    let path = path?;
    for dir in std::env::split_paths(path) {
        for name in names {
            let candidate = dir.join(name);
            if is_runnable(&candidate) {
                return Some(candidate);
            }
        }
    }
    None
}

/// Finds `gh` on the PATH of this PC now.
pub fn find() -> Option<PathBuf> {
    find_in(std::env::var_os("PATH").as_deref())
}

#[cfg(windows)]
const NAMES: &[&str] = &["gh.exe"];
#[cfg(not(windows))]
const NAMES: &[&str] = &["gh"];

fn is_runnable(path: &Path) -> bool {
    let Ok(metadata) = std::fs::metadata(path) else {
        return false;
    };
    metadata.is_file() && has_run_bit(&metadata)
}

#[cfg(unix)]
fn has_run_bit(metadata: &std::fs::Metadata) -> bool {
    use std::os::unix::fs::PermissionsExt;
    metadata.permissions().mode() & 0o111 != 0
}

#[cfg(not(unix))]
fn has_run_bit(_metadata: &std::fs::Metadata) -> bool {
    true
}

/// The environment `gh` runs in: the kept variables of the PC, and no prompts, no colour, no
/// update notice. With `prompts_off`, `gh` never asks a question; sign-in needs its prompt.
pub fn apply_env(command: &mut Command, prompts_off: bool) {
    command.env_clear();
    for name in KEPT {
        if let Some(value) = std::env::var_os(name) {
            command.env(name, value);
        }
    }
    command
        .env("NO_COLOR", "1")
        .env("GH_NO_UPDATE_NOTIFIER", "1");
    if prompts_off {
        command.env("GH_PROMPT_DISABLED", "1");
    }
    #[cfg(unix)]
    command.env("BROWSER", "true");
}

/// Runs `gh` with `args` and returns its output, with the default limits.
pub async fn run(program: &Path, args: &[&str]) -> Result<String, CliError> {
    run_with(program, args, TIMEOUT, OUTPUT_LIMIT).await
}

/// Runs `gh` with `args`, at most `limit` bytes of output and `timeout` long. A call that
/// runs out is killed; so is one whose output is too large.
pub async fn run_with(
    program: &Path,
    args: &[&str],
    timeout: Duration,
    limit: usize,
) -> Result<String, CliError> {
    let mut command = Command::new(program);
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    crate::process_tree::quiet(command.as_std_mut());
    apply_env(&mut command, true);
    let mut child = command.spawn().map_err(|_| CliError::Spawn)?;
    let mut out = child.stdout.take().ok_or(CliError::Spawn)?;
    let err = child.stderr.take().ok_or(CliError::Spawn)?;
    let work = async {
        // The error text is read beside the output, to its end, so that a long one never
        // holds the tool: only its first part is kept.
        let drain = tokio::spawn(keep_first(err, STDERR_LIMIT));
        let mut stdout = Vec::new();
        (&mut out)
            .take(limit as u64 + 1)
            .read_to_end(&mut stdout)
            .await
            .map_err(|_| CliError::Spawn)?;
        if stdout.len() > limit {
            return Err(CliError::TooLarge);
        }
        let stderr = drain.await.unwrap_or_default();
        let status = child.wait().await.map_err(|_| CliError::Spawn)?;
        let text = String::from_utf8_lossy(&stdout).into_owned();
        if status.success() {
            Ok(text)
        } else {
            Err(CliError::Exit {
                code: status.code(),
                stderr: String::from_utf8_lossy(&stderr).into_owned(),
                stdout: Withheld(text),
            })
        }
    };
    tokio::time::timeout(timeout, work)
        .await
        .unwrap_or(Err(CliError::TimedOut))
}

#[cfg(test)]
#[path = "cli_tests.rs"]
mod tests;
