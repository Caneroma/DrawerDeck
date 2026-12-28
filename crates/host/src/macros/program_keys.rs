//! Keys for one program. A keys button with a program brings the program's window
//! to the front, checks that it really is in front, presses the keys, and brings
//! the window that was in front back. With "hold" the program stays in front
//! while the finger is on the button, and the window before comes back when the
//! finger lets go. Nothing is pressed unless the program is proven to be in front.
//! The presses take turns: one finishes before the next starts.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::time::Duration;

use async_trait::async_trait;
use deck_protocol::Modifier;
use tokio::runtime::Handle;
use tokio::sync::{Mutex as AsyncMutex, OwnedMutexGuard};

use crate::follow::FrontSource;
#[cfg(windows)]
use crate::follow::{self, FrontFeed, Look as FrontLook};
#[cfg(target_os = "linux")]
use crate::input::desktop::is_kde;
use crate::input::{HoldTimes, Holding};
use crate::macros::{KeysTo, MacroActions};
use crate::programs::shown_windows::{self, Look, Processes, answer};
use crate::programs::{self, ProcessWatch};

#[cfg(target_os = "linux")]
mod kwin_desk;
#[cfg(windows)]
mod windows_desk;

/// What a press says to the person when the program is not open. It is also what
/// a phone is told: the program's name is never sent to a phone.
pub const NOT_OPEN: &str = "The program is not open.";
/// What a press says on a desktop that cannot bring a program forward.
pub const NO_DESK: &str = "This desktop does not let DrawerDeck bring a program forward.";
/// What a press says when the windows cannot be read.
pub const NOT_READABLE: &str = "Couldn't look at the windows on this PC";
/// What a press says when the program did not come to the front in time.
pub const NOT_FRONT: &str = "Couldn't bring the program to the front on this PC";
/// What a press says when another button's press or hold has the turn.
pub const NOT_ALLOWED: &str = "Not allowed yet. Allow it on the PC.";

pub const BUSY: &str = "Another button is being held.";
/// What a press says when the keys could not be pressed.
pub const PRESS_FAILED: &str = "Couldn't press the keys on this PC";

/// How long the program may take to come to the front. After that nothing is pressed.
pub const FRONT_WITHIN: Duration = Duration::from_secs(1);
/// The gap between two looks at the front window.
const FRONT_LOOK: Duration = Duration::from_millis(100);
/// How long after the keys are taken before the window before comes back.
pub const SETTLE: Duration = Duration::from_millis(200);

/// A window of the desk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Window {
    /// The desk's own id for the window.
    pub id: String,
    /// The process the window belongs to.
    pub pid: u32,
    pub minimized: bool,
}

/// Why a desk could not do what was asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeskError {
    /// The desk does not let DrawerDeck bring a program forward.
    Unsupported,
    /// The desk could not do it now.
    Failed,
}

/// The windows of this PC's desktop, and how to bring one forward.
#[async_trait]
pub trait Desk: Send + Sync {
    /// The windows shown, bottom first: the last is the most recently raised.
    async fn windows(&self) -> Result<Vec<Window>, DeskError>;
    /// The window in front, if one is.
    async fn front(&self) -> Result<Option<Window>, DeskError>;
    /// Brings `window` to the front, restoring it first when it is minimised.
    async fn raise(&self, window: &Window) -> Result<(), DeskError>;
    /// Brings `before` to the front, when there is one, and minimises `program`
    /// when `minimise`.
    async fn back(
        &self,
        before: Option<&Window>,
        program: &Window,
        minimise: bool,
    ) -> Result<(), DeskError>;
}

/// The turns of the presses: one press at a time. A press holds its turn while
/// it brings a window forward, presses, and brings the window back; so does a
/// window that is brought back after a hold lets go. One list of turns is kept
/// for the whole host.
pub type Turns = Arc<AsyncMutex<()>>;

/// The program a keys button goes to: the processes it has open now, how a
/// window's process is matched to them, and the turns the presses take.
#[derive(Clone)]
pub struct Target {
    pub pids: Vec<u32>,
    pub(crate) processes: Arc<dyn Processes + Send + Sync>,
    pub(crate) turns: Turns,
}

/// The program of `to` as it is open on this PC now. None where the processes
/// cannot be read. Nothing is read from a window's title.
pub async fn open_target(to: &KeysTo, turns: Turns) -> Option<Target> {
    let processes = shown_windows::this_pc_processes()?;
    let to = to.clone();
    let pids = tokio::task::spawn_blocking(move || open_pids(&to.command, &to.args))
        .await
        .ok()?;
    Some(Target {
        pids,
        processes,
        turns,
    })
}

