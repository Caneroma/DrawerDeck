use std::collections::{BTreeMap, HashSet};
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::{Arc, Mutex, PoisonError, RwLock, RwLockReadGuard};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use deck_protocol::{MacroList, MacroRun, MacroRunAck, MacroRunState};
use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::process::{Child, Command};
use tokio::sync::watch;
use tokio::task::JoinHandle;

use super::actions::{MacroActions, SystemMacroActions, chord_from_keys};
use super::icon_files::MacroIcons;
use super::icons::SiteIcon;
use super::registry::{MacroKind, url_host};
use super::script::{ScriptFile, find_on_path, script_command, script_path};
use super::{MacroDefinition, MacroError, MacroRegistry};

const PRESS_FAILED: &str = "Couldn't press the keys on this PC";
const OPEN_LINK_FAILED: &str = "Couldn't open the link on this PC";
const INTERPRETER_NOT_FOUND: &str = "Interpreter not found on this PC";
const SCRIPT_FILE_FAILED: &str = "Couldn't write the script file on this PC";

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
    registry: RwLock<MacroRegistry>,
    settings: MacroSettings,
    actions: Arc<dyn MacroActions>,
    tx: watch::Sender<MacroList>,
    runs: Mutex<Vec<MacroRun>>,
    icons: Option<MacroIcons>,
}

impl Inner {
    fn lock_runs(&self) -> std::sync::MutexGuard<'_, Vec<MacroRun>> {
        self.runs
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn read_registry(&self) -> RwLockReadGuard<'_, MacroRegistry> {
        self.registry.read().unwrap_or_else(PoisonError::into_inner)
    }

    fn publish(&self, runs: &[MacroRun]) {
        self.tx.send_replace(MacroList {
            macros: self.read_registry().metadata(),
            runs: runs.to_vec(),
        });
    }
}

/// Hashes of every site icon that a macro in `definitions` refers to.
pub(super) fn referenced_icons(definitions: &[MacroDefinition]) -> HashSet<String> {
    definitions
        .iter()
        .filter_map(|definition| definition.site_icon.clone())
        .collect()
}

impl MacroService {
    /// Service whose hotkey macros report input as unsupported.
    pub fn new(registry: MacroRegistry, settings: MacroSettings) -> Self {
        Self::with_actions(
            registry,
            settings,
            Arc::new(SystemMacroActions::without_input()),
        )
    }

    pub fn with_actions(
        registry: MacroRegistry,
        settings: MacroSettings,
        actions: Arc<dyn MacroActions>,
    ) -> Self {
        Self::build(registry, settings, actions, None)
    }

    /// Like `with_actions`, and serves site icons stored in `icon_dir`.
    pub fn with_icon_dir(
        registry: MacroRegistry,
        settings: MacroSettings,
        actions: Arc<dyn MacroActions>,
        icon_dir: PathBuf,
    ) -> Self {
        Self::build(registry, settings, actions, Some(MacroIcons::new(icon_dir)))
    }

    fn build(
        registry: MacroRegistry,
        settings: MacroSettings,
        actions: Arc<dyn MacroActions>,
        icons: Option<MacroIcons>,
    ) -> Self {
        let initial = MacroList {
            macros: registry.metadata(),
            runs: Vec::new(),
        };
        let (tx, _receiver) = watch::channel(initial);
        Self {
            inner: Arc::new(Inner {
                registry: RwLock::new(registry),
                settings,
                actions,
                tx,
                runs: Mutex::new(Vec::new()),
                icons,
            }),
        }
    }

    /// The stored site icon for a macro. A missing macro, a macro without an
    /// icon, and an icon file that is gone all report `NotFound`.
    pub fn site_icon(&self, macro_id: &str) -> Result<Arc<SiteIcon>, MacroError> {
        let hash = {
            let registry = self.inner.read_registry();
            let definition = registry
                .get(macro_id)
                .ok_or_else(|| MacroError::NotFound(macro_id.to_string()))?;
            definition
                .site_icon
                .clone()
                .ok_or_else(|| MacroError::NotFound(macro_id.to_string()))?
        };
        let icons = self
            .inner
            .icons
            .as_ref()
            .ok_or_else(|| MacroError::NotFound(macro_id.to_string()))?;
        icons.read(&hash)
    }

    /// Deletes stored site icons that no macro refers to. Called at startup.
    pub fn sweep_icons(&self) {
        let Some(icons) = self.inner.icons.as_ref() else {
            return;
        };
        icons.sweep(&referenced_icons(&self.definitions()));
    }

    /// The icon store, when this service has one. Used by `MacroStore`.
    pub(super) fn icons(&self) -> Option<&MacroIcons> {
        self.inner.icons.as_ref()
    }

    pub fn catalog(&self) -> MacroList {
        self.inner.tx.borrow().clone()
    }

    /// Every definition in catalog order, including the command data that phones never see.
    pub fn definitions(&self) -> Vec<MacroDefinition> {
        self.inner.read_registry().macros().to_vec()
    }

