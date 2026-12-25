//! What the running service says about buttons that show a state: the PC is
//! read only while somebody looks, a press shows its result together with the
//! end of its run, and what cannot be told is unknown. The PC is pretended.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use deck_host::macros::{MacroRegistry, MacroService, MacroSettings, StateProbes};
use deck_host::media::mute::Side;
use deck_protocol::{MacroList, MacroRunState, SwitchState};

#[derive(Default)]
struct Pc {
    /// The mic's mute; none: it cannot be told.
    muted: Mutex<Option<bool>>,
    /// Since when the program is open; none inside: it is not.
    open: Mutex<Option<u64>>,
    refuses: AtomicBool,
    mute_reads: AtomicUsize,
    process_reads: AtomicUsize,
    /// Whether a window of the program is shown; none: the windows cannot be read.
    shown: Mutex<Option<bool>>,
    /// Whether asking for the windows gets no answer at all.
    silent: AtomicBool,
    window_reads: AtomicUsize,
    /// Whether a window belongs to a process that a run started, and so is
    /// shown once the run's process has been there for two seconds.
    window_of_run: AtomicBool,
    /// When a look first had a process that a run started.
    run_seen: Mutex<Option<std::time::Instant>>,
}

impl Pc {
    fn live() -> Arc<Self> {
        let pc = Self::default();
        *pc.muted.lock().unwrap() = Some(false);
        Arc::new(pc)
    }

    fn set_muted(&self, muted: Option<bool>) {
        *self.muted.lock().unwrap() = muted;
    }
}

#[async_trait]
impl StateProbes for Pc {
    async fn muted(&self, side: Side, device: Option<String>) -> Option<bool> {
        assert_eq!((side, device), (Side::Mic, None));
        self.mute_reads.fetch_add(1, Ordering::SeqCst);
        *self.muted.lock().unwrap()
    }

    async fn toggle_mute(&self, _side: Side, _device: Option<String>) -> bool {
        if self.refuses.load(Ordering::SeqCst) {
            return false;
        }
        let mut muted = self.muted.lock().unwrap();
        *muted = muted.map(|muted| !muted);
        muted.is_some()
    }

    async fn open_since(&self, programs: Vec<(String, Vec<String>)>) -> Option<Vec<Option<u64>>> {
        self.process_reads.fetch_add(1, Ordering::SeqCst);
        let open = *self.open.lock().unwrap();
        Some(programs.iter().map(|_| open).collect())
    }

    async fn windowed(
        &self,
        programs: Vec<((String, Vec<String>), Vec<u32>)>,
    ) -> Option<Vec<bool>> {
        self.window_reads.fetch_add(1, Ordering::SeqCst);
        if self.silent.load(Ordering::SeqCst) {
            std::future::pending::<()>().await;
        }
        if self.window_of_run.load(Ordering::SeqCst) {
            let mut seen = self.run_seen.lock().unwrap();
            let held = programs.iter().any(|(_, pids)| !pids.is_empty());
            let since = held.then(|| *seen.get_or_insert_with(std::time::Instant::now));
            let shown = since.is_some_and(|since| since.elapsed() >= Duration::from_secs(2));
            return Some(programs.iter().map(|_| shown).collect());
        }
        let shown = *self.shown.lock().unwrap();
        shown.map(|shown| programs.iter().map(|_| shown).collect())
    }
}

const MIC: &str = "[[macros]]\nid = \"mic\"\nlabel = \"Mic\"\nkind = \"mic\"\n";
#[cfg(unix)]
const PROGRAM: &str = "[[macros]]\nid = \"app\"\nlabel = \"App\"\ncommand = \"true\"\n";

fn service(buttons: &str, pc: &Arc<Pc>) -> MacroService {
    let registry = MacroRegistry::from_toml(buttons).expect("buttons");
    let settings = MacroSettings {
        max_concurrent: 0,
        ..MacroSettings::default()
    };
    let service = MacroService::new(registry, settings);
    service.watch_states(Arc::clone(pc) as Arc<dyn StateProbes>);
    service
}