/// The ids of the processes of a program that are open now.
fn open_pids(command: &str, args: &[String]) -> Vec<u32> {
    let list = programs::without_icons();
    let runs_as = programs::known_as(&list, command, args);
    ProcessWatch::new()
        .open(&[runs_as])
        .and_then(|open| open.into_iter().next().flatten())
        .map(|open| open.pids)
        .unwrap_or_default()
}

/// Where a keys step looks for the program it goes to: the processes of that program that
/// are open now, and how their windows are matched to them. This PC's is the real one; a
/// test gives its own.
pub(crate) trait ProgramLook: Send + Sync {
    fn open(&self, to: &KeysTo) -> Option<(Vec<u32>, Arc<dyn Processes + Send + Sync>)>;
}

/// This PC's programs, as they are open now.
pub(crate) struct ThisPcLook;

impl ProgramLook for ThisPcLook {
    fn open(&self, to: &KeysTo) -> Option<(Vec<u32>, Arc<dyn Processes + Send + Sync>)> {
        let processes = shown_windows::this_pc_processes()?;
        Some((open_pids(&to.command, &to.args), processes))
    }
}

/// The desk of this PC, when a program can be brought forward on it.
pub fn this_pc_desk() -> Option<Arc<dyn Desk>> {
    #[cfg(target_os = "linux")]
    {
        Some(Arc::new(kwin_desk::KWinDesk::new()))
    }
    #[cfg(windows)]
    {
        Some(Arc::new(windows_desk::WinDesk))
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        None
    }
}

/// What is in front on this PC, among the candidates: the index of the candidate, or this
/// process's own window (DrawerDeck's, which counts as no change for a deck that follows).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InFront {
    Own,
    Candidate(usize),
}

/// What is in front now. None when the desk cannot tell, or none of the candidates is in front.
pub async fn in_front(candidates: &[KeysTo]) -> Option<InFront> {
    let desk = this_pc_desk()?;
    let front = desk.front().await.ok()??;
    in_front_pid(front.pid, candidates).await
}

/// Which candidate the program with process `pid` is, or this process's own window.
pub async fn in_front_pid(pid: u32, candidates: &[KeysTo]) -> Option<InFront> {
    if pid == std::process::id() {
        return Some(InFront::Own);
    }
    for (index, to) in candidates.iter().enumerate() {
        let turns: Turns = Arc::new(AsyncMutex::new(()));
        if let Some(target) = open_target(to, turns).await
            && target.owns(pid)
        {
            return Some(InFront::Candidate(index));
        }
    }
    None
}

/// The feed of the front on this PC: KWin's lasting script on KDE, the foreground window on
/// Windows. None where the PC does not tell it.
pub fn this_pc_front() -> Option<Arc<dyn FrontSource>> {
    #[cfg(target_os = "linux")]
    {
        let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
        is_kde(&desktop).then(|| Arc::new(kwin_desk::KWinFront) as Arc<dyn FrontSource>)
    }
    #[cfg(windows)]
    {
        Some(Arc::new(DeskFront(this_pc_desk()?)))
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        None
    }
}

/// The foreground window, read once a second.
#[cfg(windows)]
struct DeskFront(Arc<dyn Desk>);

#[cfg(windows)]
#[async_trait]
impl FrontSource for DeskFront {
    async fn start(&self) -> Option<Box<dyn FrontFeed>> {
        Some(Box::new(DeskFeed(Arc::clone(&self.0))))
    }
}

#[cfg(windows)]
struct DeskFeed(Arc<dyn Desk>);

#[cfg(windows)]
#[async_trait]
impl FrontFeed for DeskFeed {
    async fn next(&mut self) -> FrontLook {
        tokio::time::sleep(follow::FRONT_EVERY).await;
        match self.0.front().await {
            Ok(front) => FrontLook::Pid(front.map(|window| window.pid)),
            Err(_) => FrontLook::Same,
        }
    }

    async fn stop(self: Box<Self>) {}
}

/// The words for a program that is not open, named for the PC's own window: the
/// file name of its command, without its extension, with a capital. A phone is
/// given `NOT_OPEN` instead.
pub fn named_not_open(command: &str) -> String {
    let file = command.rsplit(['/', '\\']).next().unwrap_or(command);
    let short = file.strip_suffix(".exe").unwrap_or(file);
    let mut chars = short.chars();
    let name: String = match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    };
    if name.is_empty() {
        NOT_OPEN.to_string()
    } else {
        format!("{name} is not open.")
    }
}

