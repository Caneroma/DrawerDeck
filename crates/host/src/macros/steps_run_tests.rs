//! A button of several steps run: the checks before the first step, the steps in order,
//! the states published, a failed step, a stop, a start from a later step, the busy rule,
//! a change to the button, and the dev host's pretended run. Nothing real is pressed,
//! opened or set: the actions and the sound are pretended here.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use deck_protocol::{MacroRun, MacroRunState, Modifier, RunStepState};

use super::actions::MacroActions;
use super::keys_to::KeysTo;
use super::program_keys::{Desk, DeskError, ProgramLook, Window};
use super::{MacroError, MacroRegistry, MacroService, MacroSettings};
use crate::input::InputError;
use crate::levels::outputs::Outputs;
use crate::levels::tools::{LevelTools, Stream};
use crate::programs::shown_windows::{Processes, Stat};

const WAIT: &str = r#"
[[macros]]
id = "work"
label = "Work"
kind = "steps"
"#;

/// Pretended actions: keys are recorded and never pressed; the link opener is a script
/// that counts its runs in `opened` (a file in the test's folder).
struct FakeActions {
    desk: Option<Arc<dyn Desk>>,
    pretend: bool,
    keys: bool,
    presses: Mutex<Vec<(Vec<Modifier>, String)>>,
    opener: String,
}

impl FakeActions {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            pretend: false,
            keys: true,
            presses: Mutex::new(Vec::new()),
            desk: None,
            opener: "exit 0".to_string(),
        })
    }

    fn pretending() -> Arc<Self> {
        Arc::new(Self {
            pretend: true,
            keys: false,
            presses: Mutex::new(Vec::new()),
            desk: None,
            opener: "exit 0".to_string(),
        })
    }

    fn without_keys() -> Arc<Self> {
        Arc::new(Self {
            pretend: false,
            keys: false,
            presses: Mutex::new(Vec::new()),
            desk: None,
            opener: "exit 0".to_string(),
        })
    }

    fn with_desk(desk: Arc<dyn Desk>) -> Arc<Self> {
        Arc::new(Self {
            desk: Some(desk),
            pretend: false,
            keys: true,
            presses: Mutex::new(Vec::new()),
            opener: "exit 0".to_string(),
        })
    }

    fn presses(&self) -> usize {
        self.presses.lock().expect("presses lock").len()
    }
}

impl MacroActions for FakeActions {
    fn press_chord(&self, modifiers: &[Modifier], key: &str) -> Result<(), InputError> {
        self.presses
            .lock()
            .expect("presses lock")
            .push((modifiers.to_vec(), key.to_string()));
        Ok(())
    }

    fn open_url_command(&self, url: &str) -> (String, Vec<String>) {
        (
            "sh".to_string(),
            vec!["-c".to_string(), self.opener.clone(), url.to_string()],
        )
    }

    fn pretend(&self) -> bool {
        self.pretend
    }

    fn keys_ready(&self) -> bool {
        self.keys
    }

    fn desk(&self) -> Option<Arc<dyn Desk>> {
        self.desk.clone()
    }
}

/// A pretended sound: it holds one level, takes a set unless `refuse`, and counts the sets.
struct FakeSound {
    /// Run each time the level is read: a test changes the button while it is read.
    hook: Mutex<Option<Box<dyn FnMut() + Send>>>,
    level: Mutex<f64>,
    sets: Mutex<Vec<f64>>,
    refuse: bool,
}

impl FakeSound {
    fn new(refuse: bool) -> Arc<Self> {
        Arc::new(Self {
            hook: Mutex::new(None),
            level: Mutex::new(0.2),
            sets: Mutex::new(Vec::new()),
            refuse,
        })
    }
}

#[async_trait]
impl LevelTools for FakeSound {
    async fn pc(&self) -> Option<f64> {
        if let Some(hook) = self.hook.lock().expect("hook lock").as_mut() {
            hook();
        }
        Some(*self.level.lock().expect("level lock"))
    }
    async fn set_pc(&self, value: f64) -> bool {
        self.sets.lock().expect("sets lock").push(value);
        if self.refuse {
            return false;
        }
        *self.level.lock().expect("level lock") = value;
        true
    }
    async fn mic(&self) -> Option<f64> {
        None
    }
    async fn set_mic(&self, _value: f64) -> bool {
        false
    }
    async fn light(&self) -> Option<f64> {
        None
    }
    async fn set_light(&self, _value: f64) -> bool {
        false
    }
    async fn streams(&self, _command: &str, _args: &[String]) -> Option<Vec<Stream>> {
        None
    }
    async fn set_stream(&self, _id: u64, _value: f64) -> bool {
        false
    }
    async fn press(&self, _modifiers: &[Modifier], _key: &str) -> bool {
        false
    }
    fn keys_available(&self) -> bool {
        false
    }
    async fn outputs(&self) -> Option<Outputs> {
        None
    }
}

fn button(steps: &str) -> String {
    format!("{WAIT}{steps}")
}

fn service(toml: &str, actions: Arc<FakeActions>) -> MacroService {
    let registry = MacroRegistry::from_toml(toml).expect("valid macros");
    MacroService::with_actions(registry, MacroSettings::default(), actions)
}

/// The run's last state, once it has ended. The steps are read as the list publishes them.
async fn ended(macros: &MacroService, run_id: &str) -> MacroRun {
    let mut watch = macros.subscribe();
    loop {
        let found = watch
            .borrow_and_update()
            .runs
            .iter()
            .find(|run| run.run_id == run_id)
            .cloned();
        if let Some(run) = found.filter(|run| run.state != MacroRunState::Running as i32) {
            return run;
        }
        tokio::time::timeout(Duration::from_secs(60), watch.changed())
            .await
            .expect("the run ends in time")
            .expect("the list is kept");
    }
}

