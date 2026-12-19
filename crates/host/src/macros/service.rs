use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use deck_protocol::{MacroList, MacroRun, MacroRunAck, MacroRunState};
use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::process::{Child, Command};
use tokio::sync::watch;
use tokio::task::JoinHandle;

use super::{MacroDefinition, MacroError, MacroRegistry};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MacroSettings {
    pub max_concurrent: usize,
    pub max_recent_runs: usize,
    pub output_tail_bytes: usize,
}

impl Default for MacroSettings {
    fn default() -> Self {
        Self {
            max_concurrent: 4,
            max_recent_runs: 20,
            output_tail_bytes: 8192,
        }
    }
}

#[derive(Clone)]
pub struct MacroService {
    inner: Arc<Inner>,
}

struct Inner {
    registry: MacroRegistry,
    settings: MacroSettings,
    tx: watch::Sender<MacroList>,
    runs: Mutex<Vec<MacroRun>>,
}

impl Inner {
    fn lock_runs(&self) -> std::sync::MutexGuard<'_, Vec<MacroRun>> {
        self.runs
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn publish(&self, runs: &[MacroRun]) {
        self.tx.send_replace(MacroList {
            macros: self.registry.metadata(),
            runs: runs.to_vec(),
        });
    }
}

impl MacroService {
    pub fn new(registry: MacroRegistry, settings: MacroSettings) -> Self {
        let initial = MacroList {
            macros: registry.metadata(),
            runs: Vec::new(),
        };
        let (tx, _receiver) = watch::channel(initial);
        Self {
            inner: Arc::new(Inner {
                registry,
                settings,
                tx,
                runs: Mutex::new(Vec::new()),
            }),
        }
    }

    pub fn catalog(&self) -> MacroList {
        self.inner.tx.borrow().clone()
    }

    pub fn subscribe(&self) -> watch::Receiver<MacroList> {
        self.inner.tx.subscribe()
    }

    pub fn run(
        &self,
        macro_id: &str,
        confirm_acknowledged: bool,
    ) -> Result<MacroRunAck, MacroError> {
        let definition = self
            .inner
            .registry
            .get(macro_id)
            .cloned()
            .ok_or_else(|| MacroError::NotFound(macro_id.to_string()))?;

        if definition.confirm && !confirm_acknowledged {
            return Err(MacroError::ConfirmRequired);
        }

        if tokio::runtime::Handle::try_current().is_err() {
            return Err(MacroError::Internal(
                "macro runner requires a tokio runtime".to_string(),
            ));
        }

        let run_id = uuid::Uuid::new_v4().to_string();
        let started_at_ms = now_ms();

        {
            let mut runs = self.inner.lock_runs();
            let active = runs
                .iter()
                .filter(|run| run.state == MacroRunState::Running as i32)
                .count();
            let same_macro_running = runs.iter().any(|run| {
                run.macro_id == definition.id && run.state == MacroRunState::Running as i32
            });
            if same_macro_running || active >= self.inner.settings.max_concurrent {
                return Err(MacroError::Busy);
            }

            runs.insert(
                0,
                MacroRun {
                    run_id: run_id.clone(),
                    macro_id: definition.id.clone(),
                    macro_label: definition.label.clone(),
                    state: MacroRunState::Running as i32,
                    exit_code: None,
                    started_at_ms,
                    finished_at_ms: 0,
                    output_tail: String::new(),
                    error: String::new(),
                },
            );
            truncate_runs(&mut runs, self.inner.settings.max_recent_runs);
            self.inner.publish(&runs);
        }

        tracing::info!(macro_id = %definition.id, run_id = %run_id, "macro run started");

        let inner = Arc::clone(&self.inner);
        let task_run_id = run_id.clone();
        tokio::spawn(async move {
            execute_run(inner, definition, task_run_id).await;
        });

        Ok(MacroRunAck { run_id })
    }
}