impl Target {
    /// Whether a window of process `pid` is the program's: its own process, or
    /// one that is a child of it.
    fn owns(&self, pid: u32) -> bool {
        let looks = [Look {
            pids: self.pids.clone(),
        }];
        answer(&looks, &[pid], self.processes.as_ref(), None)
            .first()
            .copied()
            .unwrap_or(false)
    }
}

/// Why a press did nothing, with the words it has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    NotOpen,
    NoDesk,
    NotReadable,
    NotFront,
    Press,
    /// Another button's press or hold has the turn, and did not give it up in time.
    Busy,
    /// The button is not allowed yet (a deck added from a file).
    NotAllowed,
}

impl Failure {
    /// The words a press gives: the same for a phone and for the PC.
    pub fn words(self) -> &'static str {
        match self {
            Self::NotOpen => NOT_OPEN,
            Self::NoDesk => NO_DESK,
            Self::NotReadable => NOT_READABLE,
            Self::NotFront => NOT_FRONT,
            Self::Press => PRESS_FAILED,
            Self::Busy => BUSY,
            Self::NotAllowed => NOT_ALLOWED,
        }
    }
}

/// Presses `modifiers` and `key` in the program `to` on this PC, or holds them
/// down there when `hold` is given. See `press`.
pub async fn press_in_program(
    actions: &dyn MacroActions,
    turns: Turns,
    to: &KeysTo,
    modifiers: &[Modifier],
    key: &str,
    hold: Option<HoldTimes>,
) -> Result<Option<ProgramHold>, Failure> {
    let desk = actions.desk().ok_or(Failure::NoDesk)?;
    let target = open_target(to, turns).await.ok_or(Failure::NotReadable)?;
    press(actions, desk, &target, modifiers, key, hold).await
}

/// How long a press may wait for the turn of another press, before it gives up.
pub const TURN_WAIT: Duration = Duration::from_secs(1);
/// How often a hold is asked whether its keys are still down.
const HOLD_LOOK: Duration = Duration::from_millis(100);

/// Presses `modifiers` and `key` in `target`, or holds them down when `hold` is
/// given. Nothing is pressed unless the program is proven to be in front, and
/// the window that was in front comes back after the press, or when a hold lets
/// go. The turn is kept until then: a press for another program waits for it.
pub async fn press(
    actions: &dyn MacroActions,
    desk: Arc<dyn Desk>,
    target: &Target,
    modifiers: &[Modifier],
    key: &str,
    hold: Option<HoldTimes>,
) -> Result<Option<ProgramHold>, Failure> {
    let turn = tokio::time::timeout(TURN_WAIT, Arc::clone(&target.turns).lock_owned())
        .await
        .map_err(|_| Failure::Busy)?;
    // Whatever this press changes is undone by `armed`, which gives the turn back
    // only once the window is back, also when the press is cut short.
    let mut armed = Armed::new(Arc::clone(&desk), target.clone(), turn);
    let windows = desk.windows().await.map_err(|error| match error {
        DeskError::Unsupported => Failure::NoDesk,
        DeskError::Failed => Failure::NotReadable,
    })?;
    let program = windows
        .iter()
        .rev()
        .find(|window| target.owns(window.pid))
        .cloned()
        .ok_or(Failure::NotOpen)?;
    let before = desk.front().await.map_err(|_| Failure::NotReadable)?;
    let before_is_program = before
        .as_ref()
        .is_some_and(|window| target.owns(window.pid));

    if !before_is_program {
        // From here on the window that was in front comes back, unless the person
        // has gone to another window in the meantime.
        armed.restore = Some(Restore {
            before: before.clone(),
            program: program.clone(),
            minimise: program.minimized,
        });
        let raised = desk.raise(&program).await.is_ok();
        if !raised || !came_to_front(desk.as_ref(), target).await {
            armed.finish().await;
            return Err(Failure::NotFront);
        }
    }

    match hold {
        None => {
            if actions.press_chord(modifiers, key).is_err() {
                armed.finish().await;
                return Err(Failure::Press);
            }
            // The keys are taken a moment later.
            tokio::time::sleep(SETTLE).await;
            armed.finish().await;
            Ok(None)
        }
        Some(times) => match actions.hold_chord(modifiers, key, times) {
            Ok(held) => Ok(Some(ProgramHold::new(held, armed))),
            Err(_) => {
                armed.finish().await;
                Err(Failure::Press)
            }
        },
    }
}

/// Keys held down for a program. The keys go up when this is dropped or when
/// they go up by themselves; then the window before comes back, and the turn is
/// given back.
pub struct ProgramHold {
    state: Arc<HoldState>,
}

