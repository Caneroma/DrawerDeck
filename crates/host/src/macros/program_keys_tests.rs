//! The press of a keys button that goes to a program, with a pretended desk:
//! its windows, which one is in front, and what each step did.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use deck_protocol::Modifier;

use super::*;
use crate::input::{HoldTimes, InputError};
use crate::macros::{MacroActions, MacroRegistry, MacroService, MacroSettings};
use crate::programs::shown_windows::Stat;

const DISCORD: &str = "{discord}";
const DISCORD_TWO: &str = "{discord-two}";
const EDITOR: &str = "{editor}";
const OTHER: &str = "{other}";
const HOLD: HoldTimes = HoldTimes {
    silence: Duration::from_secs(600),
    max: Duration::from_secs(600),
};

/// The processes of the pretended PC: 100 is the program, 101 its child whose
/// window is shown, 7 is an editor, 8 is a third program, and 1 is the root.
struct Tree(HashMap<u32, Stat>);

impl Processes for Tree {
    fn stat(&self, pid: u32) -> Option<Stat> {
        self.0.get(&pid).copied()
    }
}

fn target() -> Target {
    let parent = |parent: u32| Stat {
        parent: Some(parent),
        session: None,
    };
    let tree = Tree(HashMap::from([
        (100, parent(1)),
        (101, parent(100)),
        (7, parent(1)),
        (8, parent(1)),
        (1, parent(0)),
    ]));
    Target {
        pids: vec![100],
        processes: Arc::new(tree),
        turns: Arc::default(),
    }
}

fn window(id: &str, pid: u32, minimized: bool) -> Window {
    Window {
        id: id.to_string(),
        pid,
        minimized,
    }
}

/// A pretended desktop: its windows bottom first, the front one, and every step.
#[derive(Default)]
struct Pretend {
    windows: Mutex<Vec<Window>>,
    front: Mutex<Option<String>>,
    log: Mutex<Vec<String>>,
    unsupported: bool,
    unreadable: bool,
    raise_fails: bool,
    /// The window is raised, but another one keeps the focus.
    raise_does_not_focus: bool,
}

impl Pretend {
    fn with(windows: &[(&str, u32, bool)], front: &str) -> Arc<Self> {
        Arc::new(Self {
            windows: Mutex::new(
                windows
                    .iter()
                    .map(|(id, pid, minimized)| window(id, *pid, *minimized))
                    .collect(),
            ),
            front: Mutex::new(Some(front.to_string())),
            ..Self::default()
        })
    }

    fn log(&self) -> String {
        self.log.lock().unwrap().join(" ")
    }

    fn front_id(&self) -> Option<String> {
        self.front.lock().unwrap().clone()
    }

    fn find(&self, id: &str) -> Option<Window> {
        self.windows
            .lock()
            .unwrap()
            .iter()
            .find(|window| window.id == id)
            .cloned()
    }

    fn focus(&self, id: &str) {
        *self.front.lock().unwrap() = Some(id.to_string());
    }
}

#[async_trait]
impl Desk for Pretend {
    async fn windows(&self) -> Result<Vec<Window>, DeskError> {
        if self.unsupported {
            return Err(DeskError::Unsupported);
        }
        if self.unreadable {
            return Err(DeskError::Failed);
        }
        Ok(self.windows.lock().unwrap().clone())
    }

    async fn front(&self) -> Result<Option<Window>, DeskError> {
        if self.unreadable {
            return Err(DeskError::Failed);
        }
        Ok(self.front_id().and_then(|id| self.find(&id)))
    }

    async fn raise(&self, window: &Window) -> Result<(), DeskError> {
        self.log
            .lock()
            .unwrap()
            .push(format!("raise {}", window.id));
        if self.raise_fails {
            return Err(DeskError::Failed);
        }
        let mut windows = self.windows.lock().unwrap();
        for item in windows.iter_mut().filter(|item| item.id == window.id) {
            item.minimized = false;
        }
        drop(windows);
        if !self.raise_does_not_focus {
            self.focus(&window.id);
        }
        Ok(())
    }