fn state(list: &MacroList, id: &str) -> SwitchState {
    list.states
        .iter()
        .find(|state| state.macro_id == id)
        .expect("a state")
        .state()
}

/// The state of button `id` in `list`, and whether it is opening.
fn opening(list: &MacroList, id: &str) -> bool {
    list.states
        .iter()
        .find(|state| state.macro_id == id)
        .expect("a state")
        .opening
}

const APP: &str = "[[macros]]\nid = \"app\"\nlabel = \"App\"\ncommand = \"app\"\n";

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("the clock")
        .as_millis() as u64
}

async fn pass(milliseconds: u64) {
    tokio::time::sleep(Duration::from_millis(milliseconds)).await;
}

#[tokio::test(start_paused = true)]
async fn the_pc_is_read_only_while_somebody_watches_and_forgotten_after() {
    let pc = Pc::live();
    let service = service(MIC, &pc);
    pass(5000).await;
    assert_eq!(pc.mute_reads.load(Ordering::SeqCst), 0);
    assert_eq!(state(&service.catalog(), "mic"), SwitchState::Unknown);

    let watcher = service.watcher_guard();
    pass(50).await;
    assert_eq!(state(&service.catalog(), "mic"), SwitchState::On);
    // Changed on the PC itself: it shows within a second and a half.
    pc.set_muted(Some(true));
    pass(1100).await;
    assert_eq!(state(&service.catalog(), "mic"), SwitchState::Off);
    // The sound system goes away and comes back.
    pc.set_muted(None);
    pass(1100).await;
    assert_eq!(state(&service.catalog(), "mic"), SwitchState::Unknown);
    pc.set_muted(Some(false));
    pass(1100).await;
    assert_eq!(state(&service.catalog(), "mic"), SwitchState::On);

    drop(watcher);
    pass(1500).await;
    assert_eq!(state(&service.catalog(), "mic"), SwitchState::Unknown);
    let reads = pc.mute_reads.load(Ordering::SeqCst);
    pass(5000).await;
    assert_eq!(pc.mute_reads.load(Ordering::SeqCst), reads);
    assert_eq!(
        pc.process_reads.load(Ordering::SeqCst),
        0,
        "nothing needs it"
    );
}

#[tokio::test(start_paused = true)]
async fn the_window_counts_as_watching_while_it_keeps_looking() {
    let pc = Pc::live();
    let service = service(MIC, &pc);
    for _ in 0..20 {
        service.looked_at();
        pass(200).await;
    }
    assert_eq!(state(&service.catalog(), "mic"), SwitchState::On);
    assert!(pc.mute_reads.load(Ordering::SeqCst) >= 4);
    pass(4000).await;
    let reads = pc.mute_reads.load(Ordering::SeqCst);
    pass(4000).await;
    assert_eq!(pc.mute_reads.load(Ordering::SeqCst), reads);
    assert_eq!(state(&service.catalog(), "mic"), SwitchState::Unknown);
}

#[tokio::test(start_paused = true)]
async fn a_poke_reads_at_once() {
    let pc = Pc::live();
    let service = service(MIC, &pc);
    let _watcher = service.watcher_guard();
    pass(100).await;
    pc.set_muted(Some(true));
    service.poke_states();
    pass(1).await;
    assert_eq!(state(&service.catalog(), "mic"), SwitchState::Off);
}

/// The first published list in which the run of `id` has ended.
async fn ended(lists: &mut tokio::sync::watch::Receiver<MacroList>, id: &str) -> MacroList {
    let wait = lists.wait_for(|list| {
        list.runs
            .iter()
            .any(|run| run.macro_id == id && run.state() != MacroRunState::Running)
    });
    tokio::time::timeout(Duration::from_secs(20), wait)
        .await
        .expect("the run ends")
        .expect("the service is there")
        .clone()
}