struct HoldState {
    held: Mutex<Option<Box<dyn Holding>>>,
    armed: Mutex<Option<Armed>>,
}

fn lock<T>(guard: &Mutex<T>) -> MutexGuard<'_, T> {
    guard.lock().unwrap_or_else(PoisonError::into_inner)
}

impl ProgramHold {
    fn new(held: Box<dyn Holding>, armed: Armed) -> Self {
        let state = Arc::new(HoldState {
            held: Mutex::new(Some(held)),
            armed: Mutex::new(Some(armed)),
        });
        if let Ok(runtime) = Handle::try_current() {
            runtime.spawn(watch(Arc::downgrade(&state)));
        }
        Self { state }
    }
}

impl Holding for ProgramHold {
    fn refresh(&self) -> bool {
        lock(&self.state.held)
            .as_ref()
            .is_some_and(|held| held.refresh())
    }

    fn is_held(&self) -> bool {
        lock(&self.state.held)
            .as_ref()
            .is_some_and(|held| held.is_held())
    }
}

impl Drop for ProgramHold {
    fn drop(&mut self) {
        // The keys go up first; the armed press then brings the window back on the runtime.
        let held = lock(&self.state.held).take();
        drop(held);
        let armed = lock(&self.state.armed).take();
        drop(armed);
    }
}

/// Watches a hold, so that keys which go up by themselves (silence, or the
/// longest time) bring the window back and give the turn back, as a drop does.
async fn watch(state: Weak<HoldState>) {
    loop {
        tokio::time::sleep(HOLD_LOOK).await;
        let Some(state) = state.upgrade() else {
            return;
        };
        let ended = {
            let mut held = lock(&state.held);
            let up = held.as_ref().is_none_or(|hold| !hold.is_held());
            if up {
                held.take();
            }
            up
        };
        if ended {
            let armed = lock(&state.armed).take();
            if let Some(armed) = armed {
                armed.finish().await;
            }
            return;
        }
    }
}

/// Whether the program is in front within `FRONT_WITHIN`.
async fn came_to_front(desk: &dyn Desk, target: &Target) -> bool {
    let started = tokio::time::Instant::now();
    loop {
        if let Ok(Some(window)) = desk.front().await
            && target.owns(window.pid)
        {
            return true;
        }
        if started.elapsed() >= FRONT_WITHIN {
            return false;
        }
        tokio::time::sleep(FRONT_LOOK).await;
    }
}

/// What a press changed and has yet to undo, with the turn the undoing is done
/// under. The turn is given back last, when the window is back.
struct Armed {
    desk: Arc<dyn Desk>,
    target: Target,
    restore: Option<Restore>,
    turn: Option<OwnedMutexGuard<()>>,
}

impl Armed {
    fn new(desk: Arc<dyn Desk>, target: Target, turn: OwnedMutexGuard<()>) -> Self {
        Self {
            desk,
            target,
            restore: None,
            turn: Some(turn),
        }
    }

    /// Brings the window back, then gives the turn back.
    async fn finish(mut self) {
        if let Some(restore) = self.restore.take() {
            restore.run(self.desk.as_ref(), &self.target).await;
        }
        self.turn.take();
    }
}

impl Drop for Armed {
    /// Cut short: the window is brought back on the runtime, and only then is the
    /// turn given back. Without a runtime there is no window to bring back.
    fn drop(&mut self) {
        let Some(turn) = self.turn.take() else {
            return;
        };
        match (self.restore.take(), Handle::try_current()) {
            (Some(restore), Ok(runtime)) => {
                let desk = Arc::clone(&self.desk);
                let target = self.target.clone();
                runtime.spawn(async move {
                    restore.run(desk.as_ref(), &target).await;
                    drop(turn);
                });
            }
            _ => drop(turn),
        }
    }
}

/// What a press changed: the window that was in front, and the program's window.
#[derive(Clone)]
struct Restore {
    before: Option<Window>,
    program: Window,
    /// Whether the program was minimised before the press.
    minimise: bool,
}

impl Restore {
    /// Brings the window before back, and minimises the program again, but only
    /// while the program is still the one in front: a window the person went to
    /// is left as it is.
    async fn run(&self, desk: &dyn Desk, target: &Target) {
        let still_program = matches!(
            desk.front().await,
            Ok(Some(window)) if target.owns(window.pid)
        );
        if still_program {
            let _ = desk
                .back(self.before.as_ref(), &self.program, self.minimise)
                .await;
        }
    }
}

#[cfg(test)]
#[path = "program_keys_tests.rs"]
mod tests;
