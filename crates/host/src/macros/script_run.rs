//! A script's process. It is waited for until it ends by itself, a person stops
//! it, or a limit that was written for it is over. Its printed lines are kept up
//! to a size. Nothing it opened is closed with it, also when it prints after its
//! script is gone.

use std::io::{PipeReader, Read};
use std::path::{Path, PathBuf};
use std::process::{ExitStatus, Stdio};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use tokio::process::Command;
use tokio::sync::{Notify, oneshot};

use super::ending;

/// How long the last printed lines may take once the script has ended.
const LAST_LINES: Duration = Duration::from_millis(500);
/// How long a script that was ended may take to be gone.
const GONE: Duration = Duration::from_secs(2);

/// How the run ended.
pub(crate) enum Ended {
    ByItself(std::io::Result<ExitStatus>),
    Stopped,
    TookTooLong,
}

pub(crate) struct Finished {
    pub(crate) ended: Ended,
    /// The last of what it printed, out and error together.
    pub(crate) output: String,
    /// The last of what it printed to its output alone.
    pub(crate) stdout: String,
}

/// Runs `command`, whose script text is in `file`. `command` has its input,
/// output and session set here.
pub(crate) async fn run(
    mut command: Command,
    file: &Path,
    limit: Option<Duration>,
    stop: &Notify,
    tail_limit: usize,
) -> std::io::Result<Finished> {
    let (out, out_end) = std::io::pipe()?;
    let (err, err_end) = std::io::pipe()?;
    let kept = [out.try_clone()?, err.try_clone()?];
    command.stdin(Stdio::null()).stdout(out_end).stderr(err_end);
    // Its own session on Unix, no console window on Windows: a script's window is never meant to show.
    crate::process_tree::unseen(&mut command);
    let mut child = command.spawn()?;
    // The command holds the other ends of the pipes.
    drop(command);
    let mut running = Running {
        leader: child.id(),
        file: file.to_path_buf(),
        pipes: Some(kept),
    };
    let (out, out_done) = drain(out, tail_limit);
    let (err, err_done) = drain(err, tail_limit);

    let limit_over = async {
        match limit {
            Some(limit) => tokio::time::sleep(limit).await,
            None => std::future::pending().await,
        }
    };
    let ended = tokio::select! {
        status = child.wait() => Ended::ByItself(status),
        () = stop.notified() => Ended::Stopped,
        () = limit_over => Ended::TookTooLong,
    };
    if !matches!(ended, Ended::ByItself(_))
        && let Some(leader) = running.leader
    {
        if ending::end(leader, running.file.clone()).await {
            // It is a program with a window now: waited for so that no zombie stays.
            tokio::spawn(async move { child.wait().await });
        } else {
            let _ = tokio::time::timeout(GONE, child.wait()).await;
        }
    }
    // Waited for: its number may be another's from now on.
    running.leader = None;

    let printed_all = tokio::time::timeout(LAST_LINES, async {
        let _ = out_done.await;
        let _ = err_done.await;
    })
    .await
    .is_ok();
    if printed_all {
        running.pipes = None;
    }
    // Something it opened may still print: whoever does is left a reader.
    drop(running);

    let stdout = String::from_utf8_lossy(&snapshot(&out)).into_owned();
    Ok(Finished {
        ended,
        output: combine_output(&snapshot(&out), &snapshot(&err), tail_limit),
        stdout,
    })
}

/// A script that runs. Dropped when the run is over, or when the app ends.
struct Running {
    leader: Option<u32>,
    file: PathBuf,
    /// The reading ends of what it prints into, while something may still print.
    pipes: Option<[PipeReader; 2]>,
}

impl Drop for Running {
    fn drop(&mut self) {
        // Still running means the app ends now: the script's own process goes.
        if let Some(leader) = self.leader {
            ending::end_at_once(leader, &self.file);
        }
        if let Some(pipes) = self.pipes.take() {
            pipes.into_iter().for_each(keep_reading);
        }
    }
}

/// A program the script opened prints into a pipe that must have a reader, also
/// after this app has ended: a `cat` that throws it away, gone when nobody
/// prints any more. Without one the program would be ended at its next line.
#[cfg(unix)]
fn keep_reading(pipe: PipeReader) {
    use std::os::unix::process::CommandExt as _;

    let mut cat = std::process::Command::new("cat");
    cat.stdin(Stdio::from(pipe))
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .current_dir("/");
    // SAFETY: only `setsid`, a system call, between fork and exec.
    unsafe {
        cat.pre_exec(|| {
            libc::setsid();
            Ok(())
        });
    }
    if let Ok(mut cat) = cat.spawn() {
        std::thread::spawn(move || cat.wait());
    }
}

/// On Windows printing into a pipe nobody reads is an error, not the end.
#[cfg(not(unix))]
fn keep_reading(_pipe: PipeReader) {}

/// Reads a pipe to its end on a thread of its own, keeping the last `cap` bytes.
fn drain(mut pipe: PipeReader, cap: usize) -> (Arc<Mutex<TailBuffer>>, oneshot::Receiver<()>) {
    let tail = Arc::new(Mutex::new(TailBuffer::new(cap)));
    let (done, ended) = oneshot::channel();
    let into = Arc::clone(&tail);
    std::thread::spawn(move || {
        let mut chunk = [0u8; 4096];
        loop {
            match pipe.read(&mut chunk) {
                Ok(0) => break,
                Ok(read) => into
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .push(&chunk[..read]),
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
                Err(_) => break,
            }
        }
        let _ = done.send(());
    });
    (tail, ended)
}

struct TailBuffer {
    bytes: Vec<u8>,
    cap: usize,
}

impl TailBuffer {
    fn new(cap: usize) -> Self {
        Self {
            bytes: Vec::new(),
            cap,
        }
    }

    fn push(&mut self, chunk: &[u8]) {
        if self.cap == 0 {
            return;
        }
        if chunk.len() >= self.cap {
            self.bytes.clear();
            self.bytes
                .extend_from_slice(&chunk[chunk.len() - self.cap..]);
            return;
        }
        self.bytes.extend_from_slice(chunk);
        if self.bytes.len() > self.cap {
            let excess = self.bytes.len() - self.cap;
            self.bytes.drain(..excess);
        }
    }
}

fn snapshot(tail: &Mutex<TailBuffer>) -> Vec<u8> {
    tail.lock()
        .unwrap_or_else(PoisonError::into_inner)
        .bytes
        .clone()
}

fn combine_output(stdout: &[u8], stderr: &[u8], limit: usize) -> String {
    let mut combined = Vec::new();
    if !stdout.is_empty() {
        combined.extend_from_slice(b"[stdout]\n");
        combined.extend_from_slice(stdout);
    }
    if !stderr.is_empty() {
        if !combined.is_empty() {
            combined.push(b'\n');
        }
        combined.extend_from_slice(b"[stderr]\n");
        combined.extend_from_slice(stderr);
    }
    let text = String::from_utf8_lossy(&combined);
    truncate_tail_utf8(&text, limit)
}

fn truncate_tail_utf8(text: &str, limit: usize) -> String {
    if text.len() <= limit {
        return text.to_string();
    }
    let mut start = text.len() - limit;
    while start < text.len() && !text.is_char_boundary(start) {
        start += 1;
    }
    text[start..].to_string()
}