#[tokio::test]
async fn a_press_on_a_mic_button_mutes_and_the_end_of_its_run_already_shows_it() {
    let pc = Pc::live();
    // No program or script may run here, and the mic still mutes.
    let service = service(MIC, &pc);
    let mut lists = service.subscribe();
    let _watcher = service.watcher_guard();
    lists
        .wait_for(|list| state(list, "mic") == SwitchState::On)
        .await
        .expect("read");
    service.run("mic", false).expect("runs");
    let after = ended(&mut lists, "mic").await;
    assert_eq!(after.runs[0].state(), MacroRunState::Succeeded);
    assert_eq!(state(&after, "mic"), SwitchState::Off);
    assert_eq!(*pc.muted.lock().unwrap(), Some(true));
}

#[tokio::test]
async fn a_mute_that_does_not_work_fails_the_run_and_claims_nothing_new() {
    let pc = Pc::live();
    let service = service(MIC, &pc);
    let mut lists = service.subscribe();
    let _watcher = service.watcher_guard();
    pc.refuses.store(true, Ordering::SeqCst);
    service.run("mic", false).expect("runs");
    let after = ended(&mut lists, "mic").await;
    let run = &after.runs[0];
    assert_eq!(run.state(), MacroRunState::Failed);
    assert_eq!(run.error, "Couldn't mute or unmute on this PC");
    assert_eq!(state(&after, "mic"), SwitchState::On);
    // The state is older than the failure, so a device goes on showing it failed.
    assert!(after.states[0].since_ms <= run.finished_at_ms);
}

#[cfg(unix)]
#[tokio::test]
async fn a_program_that_hands_over_to_one_that_is_open_never_shows_as_closed() {
    let pc = Arc::new(Pc::default());
    let service = service(PROGRAM, &pc);
    let mut lists = service.subscribe();
    let _watcher = service.watcher_guard();
    lists
        .wait_for(|list| state(list, "app") == SwitchState::Off)
        .await
        .expect("read");
    let seen = tokio::spawn({
        let mut lists = service.subscribe();
        lists.mark_unchanged();
        async move {
            let mut states = Vec::new();
            while lists.changed().await.is_ok() {
                let list = lists.borrow_and_update().clone();
                states.push(state(&list, "app"));
                if list
                    .runs
                    .first()
                    .is_some_and(|r| r.state() != MacroRunState::Running)
                {
                    break;
                }
            }
            states
        }
    });
    // The program is one that is open already by the time the starter ends.
    *pc.open.lock().unwrap() = Some(5);
    service.run("app", false).expect("runs");
    let states = seen.await.expect("states");
    assert!(states.iter().all(|s| *s == SwitchState::On), "{states:?}");
    assert_eq!(service.catalog().states[0].closed_at_ms, 0);
}

#[cfg(unix)]
#[tokio::test]
async fn the_processes_are_read_again_as_soon_as_a_button_has_started_its_program() {
    let pc = Arc::new(Pc::default());
    let text = "[[macros]]\nid = \"app\"\nlabel = \"App\"\ncommand = \"sleep\"\nargs = [\"2\"]\n";
    let service = service(text, &pc);
    let _watcher = service.watcher_guard();
    let reads = || pc.process_reads.load(Ordering::SeqCst);
    // Just after one of the reads of every second, so that the next is far off.
    let before = reads();
    while reads() == before {
        pass(5).await;
    }
    pass(100).await;
    let before = reads();
    service.run("app", false).expect("runs");
    pass(400).await;
    assert!(reads() > before, "no read followed the start");
}

/// A program that is started while the PC is looked at is opening, a device is
/// told so, and is told it is not once its window shows.
/// A script that waits and then execs another program: the program is not
/// found by its name, but the process the run started has the window.
#[cfg(unix)]
const EXECS: &str = "[[macros]]\nid = \"execs\"\nlabel = \"Execs\"\ncommand = \"sh\"\nargs = [\"-c\", \"sleep 1; exec sleep 8\"]\n";