fn truncate_runs(runs: &mut Vec<MacroRun>, max_recent_runs: usize) {
    while runs.len() > max_recent_runs {
        let Some(index) = runs
            .iter()
            .rposition(|run| run.state != MacroRunState::Running as i32)
        else {
            break;
        };
        runs.remove(index);
    }
}

struct RunOutcome {
    state: MacroRunState,
    exit_code: Option<i32>,
    output_tail: String,
    error: String,
}

async fn execute_run(inner: Arc<Inner>, definition: MacroDefinition, run_id: String) {
    let tail_limit = inner.settings.output_tail_bytes;
    let timeout_secs = definition.timeout_secs;

    let mut command = Command::new(&definition.command);
    command
        .args(&definition.args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    if let Some(cwd) = &definition.cwd {
        command.current_dir(cwd);
    }
    for (key, value) in &definition.env {
        command.env(key, value);
    }
    configure_process_group(&mut command);

    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(error) => {
            finish_run(
                &inner,
                &run_id,
                RunOutcome {
                    state: MacroRunState::Failed,
                    exit_code: None,
                    output_tail: String::new(),
                    error: format!("failed to start process: {error}"),
                },
            );
            return;
        }
    };
    let pid = child.id();

    let stdout_tail = Arc::new(Mutex::new(TailBuffer::new(tail_limit)));
    let stderr_tail = Arc::new(Mutex::new(TailBuffer::new(tail_limit)));
    let stdout_task = child
        .stdout
        .take()
        .map(|stdout| tokio::spawn(drain_tail(stdout, Arc::clone(&stdout_tail))));
    let stderr_task = child
        .stderr
        .take()
        .map(|stderr| tokio::spawn(drain_tail(stderr, Arc::clone(&stderr_tail))));

    let outcome = match tokio::time::timeout(Duration::from_secs(timeout_secs), child.wait()).await
    {
        Ok(Ok(status)) => {
            let output = collect_output(
                stdout_task,
                stderr_task,
                &stdout_tail,
                &stderr_tail,
                tail_limit,
            )
            .await;
            match status.code() {
                Some(0) => RunOutcome {
                    state: MacroRunState::Succeeded,
                    exit_code: Some(0),
                    output_tail: output,
                    error: String::new(),
                },
                Some(code) => RunOutcome {
                    state: MacroRunState::Failed,
                    exit_code: Some(code),
                    output_tail: output,
                    error: format!("exited with code {code}"),
                },
                None => RunOutcome {
                    state: MacroRunState::Failed,
                    exit_code: None,
                    output_tail: output,
                    error: "process terminated by signal".to_string(),
                },
            }
        }
        Ok(Err(error)) => {
            terminate_process_tree(&mut child, pid).await;
            let output = collect_output(
                stdout_task,
                stderr_task,
                &stdout_tail,
                &stderr_tail,
                tail_limit,
            )
            .await;
            RunOutcome {
                state: MacroRunState::Failed,
                exit_code: None,
                output_tail: output,
                error: format!("failed to wait for process: {error}"),
            }
        }
        Err(_) => {
            terminate_process_tree(&mut child, pid).await;
            let output = collect_output(
                stdout_task,
                stderr_task,
                &stdout_tail,
                &stderr_tail,
                tail_limit,
            )
            .await;
            RunOutcome {
                state: MacroRunState::TimedOut,
                exit_code: None,
                output_tail: output,
                error: format!("timed out after {timeout_secs} seconds"),
            }
        }
    };

    finish_run(&inner, &run_id, outcome);
}