/// Waits until step `index` of the run is running.
async fn running_step(macros: &MacroService, run_id: &str, index: usize) {
    let mut watch = macros.subscribe();
    loop {
        let running = watch.borrow_and_update().runs.iter().any(|run| {
            run.run_id == run_id
                && run
                    .steps
                    .get(index)
                    .is_some_and(|step| step.state == RunStepState::Running as i32)
        });
        if running {
            return;
        }
        tokio::time::timeout(Duration::from_secs(10), watch.changed())
            .await
            .expect("the step starts in time")
            .expect("the list is kept");
    }
}

fn states(run: &MacroRun) -> Vec<i32> {
    run.steps.iter().map(|step| step.state).collect()
}

const DONE: i32 = RunStepState::Done as i32;
const SKIPPED: i32 = RunStepState::Skipped as i32;
const FAILED: i32 = RunStepState::Failed as i32;

const WAIT_ONE: &str = "\n[[macros.step]]\nkind = \"wait\"\nseconds = 1\n";

#[tokio::test]
async fn each_step_runs_in_order_and_its_state_is_published() {
    let actions = FakeActions::new();
    let macros = service(
        &button(&format!(
            "{WAIT_ONE}\n[[macros.step]]\nkind = \"volume\"\nvolume = 60\n{WAIT_ONE}"
        )),
        actions,
    );
    let sound = FakeSound::new(false);
    macros.watch_sound(sound.clone());
    let _watching = macros.watcher_guard();
    let ack = macros
        .run_checked("work", false, 0)
        .await
        .expect("the run starts");
    let run = ended(&macros, &ack.run_id).await;
    assert_eq!(run.state, MacroRunState::Succeeded as i32, "{run:?}");
    assert_eq!(states(&run), [DONE, DONE, DONE]);
    assert_eq!(run.steps[1].name, "Volume 60%");
    assert_eq!(run.steps[0].name, "Wait 1 s");
    assert_eq!(
        *sound.sets.lock().expect("sets"),
        [0.6],
        "the level is set once"
    );
    assert!(!run.stopped);
    assert!(run.error.is_empty());
}

#[tokio::test]
async fn a_step_that_cannot_work_refuses_the_run_and_nothing_runs() {
    let actions = FakeActions::new();
    let macros = service(
        &button(
            "\n[[macros.step]]\nkind = \"open\"\ncommand = \"deck-no-such-program-xyz\"\n\n[[macros.step]]\nkind = \"volume\"\nvolume = 10\n",
        ),
        actions,
    );
    let sound = FakeSound::new(false);
    macros.watch_sound(sound.clone());
    let refused = macros
        .run_checked("work", false, 0)
        .await
        .expect_err("refused");
    assert!(
        matches!(&refused, MacroError::NotReady(words) if words == "Not ready: deck-no-such-program-xyz is not on this PC."),
        "{refused:?}"
    );
    assert!(
        sound.sets.lock().expect("sets").is_empty(),
        "nothing was set"
    );
    assert!(macros.catalog().runs.is_empty(), "no run was made");
}

#[tokio::test]
async fn a_refused_run_opens_no_link_before_it_is_refused() {
    let folder = tempfile::tempdir().expect("temp dir");
    let counted = folder.path().join("opened");
    let actions = Arc::new(FakeActions {
        pretend: false,
        keys: true,
        presses: Mutex::new(Vec::new()),
        desk: None,
        opener: format!("echo opened >> '{}'", counted.display()),
    });
    let macros = service(
        &button(
            "\n[[macros.step]]\nkind = \"open\"\nurl = \"https://example.com/\"\n\n[[macros.step]]\nkind = \"open\"\ncommand = \"deck-no-such-program-xyz\"\n",
        ),
        actions,
    );
    let refused = macros
        .run_checked("work", false, 0)
        .await
        .expect_err("refused");
    assert!(matches!(refused, MacroError::NotReady(_)), "{refused:?}");
    assert!(!counted.exists(), "the link's opener was not run");
}

#[tokio::test]
async fn keys_that_cannot_be_pressed_refuse_the_run_before_any_step() {
    let actions = FakeActions::without_keys();
    let macros = service(
        &button(&format!(
            "{WAIT_ONE}\n[[macros.step]]\nkind = \"keys\"\nkeys = [\"ctrl\", \"1\"]\n"
        )),
        actions.clone(),
    );
    let refused = macros
        .run_checked("work", false, 0)
        .await
        .expect_err("refused");
    assert!(
        matches!(&refused, MacroError::NotReady(words) if words == "Not ready: keys can't be pressed on this PC."),
        "{refused:?}"
    );
    assert_eq!(actions.presses(), 0);
}

#[tokio::test]
async fn a_volume_step_without_a_sound_on_this_pc_refuses_the_run() {
    let macros = service(
        &button("\n[[macros.step]]\nkind = \"volume\"\nvolume = 10\n"),
        FakeActions::new(),
    );
    let refused = macros
        .run_checked("work", false, 0)
        .await
        .expect_err("refused");
    assert!(matches!(refused, MacroError::NotReady(_)), "{refused:?}");
}

#[tokio::test]
async fn a_failed_step_stops_the_button_and_skips_the_rest() {
    let macros = service(
        &button(&format!(
            "\n[[macros.step]]\nkind = \"volume\"\nvolume = 40\n{WAIT_ONE}"
        )),
        FakeActions::new(),
    );
    macros.watch_sound(FakeSound::new(true));
    let _watching = macros.watcher_guard();
    let ack = macros
        .run_checked("work", false, 0)
        .await
        .expect("the run starts");
    let run = ended(&macros, &ack.run_id).await;
    assert_eq!(run.state, MacroRunState::Failed as i32);
    assert_eq!(states(&run), [FAILED, SKIPPED]);
    assert_eq!(run.steps[0].reason, "The sound could not be set.");
    assert_eq!(run.error, "The sound could not be set.");
    assert!(!run.stopped);
}