    /// Makes `registry` the live catalog and publishes it to watchers. Runs that
    /// are already in progress keep their definition and run to the end.
    pub fn replace_registry(&self, registry: MacroRegistry) {
        let runs = self.inner.lock_runs();
        *self
            .inner
            .registry
            .write()
            .unwrap_or_else(PoisonError::into_inner) = registry;
        self.inner.publish(&runs);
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
            .read_registry()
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

        tracing::info!(
            macro_id = %definition.id,
            kind = definition.kind.as_str(),
            run_id = %run_id,
            "macro run started"
        );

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
    let outcome = match definition.kind {
        MacroKind::Command => {
            run_process(
                &inner,
                ProcessSpec {
                    program: &definition.command,
                    args: &definition.args,
                    cwd: definition.cwd.as_deref(),
                    env: &definition.env,
                    timeout_secs: definition.timeout_secs,
                    capture_output: true,
                },
            )
            .await
        }
        MacroKind::Hotkey => run_hotkey(&inner, &definition),
        MacroKind::Url => run_url(&inner, &definition).await,
        MacroKind::Script => run_script(&inner, &definition, &run_id).await,
    };
    finish_run(&inner, &run_id, outcome);
}

async fn run_script(inner: &Inner, definition: &MacroDefinition, run_id: &str) -> RunOutcome {
    let failed = |error: &str| RunOutcome {
        state: MacroRunState::Failed,
        exit_code: None,
        output_tail: String::new(),
        error: error.to_string(),
    };
    let Some(interpreter) = definition.interpreter else {
        return failed(INTERPRETER_NOT_FOUND);
    };
    let path = script_path(&std::env::temp_dir(), run_id, interpreter);
    let Some(argv) = script_command(
        interpreter,
        cfg!(windows),
        &path.to_string_lossy(),
        &find_on_path,
    ) else {
        return failed(INTERPRETER_NOT_FOUND);
    };
    let Ok(script_file) = ScriptFile::create(path, &definition.script) else {
        return failed(SCRIPT_FILE_FAILED);
    };
    let Some((program, args)) = argv.split_first() else {
        return failed(INTERPRETER_NOT_FOUND);
    };
    let no_env = BTreeMap::new();
    let outcome = run_process(
        inner,
        ProcessSpec {
            program,
            args,
            cwd: None,
            env: &no_env,
            timeout_secs: definition.timeout_secs,
            capture_output: true,
        },
    )
    .await;
    drop(script_file);
    outcome
}

fn run_hotkey(inner: &Inner, definition: &MacroDefinition) -> RunOutcome {
    let failed = || RunOutcome {
        state: MacroRunState::Failed,
        exit_code: None,
        output_tail: String::new(),
        error: PRESS_FAILED.to_string(),
    };
    let Some((modifiers, key)) = chord_from_keys(&definition.keys) else {
        return failed();
    };
    match inner.actions.press_chord(&modifiers, key) {
        Ok(()) => RunOutcome {
            state: MacroRunState::Succeeded,
            exit_code: None,
            output_tail: format!("Pressed {}", definition.keys.join("+")),
            error: String::new(),
        },
        Err(_) => failed(),
    }
}

async fn run_url(inner: &Inner, definition: &MacroDefinition) -> RunOutcome {
    let Some(host) = url_host(&definition.url) else {
        return RunOutcome {
            state: MacroRunState::Failed,
            exit_code: None,
            output_tail: String::new(),
            error: OPEN_LINK_FAILED.to_string(),
        };
    };
    let (program, args) = inner.actions.open_url_command(&definition.url);
    let no_env = BTreeMap::new();
    let outcome = run_process(
        inner,
        ProcessSpec {
            program: &program,
            args: &args,
            cwd: None,
            env: &no_env,
            timeout_secs: definition.timeout_secs,
            capture_output: false,
        },
    )
    .await;

    match outcome.state {
        MacroRunState::Succeeded => RunOutcome {
            state: MacroRunState::Succeeded,
            exit_code: Some(0),
            output_tail: format!("Opened {host}"),
            error: String::new(),
        },
        MacroRunState::TimedOut => RunOutcome {
            output_tail: String::new(),
            ..outcome
        },
        _ => RunOutcome {
            state: MacroRunState::Failed,
            exit_code: outcome.exit_code,
            output_tail: String::new(),
            error: OPEN_LINK_FAILED.to_string(),
        },
    }
}

struct ProcessSpec<'a> {
    program: &'a str,
    args: &'a [String],
    cwd: Option<&'a str>,
    env: &'a BTreeMap<String, String>,
    timeout_secs: u64,
    capture_output: bool,
}

async fn run_process(inner: &Inner, spec: ProcessSpec<'_>) -> RunOutcome {
    let tail_limit = inner.settings.output_tail_bytes;
    let timeout_secs = spec.timeout_secs;

    let mut command = Command::new(spec.program);
    command
        .args(spec.args)
        .stdin(Stdio::null())
        .kill_on_drop(true);
    if spec.capture_output {
        command.stdout(Stdio::piped()).stderr(Stdio::piped());
    } else {
        command.stdout(Stdio::null()).stderr(Stdio::null());
    }
    if let Some(cwd) = spec.cwd {
        command.current_dir(cwd);
    }
    for (key, value) in spec.env {
        command.env(key, value);
    }
    configure_process_group(&mut command);

    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(error) => {
            return RunOutcome {
                state: MacroRunState::Failed,
                exit_code: None,
                output_tail: String::new(),
                error: format!("failed to start process: {error}"),
            };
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

    match tokio::time::timeout(Duration::from_secs(timeout_secs), child.wait()).await {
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
    }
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