    async fn back(
        &self,
        before: Option<&Window>,
        program: &Window,
        minimise: bool,
    ) -> Result<(), DeskError> {
        let before_id = before.map_or("-", |window| window.id.as_str()).to_string();
        self.log
            .lock()
            .unwrap()
            .push(format!("back {before_id} {minimise}"));
        if let Some(before) = before {
            self.focus(&before.id);
        }
        if minimise {
            for item in self
                .windows
                .lock()
                .unwrap()
                .iter_mut()
                .filter(|item| item.id == program.id)
            {
                item.minimized = true;
            }
        }
        Ok(())
    }
}

/// What the keys do: a tap, a hold, and how many keys are down.
#[derive(Default)]
struct Keys {
    desk: Option<Arc<Pretend>>,
    log: Arc<Mutex<Vec<String>>>,
    press_fails: bool,
    hold_fails: bool,
    down: Arc<AtomicUsize>,
    /// The person moves to this window as the keys go, as a person may.
    person_goes_to: Option<String>,
    /// Set when a hold ends by itself: silence, or its longest time.
    hold_ended: Arc<AtomicBool>,
}

impl Keys {
    fn with(desk: &Arc<Pretend>) -> Self {
        Self {
            desk: Some(Arc::clone(desk)),
            ..Self::default()
        }
    }

    fn log(&self) -> String {
        self.log.lock().unwrap().join(" ")
    }

    fn down(&self) -> usize {
        self.down.load(Ordering::SeqCst)
    }
}

struct FakeHold {
    down: Arc<AtomicUsize>,
    log: Arc<Mutex<Vec<String>>>,
    ended: Arc<AtomicBool>,
}

impl Holding for FakeHold {
    fn refresh(&self) -> bool {
        true
    }

    fn is_held(&self) -> bool {
        !self.ended.load(Ordering::SeqCst)
    }
}

impl Drop for FakeHold {
    fn drop(&mut self) {
        self.down.fetch_sub(1, Ordering::SeqCst);
        self.log.lock().unwrap().push("release".to_string());
    }
}

impl MacroActions for Keys {
    fn press_chord(&self, _: &[Modifier], key: &str) -> Result<(), InputError> {
        if self.press_fails {
            self.log.lock().unwrap().push(format!("tap {key} failed"));
            return Err(InputError::Backend("no".to_string()));
        }
        self.log.lock().unwrap().push(format!("tap {key}"));
        if let (Some(desk), Some(id)) = (&self.desk, &self.person_goes_to) {
            desk.focus(id);
        }
        Ok(())
    }

    fn open_url_command(&self, _: &str) -> (String, Vec<String>) {
        (String::new(), Vec::new())
    }

    fn desk(&self) -> Option<Arc<dyn Desk>> {
        self.desk.clone().map(|desk| desk as Arc<dyn Desk>)
    }

    fn hold_chord(
        &self,
        _: &[Modifier],
        key: &str,
        _: HoldTimes,
    ) -> Result<Box<dyn Holding>, InputError> {
        if self.hold_fails {
            return Err(InputError::Backend("no".to_string()));
        }
        self.log.lock().unwrap().push(format!("hold {key}"));
        self.down.fetch_add(1, Ordering::SeqCst);
        Ok(Box::new(FakeHold {
            down: Arc::clone(&self.down),
            log: Arc::clone(&self.log),
            ended: Arc::clone(&self.hold_ended),
        }))
    }
}

async fn tap(keys: &Keys, desk: &Arc<Pretend>, key: &str) -> Result<Option<ProgramHold>, Failure> {
    press(
        keys,
        Arc::clone(desk) as Arc<dyn Desk>,
        &target(),
        &[Modifier::Ctrl],
        key,
        None,
    )
    .await
}

#[test]
fn the_pc_names_the_program_and_the_phone_does_not() {
    assert_eq!(named_not_open("discord"), "Discord is not open.");
    assert_eq!(named_not_open("/usr/bin/discord"), "Discord is not open.");
    assert_eq!(
        named_not_open("C:\\Apps\\discord.exe"),
        "Discord is not open."
    );
    assert_eq!(named_not_open(""), NOT_OPEN);
}

#[test]
fn the_words_a_press_gives_are_the_plain_sentences() {
    assert_eq!(Failure::NotOpen.words(), "The program is not open.");
    assert_eq!(
        Failure::NoDesk.words(),
        "This desktop does not let DrawerDeck bring a program forward."
    );
    assert_eq!(Failure::Press.words(), "Couldn't press the keys on this PC");
}