#[cfg(unix)]
#[tokio::test]
async fn a_program_that_a_script_execs_into_another_is_opening_only_until_its_window_shows() {
    let pc = Arc::new(Pc {
        window_of_run: AtomicBool::new(true),
        ..Pc::default()
    });
    let service = service(EXECS, &pc);
    let _watcher = service.watcher_guard();
    let mut lists = service.subscribe();
    service.run("execs", false).expect("the run starts");
    let pressed = std::time::Instant::now();
    let opened = tokio::time::timeout(
        Duration::from_secs(4),
        lists.wait_for(|list| opening(list, "execs")),
    )
    .await
    .expect("the device is told it is opening")
    .expect("the service is there")
    .clone();
    assert_eq!(state(&opened, "execs"), SwitchState::On);

    // Its window is shown two seconds after its process is first looked at,
    // well inside the 15 s that a program that is not found by its name gets.
    let done = tokio::time::timeout(
        Duration::from_secs(6),
        lists.wait_for(|list| !opening(list, "execs")),
    )
    .await
    .expect("the device is told it is open within 6 s of the press")
    .expect("the service is there")
    .clone();
    assert!(pressed.elapsed() < Duration::from_secs(6));
    assert_eq!(state(&done, "execs"), SwitchState::On);
    ended(&mut lists, "execs").await;
}

#[tokio::test]
async fn a_program_is_opening_from_its_start_until_its_window_shows_and_a_device_is_told() {
    let pc = Pc::live();
    *pc.shown.lock().unwrap() = Some(false);
    let service = service(APP, &pc);
    let _watcher = service.watcher_guard();
    let mut lists = service.subscribe();
    pass(1500).await;
    assert_eq!(state(&service.catalog(), "app"), SwitchState::Off);
    assert!(!opening(&service.catalog(), "app"));

    *pc.open.lock().unwrap() = Some(now_ms());
    let seen = tokio::time::timeout(
        Duration::from_secs(5),
        lists.wait_for(|list| opening(list, "app")),
    )
    .await
    .expect("the device is told it is opening")
    .expect("the service is there")
    .clone();
    assert_eq!(state(&seen, "app"), SwitchState::On);

    pass(2500).await;
    assert!(
        pc.window_reads.load(Ordering::SeqCst) >= 1,
        "the windows are asked"
    );
    assert!(opening(&service.catalog(), "app"), "no window yet");
    *pc.shown.lock().unwrap() = Some(true);
    let done = tokio::time::timeout(
        Duration::from_secs(5),
        lists.wait_for(|list| !opening(list, "app")),
    )
    .await
    .expect("the device is told it is open")
    .expect("the service is there")
    .clone();
    assert_eq!(state(&done, "app"), SwitchState::On);
    let asked = pc.window_reads.load(Ordering::SeqCst);
    pass(2500).await;
    assert_eq!(
        pc.window_reads.load(Ordering::SeqCst),
        asked,
        "not asked once it is open"
    );
}

/// A window service that never answers does not hold the states up, and the
/// wait is then only 3 s.
#[tokio::test]
async fn a_window_service_that_never_answers_does_not_hold_the_states_up() {
    let pc = Pc::live();
    pc.silent.store(true, Ordering::SeqCst);
    let service = service(APP, &pc);
    let _watcher = service.watcher_guard();
    pass(1500).await;
    *pc.open.lock().unwrap() = Some(now_ms());
    pass(2500).await;
    assert_eq!(state(&service.catalog(), "app"), SwitchState::On);
    assert!(
        opening(&service.catalog(), "app"),
        "within 3 s of the start"
    );
    pass(3000).await;
    assert_eq!(state(&service.catalog(), "app"), SwitchState::On);
    assert!(!opening(&service.catalog(), "app"), "the 3 s are over");
}