#[tokio::test]
async fn a_button_that_goes_on_runs_the_rest_and_still_fails() {
    let macros = service(
        &button(&format!(
            "if_a_step_fails = \"go_on\"\n\n[[macros.step]]\nkind = \"volume\"\nvolume = 40\n{WAIT_ONE}"
        )),
        FakeActions::new(),
    );
    macros.watch_sound(FakeSound::new(true));
    let _watching = macros.watcher_guard();
    let ack = macros
        .run_checked("work", false, 0)
        .await
        .expect("the run starts");
    let run = ended(&macros, &ack.run_id).await;
    assert_eq!(
        run.state,
        MacroRunState::Failed as i32,
        "one failed step fails the run"
    );
    assert_eq!(states(&run), [FAILED, DONE]);
    assert_eq!(run.error, "The sound could not be set.");
}

#[tokio::test]
async fn a_start_from_a_later_step_skips_the_ones_before_and_checks_them_all() {
    let actions = FakeActions::new();
    let macros = service(
        &button(&format!(
            "\n[[macros.step]]\nkind = \"open\"\ncommand = \"deck-no-such-program-xyz\"\n{WAIT_ONE}\n[[macros.step]]\nkind = \"volume\"\nvolume = 30\n"
        )),
        actions,
    );
    let sound = FakeSound::new(false);
    macros.watch_sound(sound.clone());
    // The first step cannot work: starting at step 2 is refused as well.
    assert!(matches!(
        macros.run_checked("work", false, 2).await,
        Err(MacroError::NotReady(_))
    ));
    let macros = service(
        &button(&format!(
            "{WAIT_ONE}{WAIT_ONE}\n[[macros.step]]\nkind = \"volume\"\nvolume = 30\n"
        )),
        FakeActions::new(),
    );
    macros.watch_sound(sound.clone());
    let _watching = macros.watcher_guard();
    let ack = macros
        .run_checked("work", false, 3)
        .await
        .expect("starts at step 3");
    let run = ended(&macros, &ack.run_id).await;
    assert_eq!(run.state, MacroRunState::Succeeded as i32);
    assert_eq!(states(&run), [SKIPPED, SKIPPED, DONE]);
    assert_eq!(*sound.sets.lock().expect("sets"), [0.3]);
}

#[tokio::test]
async fn a_start_past_the_last_step_is_refused_as_invalid() {
    let macros = service(&button(WAIT_ONE), FakeActions::new());
    let refused = macros
        .run_checked("work", false, 2)
        .await
        .expect_err("refused");
    assert!(matches!(refused, MacroError::InvalidStep(_)), "{refused:?}");
}

#[tokio::test]
async fn a_stop_ends_a_wait_at_once_and_skips_the_rest() {
    let macros = service(
        &button(
            "\n[[macros.step]]\nkind = \"wait\"\nseconds = 60\n\n[[macros.step]]\nkind = \"wait\"\nseconds = 1\n",
        ),
        FakeActions::new(),
    );
    let _watching = macros.watcher_guard();
    let ack = macros
        .run_checked("work", false, 0)
        .await
        .expect("the run starts");
    tokio::time::sleep(Duration::from_millis(100)).await;
    macros.stop("work").expect("stop");
    let run = tokio::time::timeout(Duration::from_secs(5), ended(&macros, &ack.run_id))
        .await
        .expect("the wait ends at once");
    assert_eq!(run.state, MacroRunState::Failed as i32);
    assert!(run.stopped);
    assert_eq!(run.error, "Stopped");
    assert_eq!(states(&run), [FAILED, SKIPPED]);
    assert_eq!(run.steps[0].reason, "Stopped by a person.");
}