#[tokio::test(start_paused = true)]
async fn a_program_with_no_window_is_not_open_and_no_key_is_pressed() {
    let desk = Pretend::with(&[(EDITOR, 7, false)], EDITOR);
    let keys = Keys::with(&desk);
    assert_eq!(tap(&keys, &desk, "k").await.err(), Some(Failure::NotOpen));
    assert_eq!(keys.log(), "");
    assert_eq!(desk.log(), "");
}

#[tokio::test(start_paused = true)]
async fn a_desktop_that_cannot_bring_a_program_forward_presses_nothing() {
    let desk = Arc::new(Pretend {
        unsupported: true,
        ..Pretend::default()
    });
    let keys = Keys::with(&desk);
    assert_eq!(tap(&keys, &desk, "k").await.err(), Some(Failure::NoDesk));
    assert_eq!(keys.log(), "");
}

#[tokio::test(start_paused = true)]
async fn windows_that_cannot_be_read_press_nothing() {
    let desk = Arc::new(Pretend {
        unreadable: true,
        ..Pretend::default()
    });
    let keys = Keys::with(&desk);
    assert_eq!(
        tap(&keys, &desk, "k").await.err(),
        Some(Failure::NotReadable)
    );
    assert_eq!(keys.log(), "");
}

#[tokio::test(start_paused = true)]
async fn a_program_already_in_front_gets_the_keys_and_no_window_moves() {
    let desk = Pretend::with(&[(EDITOR, 7, false), (DISCORD, 100, false)], DISCORD);
    let keys = Keys::with(&desk);
    assert!(tap(&keys, &desk, "k").await.is_ok());
    assert_eq!(keys.log(), "tap k");
    assert_eq!(desk.log(), "");
}

#[tokio::test(start_paused = true)]
async fn the_program_is_brought_forward_proven_in_front_pressed_and_the_window_before_comes_back() {
    let desk = Pretend::with(&[(DISCORD, 100, false), (EDITOR, 7, false)], EDITOR);
    let keys = Keys::with(&desk);
    assert!(tap(&keys, &desk, "k").await.is_ok());
    assert_eq!(desk.log(), format!("raise {DISCORD} back {EDITOR} false"));
    assert_eq!(keys.log(), "tap k");
    assert_eq!(desk.front_id().as_deref(), Some(EDITOR));
}

#[tokio::test(start_paused = true)]
async fn a_minimised_program_is_minimised_again_after_the_keys() {
    let desk = Pretend::with(&[(DISCORD, 100, true), (EDITOR, 7, false)], EDITOR);
    let keys = Keys::with(&desk);
    assert!(tap(&keys, &desk, "k").await.is_ok());
    assert!(desk.find(DISCORD).is_some_and(|window| window.minimized));
    assert_eq!(desk.front_id().as_deref(), Some(EDITOR));
}

#[tokio::test(start_paused = true)]
async fn the_most_recently_raised_window_of_the_program_is_brought_forward() {
    // The list is bottom first: the last window of the program is the top one.
    let desk = Pretend::with(
        &[
            (DISCORD_TWO, 101, false),
            (EDITOR, 7, false),
            (DISCORD, 100, false),
        ],
        EDITOR,
    );
    let keys = Keys::with(&desk);
    assert!(tap(&keys, &desk, "k").await.is_ok());
    assert!(
        desk.log().starts_with(&format!("raise {DISCORD} ")),
        "{}",
        desk.log()
    );
}

#[tokio::test(start_paused = true)]
async fn a_window_of_another_process_is_never_brought_forward() {
    let desk = Pretend::with(&[(DISCORD, 100, false), (EDITOR, 7, false)], OTHER);
    let keys = Keys::with(&desk);
    let _ = tap(&keys, &desk, "k").await;
    assert!(
        !desk.log().contains(&format!("raise {EDITOR}")),
        "{}",
        desk.log()
    );
}