fn finish_run(inner: &Inner, run_id: &str, outcome: RunOutcome) {
    let RunOutcome {
        state,
        exit_code,
        output_tail,
        error,
    } = outcome;
    let finished_at_ms = now_ms();

    let mut runs = inner.lock_runs();
    let macro_id = {
        let Some(run) = runs.iter_mut().find(|run| run.run_id == run_id) else {
            return;
        };
        run.state = state as i32;
        run.exit_code = exit_code;
        run.output_tail = output_tail;
        run.error = error;
        run.finished_at_ms = finished_at_ms.max(run.started_at_ms);
        run.macro_id.clone()
    };

    let state_name = match state {
        MacroRunState::Succeeded => "SUCCEEDED",
        MacroRunState::Failed => "FAILED",
        MacroRunState::TimedOut => "TIMED_OUT",
        _ => "UNKNOWN",
    };
    match state {
        MacroRunState::Failed | MacroRunState::TimedOut => {
            tracing::warn!(
                macro_id = %macro_id,
                run_id = %run_id,
                state = state_name,
                ?exit_code,
                "macro run finished"
            );
        }
        _ => {
            tracing::info!(
                macro_id = %macro_id,
                run_id = %run_id,
                state = state_name,
                ?exit_code,
                "macro run finished"
            );
        }
    }

    truncate_runs(&mut runs, inner.settings.max_recent_runs);
    inner.publish(&runs);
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

    fn snapshot(&self) -> Vec<u8> {
        self.bytes.clone()
    }
}

async fn drain_tail<R>(mut reader: R, tail: Arc<Mutex<TailBuffer>>)
where
    R: AsyncRead + Unpin,
{
    let mut chunk = [0u8; 4096];
    loop {
        match reader.read(&mut chunk).await {
            Ok(0) | Err(_) => break,
            Ok(read) => {
                let mut buffer = tail.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
                buffer.push(&chunk[..read]);
            }
        }
    }
}

async fn finish_reader(mut task: JoinHandle<()>) {
    if tokio::time::timeout(Duration::from_millis(500), &mut task)
        .await
        .is_err()
    {
        task.abort();
        let _ = task.await;
    }
}

async fn collect_output(
    stdout_task: Option<JoinHandle<()>>,
    stderr_task: Option<JoinHandle<()>>,
    stdout_tail: &Arc<Mutex<TailBuffer>>,
    stderr_tail: &Arc<Mutex<TailBuffer>>,
    limit: usize,
) -> String {
    if let Some(task) = stdout_task {
        finish_reader(task).await;
    }
    if let Some(task) = stderr_task {
        finish_reader(task).await;
    }
    let stdout = stdout_tail
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .snapshot();
    let stderr = stderr_tail
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .snapshot();
    combine_output(&stdout, &stderr, limit)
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

async fn terminate_process_tree(child: &mut Child, pid: Option<u32>) {
    kill_tree(pid);
    if tokio::time::timeout(Duration::from_secs(1), child.wait())
        .await
        .is_err()
    {
        let _ = tokio::time::timeout(Duration::from_secs(1), child.kill()).await;
        let _ = tokio::time::timeout(Duration::from_secs(1), child.wait()).await;
    }
}

#[cfg(unix)]
fn configure_process_group(command: &mut Command) {
    use std::os::unix::process::CommandExt;
    command.as_std_mut().process_group(0);
}

#[cfg(not(unix))]
fn configure_process_group(_command: &mut Command) {}

#[cfg(unix)]
fn kill_tree(pid: Option<u32>) {
    let Some(pid) = pid.and_then(|pid| i32::try_from(pid).ok()) else {
        return;
    };
    if pid <= 0 {
        return;
    }
    // SAFETY: the child was spawned with process_group(0), so its pid is the
    // process group id; a negative pid signals that whole group.
    unsafe {
        libc::kill(-pid, libc::SIGKILL);
    }
}

#[cfg(windows)]
fn kill_tree(pid: Option<u32>) {
    let Some(pid) = pid else {
        return;
    };
    let pid = pid.to_string();
    let _ = std::process::Command::new("taskkill")
        .args(["/PID", pid.as_str(), "/T", "/F"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

#[cfg(not(any(unix, windows)))]
fn kill_tree(_pid: Option<u32>) {}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis().min(u64::MAX as u128) as u64)
        .unwrap_or(0)
}