#[tokio::test]
async fn a_stop_ends_a_script_and_its_processes() {
    let folder = tempfile::tempdir().expect("temp dir");
    let pid_file = folder.path().join("pid");
    let script = format!("echo $$ > '{}'\nsleep 60\n", pid_file.display());
    let toml = format!(
        "[[macros]]\nid = \"work\"\nlabel = \"Work\"\nkind = \"steps\"\n\n[[macros.step]]\nkind = \"script\"\ninterpreter = \"sh\"\nscript = {script:?}\n"
    );
    let macros = service(&toml, FakeActions::new());
    let _watching = macros.watcher_guard();
    let ack = macros
        .run_checked("work", false, 0)
        .await
        .expect("the run starts");
    // The script has written its id once it runs.
    for _ in 0..200 {
        if pid_file.exists() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let pid = std::fs::read_to_string(&pid_file).expect("the script started");
    macros.stop("work").expect("stop");
    let run = ended(&macros, &ack.run_id).await;
    assert!(run.stopped, "{run:?}");
    assert_eq!(states(&run), [FAILED]);
    let alive = std::path::Path::new(&format!("/proc/{}", pid.trim())).exists();
    assert!(!alive, "the script's process is gone");
}

#[tokio::test]
async fn a_second_run_of_the_same_button_is_busy_while_one_goes() {
    let macros = service(
        &button("\n[[macros.step]]\nkind = \"wait\"\nseconds = 60\n"),
        FakeActions::new(),
    );
    let _watching = macros.watcher_guard();
    let first = macros
        .run_checked("work", false, 0)
        .await
        .expect("the run starts");
    let second = macros
        .run_checked("work", false, 0)
        .await
        .expect_err("busy");
    assert!(matches!(second, MacroError::Busy), "{second:?}");
    macros.stop("work").expect("stop");
    ended(&macros, &first.run_id).await;
}

#[tokio::test]
async fn a_button_that_asks_first_asks_for_a_start_from_a_later_step_too() {
    let macros = service(
        &format!("{WAIT}confirm = true\n{WAIT_ONE}{WAIT_ONE}"),
        FakeActions::new(),
    );
    assert!(matches!(
        macros.run_checked("work", false, 2).await,
        Err(MacroError::ConfirmRequired)
    ));
}

#[tokio::test]
async fn a_change_to_the_button_ends_its_run() {
    let macros = service(
        &button("\n[[macros.step]]\nkind = \"wait\"\nseconds = 60\n"),
        FakeActions::new(),
    );
    let _watching = macros.watcher_guard();
    let ack = macros
        .run_checked("work", false, 0)
        .await
        .expect("the run starts");
    running_step(&macros, &ack.run_id, 0).await;
    let changed =
        MacroRegistry::from_toml(&button("\n[[macros.step]]\nkind = \"wait\"\nseconds = 5\n"))
            .expect("valid macros");
    macros.replace_registry(changed);
    let run = tokio::time::timeout(Duration::from_secs(5), ended(&macros, &ack.run_id))
        .await
        .expect("the run ends at once");
    assert!(run.stopped);
    assert_eq!(states(&run), [FAILED]);
}

#[tokio::test(start_paused = true)]
async fn a_dev_host_pretends_each_step_for_a_second_and_checks_nothing() {
    // A program that is not on this PC, and keys that cannot be pressed: pretended runs
    // do not look.
    let macros = service(
        &button(
            "\n[[macros.step]]\nkind = \"open\"\ncommand = \"deck-no-such-program-xyz\"\n\n[[macros.step]]\nkind = \"keys\"\nkeys = [\"ctrl\", \"1\"]\n\n[[macros.step]]\nkind = \"volume\"\nvolume = 20\n",
        ),
        FakeActions::pretending(),
    );
    let _watching = macros.watcher_guard();
    let ack = macros
        .run_checked("work", false, 0)
        .await
        .expect("the pretended run starts");
    let run = ended(&macros, &ack.run_id).await;
    assert_eq!(run.state, MacroRunState::Succeeded as i32, "{run:?}");
    assert_eq!(states(&run), [DONE, DONE, DONE]);
}

#[tokio::test]
async fn an_url_step_opens_its_link_through_the_opener_and_says_the_host_only() {
    let folder = tempfile::tempdir().expect("temp dir");
    let counted = folder.path().join("opened");
    let actions = Arc::new(FakeActions {
        pretend: false,
        keys: true,
        presses: Mutex::new(Vec::new()),
        desk: None,
        opener: format!("echo opened >> '{}'", counted.display()),
    });
    let macros = service(
        &button(
            "\n[[macros.step]]\nkind = \"open\"\nurl = \"https://docs.example.org/a/b?token=secret\"\n",
        ),
        actions,
    );
    let _watching = macros.watcher_guard();
    let ack = macros
        .run_checked("work", false, 0)
        .await
        .expect("the run starts");
    let run = ended(&macros, &ack.run_id).await;
    assert_eq!(run.state, MacroRunState::Succeeded as i32, "{run:?}");
    assert_eq!(run.steps[0].name, "Open docs.example.org");
    assert!(!run.steps[0].name.contains("token"));
    assert_eq!(
        std::fs::read_to_string(&counted)
            .expect("the opener ran")
            .lines()
            .count(),
        1
    );
}

// ---- keys for a program: a pretended desk that counts, and a look that opens the program ----

/// A pretended desk: its windows bottom first, the one in front, and every call made.
struct CountingDesk {
    windows: Vec<Window>,
    front: Mutex<Option<String>>,
    log: Mutex<Vec<String>>,
    /// The window is raised, but the one in front stays.
    focus_fails: bool,
}

impl CountingDesk {
    fn new(windows: &[(&str, u32)], front: &str, focus_fails: bool) -> Arc<Self> {
        Arc::new(Self {
            windows: windows
                .iter()
                .map(|(id, pid)| Window {
                    id: (*id).to_string(),
                    pid: *pid,
                    minimized: false,
                })
                .collect(),
            front: Mutex::new(Some(front.to_string())),
            log: Mutex::new(Vec::new()),
            focus_fails,
        })
    }

    fn log(&self) -> Vec<String> {
        self.log.lock().expect("log lock").clone()
    }
}

#[async_trait]
impl Desk for CountingDesk {
    async fn windows(&self) -> Result<Vec<Window>, DeskError> {
        Ok(self.windows.clone())
    }

    async fn front(&self) -> Result<Option<Window>, DeskError> {
        let id = self.front.lock().expect("front lock").clone();
        Ok(id.and_then(|id| self.windows.iter().find(|w| w.id == id).cloned()))
    }

    async fn raise(&self, window: &Window) -> Result<(), DeskError> {
        self.log
            .lock()
            .expect("log lock")
            .push(format!("raise {}", window.id));
        if !self.focus_fails {
            *self.front.lock().expect("front lock") = Some(window.id.clone());
        }
        Ok(())
    }

    async fn back(
        &self,
        before: Option<&Window>,
        _program: &Window,
        _minimise: bool,
    ) -> Result<(), DeskError> {
        self.log.lock().expect("log lock").push("back".to_string());
        *self.front.lock().expect("front lock") = before.map(|w| w.id.clone());
        Ok(())
    }
}

/// No process tree: the windows of the program are matched by their own process only.
struct NoTree;

impl Processes for NoTree {
    fn stat(&self, _pid: u32) -> Option<Stat> {
        None
    }
}

/// The program's processes are open from the look number `open_from` on (1 is the first
/// look); before that none is. Each look is one try of a press, a quarter second apart.
struct PidLook {
    looks: AtomicUsize,
    open_from: usize,
    pids: Vec<u32>,
}

impl PidLook {
    fn opens_at(open_from: usize, pids: &[u32]) -> Arc<Self> {
        Arc::new(Self {
            looks: AtomicUsize::new(0),
            open_from,
            pids: pids.to_vec(),
        })
    }
}

impl ProgramLook for PidLook {
    fn open(&self, _to: &KeysTo) -> Option<(Vec<u32>, Arc<dyn Processes + Send + Sync>)> {
        let look = self.looks.fetch_add(1, Ordering::SeqCst) + 1;
        let pids = if look >= self.open_from {
            self.pids.clone()
        } else {
            Vec::new()
        };
        Some((pids, Arc::new(NoTree)))
    }
}

const KEYS_IN_OBS: &str = "\n[[macros.step]]\nkind = \"keys\"\nkeys = [\"ctrl\", \"1\"]\nto = { command = \"/bin/sh\" }\nprogram = \"OBS\"\n";

/// The keys-for-a-program run with a desk and a look; the wait after it shows the rest is skipped.
async fn keys_run(
    desk: Arc<CountingDesk>,
    look: Arc<PidLook>,
) -> (MacroService, Arc<FakeActions>, MacroRun) {
    let actions = FakeActions::with_desk(desk);
    let macros = service(
        &button(&format!("{KEYS_IN_OBS}{WAIT_ONE}")),
        actions.clone(),
    );
    macros.watch_program_look(look);
    let _watching = macros.watcher_guard();
    let ack = macros
        .run_checked("work", false, 0)
        .await
        .expect("the run starts");
    let run = ended(&macros, &ack.run_id).await;
    (macros, actions, run)
}

#[tokio::test(start_paused = true)]
async fn keys_for_a_program_that_is_never_open_fail_in_front_and_press_nothing() {
    let desk = CountingDesk::new(&[("obs-w", 100)], "other-w", false);
    let (_macros, actions, run) = keys_run(desk.clone(), PidLook::opens_at(usize::MAX, &[])).await;
    assert_eq!(run.state, MacroRunState::Failed as i32, "{run:?}");
    assert_eq!(states(&run), [FAILED, SKIPPED]);
    assert_eq!(
        run.steps[0].reason,
        "OBS was not in front, so the keys were not pressed."
    );
    assert_eq!(actions.presses(), 0, "nothing was pressed");
    assert!(
        desk.log().is_empty(),
        "the desk was not asked to raise: {:?}",
        desk.log()
    );
}

#[tokio::test(start_paused = true)]
async fn keys_for_a_program_that_opens_after_two_seconds_are_pressed_once_in_that_program() {
    let desk = CountingDesk::new(&[("obs-w", 100), ("other-w", 200)], "other-w", false);
    // The eighth look is two seconds after the first: the program is open from then on.
    let (_macros, actions, run) = keys_run(desk.clone(), PidLook::opens_at(8, &[100])).await;
    assert_eq!(run.state, MacroRunState::Succeeded as i32, "{run:?}");
    assert_eq!(states(&run), [DONE, DONE]);
    assert_eq!(actions.presses(), 1, "pressed once");
    assert_eq!(
        desk.log().first().map(String::as_str),
        Some("raise obs-w"),
        "{:?}",
        desk.log()
    );
    assert_eq!(
        desk.log().last().map(String::as_str),
        Some("back"),
        "the window in front comes back"
    );
}

#[tokio::test(start_paused = true)]
async fn keys_for_a_program_that_is_not_in_front_are_not_pressed_into_another_window() {
    let desk = CountingDesk::new(&[("obs-w", 100), ("other-w", 200)], "other-w", true);
    let (_macros, actions, run) = keys_run(desk, PidLook::opens_at(1, &[100])).await;
    assert_eq!(run.state, MacroRunState::Failed as i32, "{run:?}");
    assert_eq!(states(&run), [FAILED, SKIPPED]);
    assert_eq!(
        run.steps[0].reason,
        "OBS was not in front, so the keys were not pressed."
    );
    assert_eq!(
        actions.presses(),
        0,
        "nothing was pressed into the other window"
    );
}

#[tokio::test(start_paused = true)]
async fn a_stop_in_the_middle_of_the_wait_for_the_program_ends_at_once_and_presses_nothing() {
    let desk = CountingDesk::new(&[("obs-w", 100)], "other-w", false);
    let actions = FakeActions::with_desk(desk);
    let macros = service(
        &button(&format!("{KEYS_IN_OBS}{WAIT_ONE}")),
        actions.clone(),
    );
    macros.watch_program_look(PidLook::opens_at(usize::MAX, &[]));
    let _watching = macros.watcher_guard();
    let started = tokio::time::Instant::now();
    let ack = macros
        .run_checked("work", false, 0)
        .await
        .expect("the run starts");
    tokio::time::sleep(Duration::from_secs(1)).await;
    macros.stop("work").expect("stop");
    let run = ended(&macros, &ack.run_id).await;
    assert!(
        started.elapsed() < Duration::from_secs(2),
        "the wait ended at once"
    );
    assert!(run.stopped, "{run:?}");
    assert_eq!(states(&run), [FAILED, SKIPPED]);
    assert_eq!(run.steps[0].reason, "Stopped by a person.");
    assert_eq!(actions.presses(), 0, "nothing was pressed");
}

#[tokio::test(start_paused = true)]
async fn keys_for_a_program_wait_their_turn_and_press_nothing_while_another_press_has_it() {
    let desk = CountingDesk::new(&[("obs-w", 100)], "other-w", false);
    let actions = FakeActions::with_desk(desk.clone());
    let macros = service(&button(KEYS_IN_OBS), actions.clone());
    macros.watch_program_look(PidLook::opens_at(1, &[100]));
    // Another press holds the turn for the whole wait.
    let _turn = macros.turns_for_tests().lock_owned().await;
    let _watching = macros.watcher_guard();
    let ack = macros
        .run_checked("work", false, 0)
        .await
        .expect("the run starts");
    let run = ended(&macros, &ack.run_id).await;
    assert_eq!(run.state, MacroRunState::Failed as i32, "{run:?}");
    assert_eq!(run.steps[0].reason, "The keys could not be pressed.");
    assert_eq!(actions.presses(), 0);
    assert!(desk.log().is_empty(), "{:?}", desk.log());
}

/// The same run, with a script that is over its limit: the wait is 30 seconds, in real time.
#[tokio::test]
async fn a_script_over_its_limit_says_it_took_too_long_and_its_processes_are_gone() {
    let folder = tempfile::tempdir().expect("temp dir");
    let pid_file = folder.path().join("pid");
    let script = format!("echo $$ > '{}'\nsleep 60\n", pid_file.display());
    let toml = format!(
        "[[macros]]\nid = \"work\"\nlabel = \"Work\"\nkind = \"steps\"\n\n[[macros.step]]\nkind = \"script\"\ninterpreter = \"sh\"\nscript = {script:?}\n"
    );
    let macros = service(&toml, FakeActions::new());
    let _watching = macros.watcher_guard();
    let ack = macros
        .run_checked("work", false, 0)
        .await
        .expect("the run starts");
    let run = tokio::time::timeout(Duration::from_secs(60), ended(&macros, &ack.run_id))
        .await
        .expect("the limit ends the script");
    assert_eq!(run.state, MacroRunState::Failed as i32, "{run:?}");
    assert_eq!(run.steps[0].reason, "It took too long.");
    assert!(!run.stopped);
    let pid = std::fs::read_to_string(&pid_file).expect("the script started");
    assert!(!std::path::Path::new(&format!("/proc/{}", pid.trim())).exists());
}

// ---- a program that ends at once ----

fn open_steps(command: &str, args: &[&str], more: &str) -> String {
    let args: Vec<String> = args.iter().map(|a| format!("{a:?}")).collect();
    format!(
        "\n[[macros.step]]\nkind = \"open\"\ncommand = {command:?}\nargs = [{}]\n{more}",
        args.join(", ")
    )
}

#[tokio::test]
async fn a_program_that_ends_with_an_error_at_once_fails_its_step_and_skips_the_rest() {
    let macros = service(
        &button(&format!(
            "{}{WAIT_ONE}",
            open_steps("sh", &["-c", "exit 3"], "")
        )),
        FakeActions::new(),
    );
    let _watching = macros.watcher_guard();
    let ack = macros
        .run_checked("work", false, 0)
        .await
        .expect("the run starts");
    let run = ended(&macros, &ack.run_id).await;
    assert_eq!(run.state, MacroRunState::Failed as i32, "{run:?}");
    assert_eq!(states(&run), [FAILED, SKIPPED]);
    assert_eq!(run.steps[0].reason, "The program could not be started.");
    assert_eq!(
        run.steps[0].name, "Open a program",
        "a launcher's name is not shown"
    );
}

#[tokio::test]
async fn a_program_that_ends_with_zero_at_once_is_done_and_the_next_step_runs_at_once() {
    let macros = service(
        &button(&format!(
            "{}\n[[macros.step]]\nkind = \"volume\"\nvolume = 30\n",
            open_steps("sh", &["-c", "exit 0"], "")
        )),
        FakeActions::new(),
    );
    let sound = FakeSound::new(false);
    macros.watch_sound(sound.clone());
    let _watching = macros.watcher_guard();
    let ack = macros
        .run_checked("work", false, 0)
        .await
        .expect("the run starts");
    let run = ended(&macros, &ack.run_id).await;
    assert_eq!(run.state, MacroRunState::Succeeded as i32, "{run:?}");
    assert_eq!(states(&run), [DONE, DONE]);
    assert_eq!(*sound.sets.lock().expect("sets"), [0.3]);
}

#[tokio::test]
async fn a_program_still_running_after_a_second_is_done_and_stays_open() {
    let macros = service(
        &button(&open_steps("sh", &["-c", "sleep 2"], "")),
        FakeActions::new(),
    );
    let _watching = macros.watcher_guard();
    let ack = macros
        .run_checked("work", false, 0)
        .await
        .expect("the run starts");
    let run = ended(&macros, &ack.run_id).await;
    assert_eq!(run.state, MacroRunState::Succeeded as i32, "{run:?}");
    assert_eq!(states(&run), [DONE]);
}

#[tokio::test]
async fn a_stop_in_the_second_after_a_program_starts_counts_and_the_program_stays_open() {
    let macros = service(
        &button(&format!(
            "{}{WAIT_ONE}",
            open_steps("sh", &["-c", "sleep 5"], "")
        )),
        FakeActions::new(),
    );
    let _watching = macros.watcher_guard();
    let ack = macros
        .run_checked("work", false, 0)
        .await
        .expect("the run starts");
    tokio::time::sleep(Duration::from_millis(300)).await;
    macros.stop("work").expect("stop");
    let run = ended(&macros, &ack.run_id).await;
    assert!(run.stopped, "{run:?}");
    assert_eq!(states(&run), [FAILED, SKIPPED]);
    assert_eq!(run.steps[0].reason, "Stopped by a person.");
}

// ---- a start from a later step: the steps before are not run again ----

#[tokio::test]
async fn the_steps_before_a_later_start_say_not_run_again() {
    let macros = service(
        &button(&format!("{WAIT_ONE}{WAIT_ONE}")),
        FakeActions::new(),
    );
    let _watching = macros.watcher_guard();
    let ack = macros
        .run_checked("work", false, 2)
        .await
        .expect("starts at step 2");
    let run = ended(&macros, &ack.run_id).await;
    assert_eq!(run.steps[0].reason, "Not run again.");
    assert_eq!(run.steps[0].state, SKIPPED);
    assert_eq!(run.steps[1].state, DONE);
}

// ---- a try: the definition is not stored, its own keys are not pressed here ----

fn stored_nothing() -> MacroService {
    MacroService::with_actions(
        MacroRegistry::empty(),
        MacroSettings::default(),
        FakeActions::without_keys(),
    )
}

fn definition_of(toml: &str) -> super::MacroDefinition {
    MacroRegistry::from_toml(toml)
        .expect("valid macros")
        .macros()[0]
        .clone()
}

#[tokio::test]
async fn a_try_does_not_press_keys_without_a_program_and_the_run_goes_on() {
    let definition = definition_of(&button(&format!(
        "\n[[macros.step]]\nkind = \"keys\"\nkeys = [\"ctrl\", \"1\"]\n{WAIT_ONE}"
    )));
    let macros = stored_nothing();
    let _watching = macros.watcher_guard();
    let ack = macros
        .try_steps(definition, false)
        .await
        .expect("the try starts although no keys can be pressed here");
    let run = ended(&macros, &ack.run_id).await;
    assert_eq!(run.state, MacroRunState::Succeeded as i32, "{run:?}");
    assert_eq!(states(&run), [SKIPPED, DONE]);
    assert_eq!(run.steps[0].reason, "Not pressed here.");
    assert!(macros.definition("work").is_none(), "the try is not stored");
    assert!(
        macros.catalog().runs.iter().any(|r| r.macro_id == "work"),
        "the try is listed"
    );
}

#[tokio::test]
async fn a_try_refuses_a_program_that_is_not_on_this_pc() {
    let definition = definition_of(&button(
        "\n[[macros.step]]\nkind = \"open\"\ncommand = \"deck-no-such-program-xyz\"\n",
    ));
    let macros = stored_nothing();
    let refused = macros
        .try_steps(definition, false)
        .await
        .expect_err("refused");
    assert!(matches!(refused, MacroError::NotReady(_)), "{refused:?}");
    assert!(macros.catalog().runs.is_empty());
}

#[tokio::test]
async fn a_try_asks_first_when_the_button_does_and_checks_its_definition() {
    let definition = definition_of(&format!(
        "[[macros]]\nid = \"work\"\nlabel = \"Work\"\nkind = \"steps\"\nconfirm = true\n{WAIT_ONE}"
    ));
    let macros = stored_nothing();
    assert!(matches!(
        macros.try_steps(definition, false).await,
        Err(MacroError::ConfirmRequired)
    ));
    let mut empty = definition_of(&button(WAIT_ONE));
    empty.steps.clear();
    assert!(matches!(
        macros.try_steps(empty, true).await,
        Err(MacroError::InvalidConfig(_))
    ));
}

// ---- a button changed while it is checked ----

/// A button with a level read for its volume step and a wait: the test changes it while
/// the level is read.
fn volume_then_wait(wait: u64) -> String {
    button(&format!(
        "\n[[macros.step]]\nkind = \"volume\"\nvolume = 10\n\n[[macros.step]]\nkind = \"wait\"\nseconds = {wait}\n"
    ))
}

#[tokio::test]
async fn a_button_changed_while_it_is_checked_is_checked_once_more_and_its_new_steps_run() {
    let macros = service(&volume_then_wait(1), FakeActions::new());
    let sound = FakeSound::new(false);
    macros.watch_sound(sound.clone());
    let changer = macros.clone();
    let mut once = true;
    *sound.hook.lock().expect("hook") = Some(Box::new(move || {
        if std::mem::replace(&mut once, false) {
            changer
                .replace_registry(MacroRegistry::from_toml(&volume_then_wait(2)).expect("valid"));
        }
    }));
    let _watching = macros.watcher_guard();
    let ack = macros
        .run_checked("work", false, 0)
        .await
        .expect("the run starts");
    let run = ended(&macros, &ack.run_id).await;
    assert_eq!(run.state, MacroRunState::Succeeded as i32, "{run:?}");
    assert_eq!(run.steps[1].name, "Wait 2 s", "the new steps ran");
}

#[tokio::test]
async fn a_button_deleted_while_it_is_checked_is_not_found() {
    let macros = service(&volume_then_wait(1), FakeActions::new());
    let sound = FakeSound::new(false);
    macros.watch_sound(sound.clone());
    let changer = macros.clone();
    *sound.hook.lock().expect("hook") = Some(Box::new(move || {
        changer.replace_registry(MacroRegistry::empty());
    }));
    let refused = macros
        .run_checked("work", false, 0)
        .await
        .expect_err("gone");
    assert!(matches!(refused, MacroError::NotFound(_)), "{refused:?}");
    assert!(macros.catalog().runs.is_empty());
}

#[tokio::test]
async fn a_button_changed_twice_while_it_is_checked_is_busy() {
    let macros = service(&volume_then_wait(1), FakeActions::new());
    let sound = FakeSound::new(false);
    macros.watch_sound(sound.clone());
    let changer = macros.clone();
    let mut seconds = 2;
    *sound.hook.lock().expect("hook") = Some(Box::new(move || {
        changer
            .replace_registry(MacroRegistry::from_toml(&volume_then_wait(seconds)).expect("valid"));
        seconds += 1;
    }));
    let refused = macros
        .run_checked("work", false, 0)
        .await
        .expect_err("busy");
    assert!(matches!(refused, MacroError::Busy), "{refused:?}");
    assert!(macros.catalog().runs.is_empty());
}

#[tokio::test]
async fn a_launcher_program_is_named_by_the_button_in_the_refusal() {
    let macros = service(
        &button(
            "\n[[macros.step]]\nkind = \"open\"\ncommand = \"flatpak\"\nargs = [\"run\", \"com.obsproject.Studio\"]\nprogram = \"OBS\"\n",
        ),
        FakeActions::new(),
    );
    let refused = macros
        .run_checked("work", false, 0)
        .await
        .expect_err("refused");
    assert!(
        matches!(&refused, MacroError::NotReady(words) if words == "Not ready: OBS is not on this PC."),
        "{refused:?}"
    );
}

/// Waits until a watched media service has published its first sample.
async fn sample_published(media: &crate::media::MediaService) {
    for _ in 0..300 {
        if media.subscribe().borrow().is_some() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("the media service published no sample");
}

/// The PC's sound over a real media service that is watched: its last published sample says
/// 0.60, and the PC's volume is set to 0.40 by the step. The step must read what it set, not the
/// sample that was published before the set.
#[tokio::test]
async fn a_volume_step_reads_what_it_set_while_a_watched_media_service_publishes_an_older_sample() {
    use crate::input::{InputController, MockInputSink};
    use crate::levels::pretend::pretend_tools;
    use crate::media::mock::MockMediaBackend;
    use crate::media::{MediaService, MediaSettings};
    // Neither a sample nor a resample comes during the test: the published sample stays 0.60.
    let quiet = MediaSettings {
        sample_interval: Duration::from_secs(60),
        resample_delay: Duration::from_secs(60),
    };
    let media = MediaService::start(Arc::new(MockMediaBackend::new()), quiet);
    let _watching = media.watcher_guard();
    sample_published(&media).await;
    let sound = pretend_tools(
        media.clone(),
        InputController::new(Arc::new(MockInputSink::new())),
    );
    let macros = service(
        &button("\n[[macros.step]]\nkind = \"volume\"\nvolume = 40\n"),
        FakeActions::new(),
    );
    macros.watch_sound(sound);
    let _watching_macros = macros.watcher_guard();
    let ack = macros
        .run_checked("work", false, 0)
        .await
        .expect("the run starts");
    let run = ended(&macros, &ack.run_id).await;
    assert_eq!(run.state, MacroRunState::Succeeded as i32, "{run:?}");
    assert_eq!(media.snapshot_now().await.volume, Some(0.4));
}

/// A sound whose level is read a moment after a set: until `lag` reads have passed, the read says
/// the level from before the set. Its published value (`pc`) is the level from before, always.
struct LaggingSound {
    before: f64,
    level: Mutex<f64>,
    lag: usize,
    reads: AtomicUsize,
}

impl LaggingSound {
    fn new(lag: usize) -> Arc<Self> {
        Arc::new(Self {
            before: 0.2,
            level: Mutex::new(0.2),
            lag,
            reads: AtomicUsize::new(0),
        })
    }
}

#[async_trait]
impl LevelTools for LaggingSound {
    async fn pc(&self) -> Option<f64> {
        Some(self.before)
    }
    async fn pc_now(&self) -> Option<f64> {
        let read = self.reads.fetch_add(1, Ordering::SeqCst) + 1;
        if read > self.lag {
            Some(*self.level.lock().expect("level lock"))
        } else {
            Some(self.before)
        }
    }
    async fn set_pc(&self, value: f64) -> bool {
        *self.level.lock().expect("level lock") = value;
        self.reads.store(0, Ordering::SeqCst);
        true
    }
    async fn mic(&self) -> Option<f64> {
        None
    }
    async fn set_mic(&self, _value: f64) -> bool {
        false
    }
    async fn light(&self) -> Option<f64> {
        None
    }
    async fn set_light(&self, _value: f64) -> bool {
        false
    }
    async fn streams(&self, _command: &str, _args: &[String]) -> Option<Vec<Stream>> {
        None
    }
    async fn set_stream(&self, _id: u64, _value: f64) -> bool {
        false
    }
    async fn press(&self, _modifiers: &[Modifier], _key: &str) -> bool {
        false
    }
    fn keys_available(&self) -> bool {
        false
    }
}

#[tokio::test]
async fn a_volume_step_that_is_read_a_moment_late_succeeds_within_a_second() {
    let macros = service(
        &button("\n[[macros.step]]\nkind = \"volume\"\nvolume = 40\n"),
        FakeActions::new(),
    );
    let sound = LaggingSound::new(1);
    macros.watch_sound(sound.clone());
    let _watching = macros.watcher_guard();
    let ack = macros
        .run_checked("work", false, 0)
        .await
        .expect("the run starts");
    let run = ended(&macros, &ack.run_id).await;
    assert_eq!(run.state, MacroRunState::Succeeded as i32, "{run:?}");
    assert_eq!(
        sound.reads.load(Ordering::SeqCst),
        2,
        "the second read is the one that counts"
    );
}

#[tokio::test]
async fn a_volume_step_whose_sound_never_settles_is_read_four_times_and_then_fails() {
    let macros = service(
        &button("\n[[macros.step]]\nkind = \"volume\"\nvolume = 40\n"),
        FakeActions::new(),
    );
    let sound = LaggingSound::new(usize::MAX);
    macros.watch_sound(sound.clone());
    let _watching = macros.watcher_guard();
    let ack = macros
        .run_checked("work", false, 0)
        .await
        .expect("the run starts");
    let run = ended(&macros, &ack.run_id).await;
    assert_eq!(run.state, MacroRunState::Failed as i32, "{run:?}");
    assert_eq!(sound.reads.load(Ordering::SeqCst), 4);
}