#[tokio::test(start_paused = true)]
async fn a_program_that_is_not_in_front_within_a_second_gets_no_key() {
    let desk = Arc::new(Pretend {
        raise_does_not_focus: true,
        ..Pretend::default()
    });
    *desk.windows.lock().unwrap() = vec![window(DISCORD, 100, false), window(EDITOR, 7, false)];
    *desk.front.lock().unwrap() = Some(EDITOR.to_string());
    let keys = Keys::with(&desk);
    assert_eq!(tap(&keys, &desk, "k").await.err(), Some(Failure::NotFront));
    assert_eq!(keys.log(), "", "no key is pressed");
    assert_eq!(
        desk.front_id().as_deref(),
        Some(EDITOR),
        "nothing was taken from the person"
    );
}

#[tokio::test(start_paused = true)]
async fn a_raise_that_fails_presses_nothing() {
    let desk = Arc::new(Pretend {
        raise_fails: true,
        ..Pretend::default()
    });
    *desk.windows.lock().unwrap() = vec![window(DISCORD, 100, false), window(EDITOR, 7, false)];
    *desk.front.lock().unwrap() = Some(EDITOR.to_string());
    let keys = Keys::with(&desk);
    assert_eq!(tap(&keys, &desk, "k").await.err(), Some(Failure::NotFront));
    assert_eq!(keys.log(), "");
    assert_eq!(desk.front_id().as_deref(), Some(EDITOR));
}

#[tokio::test(start_paused = true)]
async fn a_press_that_fails_brings_the_window_before_back_and_holds_nothing() {
    let desk = Pretend::with(&[(DISCORD, 100, false), (EDITOR, 7, false)], EDITOR);
    let keys = Keys {
        press_fails: true,
        ..Keys::with(&desk)
    };
    assert_eq!(tap(&keys, &desk, "k").await.err(), Some(Failure::Press));
    assert_eq!(keys.down(), 0);
    assert_eq!(desk.front_id().as_deref(), Some(EDITOR));
}

#[tokio::test(start_paused = true)]
async fn when_the_person_went_elsewhere_nothing_is_brought_back() {
    let desk = Pretend::with(
        &[(DISCORD, 100, false), (EDITOR, 7, false), (OTHER, 8, false)],
        EDITOR,
    );
    let keys = Keys {
        person_goes_to: Some(OTHER.to_string()),
        ..Keys::with(&desk)
    };
    assert!(tap(&keys, &desk, "k").await.is_ok());
    assert!(!desk.log().contains("back"), "{}", desk.log());
    assert_eq!(desk.front_id().as_deref(), Some(OTHER));
}

#[tokio::test(start_paused = true)]
async fn two_presses_run_one_after_the_other() {
    let desk = Pretend::with(&[(DISCORD, 100, false), (EDITOR, 7, false)], EDITOR);
    let keys = Keys::with(&desk);
    let t = target();
    let first = press(&keys, desk.clone(), &t, &[], "k", None);
    let second = press(&keys, desk.clone(), &t, &[], "j", None);
    let (a, b) = tokio::join!(first, second);
    assert!(a.is_ok() && b.is_ok());
    assert_eq!(
        keys.log(),
        "tap k tap j",
        "the second press waits for the first to put the window back"
    );
    assert_eq!(
        desk.log(),
        format!("raise {DISCORD} back {EDITOR} false raise {DISCORD} back {EDITOR} false")
    );
}

#[tokio::test(start_paused = true)]
async fn a_hold_keeps_the_program_in_front_and_puts_the_window_back_when_it_lets_go() {
    let desk = Pretend::with(&[(DISCORD, 100, false), (EDITOR, 7, false)], EDITOR);
    let keys = Keys::with(&desk);
    let hold = press(&keys, desk.clone(), &target(), &[], "space", Some(HOLD))
        .await
        .expect("held")
        .expect("a hold");
    assert_eq!(keys.down(), 1);
    assert!(hold.refresh());
    assert_eq!(desk.front_id().as_deref(), Some(DISCORD));
    assert!(
        !desk.log().contains("back"),
        "the window stays while the finger is down"
    );
    drop(hold);
    tokio::time::sleep(Duration::from_millis(10)).await;
    assert_eq!(keys.down(), 0);
    assert_eq!(
        desk.front_id().as_deref(),
        Some(EDITOR),
        "the window before comes back"
    );
    assert_eq!(keys.log(), "hold space release");
}

#[tokio::test(start_paused = true)]
async fn a_hold_that_cannot_press_holds_nothing_and_puts_the_window_back() {
    let desk = Pretend::with(&[(DISCORD, 100, false), (EDITOR, 7, false)], EDITOR);
    let keys = Keys {
        hold_fails: true,
        ..Keys::with(&desk)
    };
    let result = press(&keys, desk.clone(), &target(), &[], "space", Some(HOLD)).await;
    assert_eq!(result.err(), Some(Failure::Press));
    assert_eq!(keys.down(), 0);
    assert_eq!(desk.front_id().as_deref(), Some(EDITOR));
}

#[tokio::test(start_paused = true)]
async fn a_press_cut_short_still_puts_the_window_back_and_leaves_no_key_down() {
    let desk = Pretend::with(&[(DISCORD, 100, false), (EDITOR, 7, false)], EDITOR);
    let keys = Keys::with(&desk);
    let t = target();
    tokio::select! {
        _ = press(&keys, desk.clone(), &t, &[Modifier::Ctrl], "k", None) => {}
        () = tokio::time::sleep(Duration::from_millis(50)) => {}
    }
    tokio::time::sleep(Duration::from_millis(10)).await;
    assert_eq!(keys.down(), 0);
    assert_eq!(
        desk.front_id().as_deref(),
        Some(EDITOR),
        "cut short, the window comes back"
    );
}

#[tokio::test(start_paused = true)]
async fn a_hold_dropped_while_its_window_is_still_being_brought_back_gives_the_keys_up_first() {
    let desk = Pretend::with(&[(DISCORD, 100, false), (EDITOR, 7, false)], EDITOR);
    let keys = Keys::with(&desk);
    let hold = press(&keys, desk.clone(), &target(), &[], "space", Some(HOLD))
        .await
        .expect("held")
        .expect("a hold");
    drop(hold);
    assert_eq!(
        keys.down(),
        0,
        "the keys are up as soon as the hold is dropped"
    );
}

const SEND_TO_PROGRAM: &str = "[[macros]]\nid = \"send\"\nlabel = \"Send\"\nkind = \"hotkey\"\nkeys = [\"ctrl\", \"k\"]\nhold = true\n\n[macros.to]\ncommand = \"deck-test-program-not-here\"\n";

/// The run of `id` once it has ended.
async fn finished(service: &MacroService, id: &str) -> deck_protocol::MacroRun {
    for _ in 0..300 {
        let list = service.catalog();
        if let Some(run) = list.runs.iter().find(|run| {
            run.macro_id == id && run.state != deck_protocol::MacroRunState::Running as i32
        }) {
            return run.clone();
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("the run of {id} did not end");
}

#[tokio::test]
async fn a_button_whose_program_is_not_open_tells_the_phone_so_and_presses_nothing() {
    let desk = Pretend::with(&[(EDITOR, 7, false)], EDITOR);
    let keys = Arc::new(Keys::with(&desk));
    let registry = MacroRegistry::from_toml(SEND_TO_PROGRAM).expect("valid buttons");
    let service = MacroService::with_actions(registry, MacroSettings::default(), keys.clone());
    service.run("send", true).expect("the run starts");
    let run = finished(&service, "send").await;
    assert_eq!(run.state, deck_protocol::MacroRunState::Failed as i32);
    assert_eq!(
        run.error, NOT_OPEN,
        "a phone is given the words without the name"
    );
    assert_eq!(keys.log(), "");
    assert_eq!(desk.log(), "");
}

#[tokio::test]
async fn a_hold_in_a_program_that_is_not_open_holds_nothing() {
    let desk = Pretend::with(&[(EDITOR, 7, false)], EDITOR);
    let keys = Arc::new(Keys::with(&desk));
    let registry = MacroRegistry::from_toml(SEND_TO_PROGRAM).expect("valid buttons");
    let service = MacroService::with_actions(registry, MacroSettings::default(), keys.clone());
    let result = service.hold_in_program("send", HOLD).await;
    assert_eq!(result.err(), Some(Failure::NotOpen));
    assert_eq!(keys.down(), 0);
    assert_eq!(desk.log(), "");
}

#[tokio::test]
async fn a_button_on_a_desktop_that_cannot_bring_programs_forward_says_so() {
    // The actions give no desk at all: the same sentence as a desk that is unsupported.
    let keys = Arc::new(Keys::default());
    let registry = MacroRegistry::from_toml(SEND_TO_PROGRAM).expect("valid buttons");
    let service = MacroService::with_actions(registry, MacroSettings::default(), keys.clone());
    service.run("send", true).expect("the run starts");
    let run = finished(&service, "send").await;
    assert_eq!(run.error, NO_DESK);
    assert_eq!(keys.log(), "");
}

/// A target for `pids` that shares the turns of the presses with the others.
fn target_on(turns: &Turns, pids: Vec<u32>) -> Target {
    let base = target();
    Target {
        pids,
        processes: base.processes,
        turns: Arc::clone(turns),
    }
}

/// A hold keeps the turn: a press for another program waits for it, gives up
/// after a second with "Another button is being held.", and presses nothing.
#[tokio::test(start_paused = true)]
async fn a_held_program_keeps_its_turn_so_another_button_cannot_bring_its_program_forward() {
    let desk = Pretend::with(
        &[(DISCORD, 100, false), (OTHER, 8, false), (EDITOR, 7, false)],
        EDITOR,
    );
    let keys = Keys::with(&desk);
    let turns: Turns = Arc::default();
    let hold = press_with(
        &keys,
        &desk,
        &target_on(&turns, vec![100]),
        "space",
        Some(HOLD),
    )
    .await
    .expect("held");
    assert!(hold.is_some());
    assert_eq!(desk.front_id().as_deref(), Some(DISCORD));

    let other = press_with(&keys, &desk, &target_on(&turns, vec![8]), "j", None).await;
    assert_eq!(other.err(), Some(Failure::Busy));
    assert!(
        !desk.log().contains(&format!("raise {OTHER}")),
        "{}",
        desk.log()
    );
    assert_eq!(
        keys.log(),
        "hold space",
        "no key of the other button is pressed"
    );
    drop(hold);
}

#[test]
fn the_words_for_a_button_that_is_waiting_for_another_are_the_plain_sentence() {
    assert_eq!(Failure::Busy.words(), "Another button is being held.");
}

#[tokio::test(start_paused = true)]
async fn when_the_hold_lets_go_the_next_press_gets_its_turn() {
    let desk = Pretend::with(
        &[(DISCORD, 100, false), (OTHER, 8, false), (EDITOR, 7, false)],
        EDITOR,
    );
    let keys = Keys::with(&desk);
    let turns: Turns = Arc::default();
    let hold = press_with(
        &keys,
        &desk,
        &target_on(&turns, vec![100]),
        "space",
        Some(HOLD),
    )
    .await
    .expect("held");
    drop(hold);
    tokio::time::sleep(Duration::from_millis(10)).await;
    let next = press_with(&keys, &desk, &target_on(&turns, vec![8]), "j", None).await;
    assert!(next.is_ok(), "the press did not get its turn");
    assert_eq!(desk.front_id().as_deref(), Some(EDITOR));
}

#[tokio::test(start_paused = true)]
async fn a_hold_that_ends_by_silence_gives_the_turn_back_without_a_drop() {
    let desk = Pretend::with(
        &[(DISCORD, 100, false), (OTHER, 8, false), (EDITOR, 7, false)],
        EDITOR,
    );
    let keys = Keys::with(&desk);
    let turns: Turns = Arc::default();
    let hold = press_with(
        &keys,
        &desk,
        &target_on(&turns, vec![100]),
        "space",
        Some(HOLD),
    )
    .await
    .expect("held");
    // The keys went up on their own: the window must come back and the turn with it.
    keys.hold_ended.store(true, Ordering::SeqCst);
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(
        desk.front_id().as_deref(),
        Some(EDITOR),
        "the window before comes back"
    );
    let next = press_with(&keys, &desk, &target_on(&turns, vec![8]), "j", None).await;
    assert!(next.is_ok(), "the press did not get its turn");
    drop(hold);
}

#[tokio::test(start_paused = true)]
async fn a_hold_that_ends_by_its_longest_time_gives_the_turn_back() {
    let desk = Pretend::with(
        &[(DISCORD, 100, false), (OTHER, 8, false), (EDITOR, 7, false)],
        EDITOR,
    );
    let keys = Keys::with(&desk);
    let turns: Turns = Arc::default();
    let short = HoldTimes {
        silence: Duration::from_secs(600),
        max: Duration::from_secs(1),
    };
    let hold = press_with(
        &keys,
        &desk,
        &target_on(&turns, vec![100]),
        "space",
        Some(short),
    )
    .await
    .expect("held");
    keys.hold_ended.store(true, Ordering::SeqCst);
    tokio::time::sleep(Duration::from_millis(300)).await;
    let next = press_with(&keys, &desk, &target_on(&turns, vec![8]), "j", None).await;
    assert!(next.is_ok(), "the press did not get its turn");
    drop(hold);
}

#[tokio::test(start_paused = true)]
async fn a_press_that_gives_up_waiting_is_not_in_the_queue_and_loses_no_turn() {
    let desk = Pretend::with(
        &[(DISCORD, 100, false), (OTHER, 8, false), (EDITOR, 7, false)],
        EDITOR,
    );
    let keys = Keys::with(&desk);
    let turns: Turns = Arc::default();
    let hold = press_with(
        &keys,
        &desk,
        &target_on(&turns, vec![100]),
        "space",
        Some(HOLD),
    )
    .await
    .expect("held");
    // A waiting press cut short by its connection ending.
    let waiting = target_on(&turns, vec![8]);
    tokio::select! {
        _ = press_with(&keys, &desk, &waiting, "j", None) => panic!("the turn is held"),
        () = tokio::time::sleep(Duration::from_millis(100)) => {}
    }
    drop(hold);
    tokio::time::sleep(Duration::from_millis(10)).await;
    let next = press_with(&keys, &desk, &waiting, "j", None).await;
    assert!(next.is_ok(), "the press did not get its turn");
}

#[tokio::test(start_paused = true)]
async fn after_every_failure_the_next_press_still_gets_its_turn() {
    let desk = Pretend::with(&[(DISCORD, 100, false), (EDITOR, 7, false)], EDITOR);
    let t = target_on(&Arc::default(), vec![100]);
    // Not open.
    let keys = Keys::with(&desk);
    assert!(
        press_with(
            &keys,
            &desk,
            &target_on(&Arc::default(), vec![555]),
            "k",
            None
        )
        .await
        .is_err()
    );
    assert!(press_with(&keys, &desk, &t, "k", None).await.is_ok());
    // Keys that cannot be pressed.
    let failing = Keys {
        press_fails: true,
        ..Keys::with(&desk)
    };
    assert!(press_with(&failing, &desk, &t, "k", None).await.is_err());
    assert!(press_with(&keys, &desk, &t, "k", None).await.is_ok());
    // A hold that cannot be made.
    let no_hold = Keys {
        hold_fails: true,
        ..Keys::with(&desk)
    };
    assert!(
        press_with(&no_hold, &desk, &t, "space", Some(HOLD))
            .await
            .is_err()
    );
    assert!(press_with(&keys, &desk, &t, "k", None).await.is_ok());
}

#[tokio::test(start_paused = true)]
async fn a_hold_can_be_made_again_for_the_same_program_after_the_first_is_dropped() {
    let desk = Pretend::with(&[(DISCORD, 100, false), (EDITOR, 7, false)], EDITOR);
    let keys = Keys::with(&desk);
    let turns: Turns = Arc::default();
    let t = target_on(&turns, vec![100]);
    let first = press_with(&keys, &desk, &t, "space", Some(HOLD))
        .await
        .expect("held");
    drop(first);
    tokio::time::sleep(Duration::from_millis(10)).await;
    let second = press_with(&keys, &desk, &t, "space", Some(HOLD)).await;
    assert!(second.is_ok(), "the press did not get its turn");
}

/// The press with `target` on `desk`'s keys.
async fn press_with(
    keys: &Keys,
    desk: &Arc<Pretend>,
    target: &Target,
    key: &str,
    hold: Option<HoldTimes>,
) -> Result<Option<ProgramHold>, Failure> {
    press(
        keys,
        Arc::clone(desk) as Arc<dyn Desk>,
        target,
        &[Modifier::Ctrl],
        key,
        hold,
    )
    .await
}
