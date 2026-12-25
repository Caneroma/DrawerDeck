//! The level service with pretended tools and buttons: no sound, brightness or key
//! is touched. The tools record what they were asked, and how many run at once.

use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

use async_trait::async_trait;
use deck_protocol::{Modifier, SwitchState};
use tokio::time::Instant;

use super::buttons::LevelButtons;
use super::outputs::{Availability, Outputs, Port, Sink};
use super::service::{LISTING_EVERY, LevelError, LevelService, Offers};
use super::tools::{LevelTools, Stream};
use crate::macros::few::{FewOutput, FewSpec};
use crate::macros::level::{LevelHow, LevelOf, LevelSpec};

#[derive(Default)]
struct Fake {
    pc: Mutex<Option<f64>>,
    mic: Mutex<Option<f64>>,
    light: Mutex<Option<f64>>,
    streams: Mutex<Option<Vec<Stream>>>,
    fail_sets: AtomicBool,
    /// How long a set takes.
    delay: Mutex<Duration>,
    /// How long a read of the PC's level takes.
    read_delay: Mutex<Duration>,
    /// How many times the PC's level was read.
    reads: AtomicUsize,
    calls: Mutex<Vec<String>>,
    running: AtomicUsize,
    most_at_once: AtomicUsize,
    presses: Mutex<Vec<(Instant, String)>>,
    /// The sound server's outputs as they are now; None: the listing cannot be read.
    outputs: Mutex<Option<Outputs>>,
}

impl Fake {
    fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    fn set_delay(&self, delay: Duration) {
        *self.delay.lock().unwrap() = delay;
    }

    fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }

    async fn enter(&self, call: String) -> bool {
        let now = self.running.fetch_add(1, Ordering::SeqCst) + 1;
        self.most_at_once.fetch_max(now, Ordering::SeqCst);
        self.calls.lock().unwrap().push(call);
        let delay = *self.delay.lock().unwrap();
        if !delay.is_zero() {
            tokio::time::sleep(delay).await;
        }
        self.running.fetch_sub(1, Ordering::SeqCst);
        !self.fail_sets.load(Ordering::SeqCst)
    }
}

#[async_trait]
impl LevelTools for Fake {
    async fn pc(&self) -> Option<f64> {
        self.reads.fetch_add(1, Ordering::SeqCst);
        let delay = *self.read_delay.lock().unwrap();
        if !delay.is_zero() {
            tokio::time::sleep(delay).await;
        }
        *self.pc.lock().unwrap()
    }
    async fn set_pc(&self, value: f64) -> bool {
        self.enter(format!("pc {value}")).await
    }
    async fn mic(&self) -> Option<f64> {
        *self.mic.lock().unwrap()
    }
    async fn set_mic(&self, value: f64) -> bool {
        self.enter(format!("mic {value}")).await
    }
    async fn light(&self) -> Option<f64> {
        *self.light.lock().unwrap()
    }
    async fn set_light(&self, value: f64) -> bool {
        self.enter(format!("light {value}")).await
    }
    async fn streams(&self, command: &str, _args: &[String]) -> Option<Vec<Stream>> {
        self.calls.lock().unwrap().push(format!("list {command}"));
        self.streams.lock().unwrap().clone()
    }
    async fn set_stream(&self, id: u64, value: f64) -> bool {
        self.enter(format!("stream {id} {value}")).await
    }
    async fn outputs(&self) -> Option<Outputs> {
        self.calls.lock().unwrap().push("outputs".to_string());
        self.outputs.lock().unwrap().clone()
    }
    async fn set_default_output(&self, name: &str) -> bool {
        let done = self.enter(format!("default {name}")).await;
        if done && let Some(outputs) = self.outputs.lock().unwrap().as_mut() {
            outputs.default = Some(name.to_string());
        }
        done
    }
    async fn set_output_port(&self, name: &str, port: &str) -> bool {
        self.enter(format!("port {name} {port}")).await
    }
    async fn press(&self, modifiers: &[Modifier], key: &str) -> bool {
        // Key presses are not behind the gate of the sound tools: no `enter` here.
        self.presses
            .lock()
            .unwrap()
            .push((Instant::now(), format!("{modifiers:?} {key}")));
        self.calls.lock().unwrap().push(format!("press {key}"));
        true
    }
    fn keys_available(&self) -> bool {
        true
    }
}

/// The buttons the service is told about. Tests change them to show a button
/// that was changed or deleted.
#[derive(Default)]
struct Buttons {
    list: Mutex<Vec<(String, LevelSpec)>>,
    few: Mutex<Vec<(String, FewSpec)>>,
}

impl Buttons {
    fn with_defaults() -> Arc<Self> {
        let buttons = Arc::new(Self::default());
        buttons.put("vol", wheel(LevelOf::Pc));
        buttons.put("light", wheel(LevelOf::Light));
        buttons.put("mic", wheel(LevelOf::Mic));
        buttons.put("keys", keys(&["right"], &["left"]));
        buttons.put("spot", program("spotify"));
        buttons
    }

    fn put(&self, id: &str, spec: LevelSpec) {
        let mut list = self.list.lock().unwrap();
        list.retain(|(existing, _)| existing != id);
        list.push((id.to_string(), spec));
    }

    fn remove(&self, id: &str) {
        self.list
            .lock()
            .unwrap()
            .retain(|(existing, _)| existing != id);
    }

    fn put_few(&self, id: &str, spec: FewSpec) {
        let mut list = self.few.lock().unwrap();
        list.retain(|(existing, _)| existing != id);
        list.push((id.to_string(), spec));
    }
}

impl LevelButtons for Buttons {
    fn all(&self) -> Vec<(String, LevelSpec)> {
        self.list.lock().unwrap().clone()
    }
    fn spec(&self, macro_id: &str) -> Option<LevelSpec> {
        self.list
            .lock()
            .unwrap()
            .iter()
            .find(|(id, _)| id == macro_id)
            .map(|(_, spec)| spec.clone())
    }
    fn few(&self) -> Vec<(String, FewSpec)> {
        self.few.lock().unwrap().clone()
    }
    fn few_spec(&self, macro_id: &str) -> Option<FewSpec> {
        self.few
            .lock()
            .unwrap()
            .iter()
            .find(|(id, _)| id == macro_id)
            .map(|(_, spec)| spec.clone())
    }
}

fn wheel(of: LevelOf) -> LevelSpec {
    LevelSpec {
        of,
        how: LevelHow::Wheel,
        command: String::new(),
        args: Vec::new(),
        right: Vec::new(),
        left: Vec::new(),
    }
}

fn program(command: &str) -> LevelSpec {
    LevelSpec {
        command: command.to_string(),
        ..wheel(LevelOf::Program)
    }
}

fn keys(right: &[&str], left: &[&str]) -> LevelSpec {
    LevelSpec {
        right: right.iter().map(|s| s.to_string()).collect(),
        left: left.iter().map(|s| s.to_string()).collect(),
        ..wheel(LevelOf::Keys)
    }
}

struct Setup {
    fake: Arc<Fake>,
    buttons: Arc<Buttons>,
    levels: LevelService,
}

fn setup() -> Setup {
    let fake = Fake::new();
    let buttons = Buttons::with_defaults();
    let levels = LevelService::new(fake.clone(), buttons.clone());
    Setup {
        fake,
        buttons,
        levels,
    }
}

#[tokio::test(start_paused = true)]
async fn the_newest_value_wins_and_the_last_one_is_always_set_one_tool_at_a_time() {
    let Setup { fake, levels, .. } = setup();
    fake.set_delay(Duration::from_millis(10));
    let spec = wheel(LevelOf::Pc);
    let mut tasks = Vec::new();
    for step in 1..=100 {
        let levels = levels.clone();
        let spec = spec.clone();
        tasks.push(tokio::spawn(async move {
            levels.set("vol", &spec, f64::from(step) / 100.0).await
        }));
        tokio::task::yield_now().await;
    }
    for task in tasks {
        assert_eq!(task.await.unwrap(), Ok(()));
    }
    let calls = fake.calls();
    assert_eq!(calls.last().map(String::as_str), Some("pc 1"), "{calls:?}");
    assert!(
        calls.len() < 100,
        "superseded values are dropped: {}",
        calls.len()
    );
    assert_eq!(fake.most_at_once.load(Ordering::SeqCst), 1);
}

#[tokio::test(start_paused = true)]
async fn every_tool_runs_one_at_a_time_across_controls() {
    let Setup { fake, levels, .. } = setup();
    fake.set_delay(Duration::from_millis(5));
    let pc = wheel(LevelOf::Pc);
    let mic = wheel(LevelOf::Mic);
    let (a, b) = tokio::join!(levels.set("pc", &pc, 0.3), levels.set("mic", &mic, 0.6));
    assert_eq!((a, b), (Ok(()), Ok(())));
    assert_eq!(fake.most_at_once.load(Ordering::SeqCst), 1);
}

#[tokio::test(start_paused = true)]
async fn a_value_that_is_not_finite_is_refused_and_others_are_clamped() {
    let Setup { fake, levels, .. } = setup();
    let spec = wheel(LevelOf::Pc);
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert!(matches!(
            levels.set("vol", &spec, bad).await,
            Err(LevelError::Invalid(_))
        ));
    }
    assert!(fake.calls().is_empty(), "{:?}", fake.calls());

    levels.set("vol", &spec, 1.7).await.unwrap();
    levels.set("vol", &spec, -0.3).await.unwrap();
    assert_eq!(fake.calls(), ["pc 1", "pc 0"]);
}

#[tokio::test(start_paused = true)]
async fn brightness_never_goes_below_five_percent() {
    let Setup { fake, levels, .. } = setup();
    levels
        .set("light", &wheel(LevelOf::Light), 0.0)
        .await
        .unwrap();
    levels
        .set("light", &wheel(LevelOf::Light), 0.01)
        .await
        .unwrap();
    levels
        .set("light", &wheel(LevelOf::Light), 0.5)
        .await
        .unwrap();
    assert_eq!(fake.calls(), ["light 0.05", "light 0.05", "light 0.5"]);
}

#[tokio::test(start_paused = true)]
async fn a_failed_tool_is_reported_and_nothing_is_claimed() {
    let Setup { fake, levels, .. } = setup();
    fake.fail_sets.store(true, Ordering::SeqCst);
    assert_eq!(
        levels.set("vol", &wheel(LevelOf::Mic), 0.5).await,
        Err(LevelError::Failed)
    );
}

#[tokio::test(start_paused = true)]
async fn a_program_sets_only_its_own_streams_and_says_not_playing_when_it_has_none() {
    let Setup { fake, levels, .. } = setup();
    *fake.streams.lock().unwrap() = Some(vec![
        Stream {
            id: 7,
            volume: Some(0.9),
        },
        Stream {
            id: 9,
            volume: Some(0.2),
        },
    ]);
    levels.set("spot", &program("spotify"), 0.4).await.unwrap();
    assert_eq!(
        fake.calls(),
        ["list spotify", "stream 7 0.4", "stream 9 0.4"]
    );

    *fake.streams.lock().unwrap() = Some(Vec::new());
    let before = fake.calls().len();
    assert_eq!(
        levels.set("other", &program("notes"), 0.8).await,
        Err(LevelError::NotPlaying)
    );
    assert_eq!(fake.calls().len(), before + 1, "only the listing ran");
}

#[tokio::test(start_paused = true)]
async fn a_stream_that_appears_later_gets_the_level_only_when_the_person_set_one() {
    let Setup { fake, levels, .. } = setup();
    *fake.streams.lock().unwrap() = Some(vec![Stream {
        id: 1,
        volume: Some(0.5),
    }]);
    let spec = program("spotify");

    // Nobody set a level: a new stream is left alone.
    let state = levels.observe(&[("spot".into(), spec.clone())]).await;
    assert!(
        fake.calls()
            .iter()
            .all(|call| !call.starts_with("stream 1"))
    );
    assert_eq!(state[0].value, Some(0.5));

    levels.set("spot", &spec, 0.3).await.unwrap();
    *fake.streams.lock().unwrap() = Some(vec![
        Stream {
            id: 1,
            volume: Some(0.3),
        },
        Stream {
            id: 4,
            volume: Some(0.9),
        },
    ]);
    let before = fake.calls().len();
    levels.observe(&[("spot".into(), spec.clone())]).await;
    let later: Vec<String> = fake.calls()[before..].to_vec();
    assert_eq!(later, ["list spotify", "stream 4 0.3"], "{later:?}");

    // Once it has the level it is not set again.
    let before = fake.calls().len();
    levels.observe(&[("spot".into(), spec)]).await;
    assert!(
        fake.calls()[before..]
            .iter()
            .all(|call| !call.starts_with("stream"))
    );
}

#[tokio::test(start_paused = true)]
async fn a_program_level_changed_elsewhere_is_not_put_back_and_the_person_level_is_forgotten() {
    let Setup { fake, levels, .. } = setup();
    let spec = program("spotify");
    *fake.streams.lock().unwrap() = Some(vec![Stream {
        id: 1,
        volume: Some(0.5),
    }]);
    levels.set("spot", &spec, 0.3).await.unwrap();

    // Turned up in the PC's mixer: 0.8 is more than 1 % away from 0.3.
    *fake.streams.lock().unwrap() = Some(vec![Stream {
        id: 1,
        volume: Some(0.8),
    }]);
    levels.observe(&[("spot".into(), spec.clone())]).await;

    // The next song opens a new stream: it is left at its own level.
    *fake.streams.lock().unwrap() = Some(vec![
        Stream {
            id: 1,
            volume: Some(0.8),
        },
        Stream {
            id: 4,
            volume: Some(0.9),
        },
    ]);
    let before = fake.calls().len();
    levels.observe(&[("spot".into(), spec)]).await;
    assert!(
        fake.calls()[before..]
            .iter()
            .all(|call| !call.starts_with("stream"))
    );
}

#[tokio::test(start_paused = true)]
async fn a_level_within_one_per_cent_of_the_person_level_is_still_ours() {
    let Setup { fake, levels, .. } = setup();
    let spec = program("spotify");
    *fake.streams.lock().unwrap() = Some(vec![Stream {
        id: 1,
        volume: Some(0.3),
    }]);
    levels.set("spot", &spec, 0.3).await.unwrap();
    *fake.streams.lock().unwrap() = Some(vec![
        Stream {
            id: 1,
            volume: Some(0.305),
        },
        Stream {
            id: 4,
            volume: Some(0.9),
        },
    ]);
    let before = fake.calls().len();
    levels.observe(&[("spot".into(), spec)]).await;
    assert_eq!(fake.calls()[before..], ["list spotify", "stream 4 0.3"]);
}

#[tokio::test(start_paused = true)]
async fn a_stream_number_the_sound_server_gives_out_again_gets_the_level_as_a_new_stream() {
    let Setup { fake, levels, .. } = setup();
    let spec = program("spotify");
    *fake.streams.lock().unwrap() = Some(vec![Stream {
        id: 1,
        volume: Some(0.3),
    }]);
    levels.set("spot", &spec, 0.3).await.unwrap();

    // The stream is gone (the program is not playing) ...
    *fake.streams.lock().unwrap() = Some(Vec::new());
    levels.observe(&[("spot".into(), spec.clone())]).await;

    // ... and a new one takes its number.
    *fake.streams.lock().unwrap() = Some(vec![Stream {
        id: 1,
        volume: Some(0.9),
    }]);
    let before = fake.calls().len();
    levels.observe(&[("spot".into(), spec)]).await;
    assert_eq!(fake.calls()[before..], ["list spotify", "stream 1 0.3"]);
}

#[tokio::test(start_paused = true)]
async fn a_level_that_cannot_be_read_is_not_claimed() {
    let Setup { fake, levels, .. } = setup();
    *fake.pc.lock().unwrap() = Some(0.45);
    let state = levels
        .observe(&[
            ("vol".into(), wheel(LevelOf::Pc)),
            ("mic".into(), wheel(LevelOf::Mic)),
        ])
        .await;
    assert_eq!(state[0].value, Some(0.45));
    assert_eq!(state[0].state, SwitchState::On as i32);
    assert_eq!(state[1].value, None);
    assert_eq!(state[1].state, SwitchState::Unknown as i32);
}

#[tokio::test(start_paused = true)]
async fn a_program_with_no_stream_is_off_and_a_listing_that_fails_is_unknown_and_keys_are_on() {
    let Setup { fake, levels, .. } = setup();
    let spot = program("spotify");
    *fake.streams.lock().unwrap() = Some(Vec::new());
    let state = levels
        .observe(&[
            ("spot".into(), spot.clone()),
            ("keys".into(), keys(&["right"], &["left"])),
        ])
        .await;
    assert_eq!(state[0].state, SwitchState::Off as i32);
    assert_eq!(state[0].value, None);
    assert_eq!(
        state[1].state,
        SwitchState::On as i32,
        "a wheel of keys has no number"
    );
    assert_eq!(state[1].value, None);

    *fake.streams.lock().unwrap() = None;
    let state = levels.observe(&[("spot".into(), spot)]).await;
    assert_eq!(state[0].state, SwitchState::Unknown as i32);
    assert_eq!(state[0].value, None);
}

#[tokio::test(start_paused = true)]
async fn levels_are_read_once_for_every_watcher_and_only_while_someone_watches() {
    let Setup { fake, levels, .. } = setup();
    tokio::time::sleep(Duration::from_millis(3500)).await;
    assert_eq!(
        fake.reads.load(Ordering::SeqCst),
        0,
        "nobody looks: nothing runs"
    );

    let first = levels.watch();
    tokio::time::sleep(Duration::from_millis(3500)).await;
    let one_watcher = fake.reads.load(Ordering::SeqCst);
    assert!((3..=5).contains(&one_watcher), "{one_watcher}");
    drop(first);

    let Setup { fake, levels, .. } = setup();
    let watchers: Vec<_> = (0..3).map(|_| levels.watch()).collect();
    tokio::time::sleep(Duration::from_millis(3500)).await;
    let three = fake.reads.load(Ordering::SeqCst);
    assert!(
        (3..=5).contains(&three),
        "three watchers read as one: {three}"
    );
    drop(watchers);
}

#[tokio::test(start_paused = true)]
async fn after_a_set_the_states_are_read_at_once_and_published_to_the_watchers() {
    let Setup { fake, levels, .. } = setup();
    let mut watch = levels.watch();
    tokio::time::sleep(Duration::from_millis(10)).await;
    *fake.pc.lock().unwrap() = Some(0.2);
    let reads = fake.reads.load(Ordering::SeqCst);
    levels.set("vol", &wheel(LevelOf::Pc), 0.2).await.unwrap();
    tokio::time::sleep(Duration::from_millis(1)).await;
    assert!(
        fake.reads.load(Ordering::SeqCst) > reads,
        "read straight after the set"
    );
    loop {
        watch.states.changed().await.unwrap();
        let shows_the_set = watch
            .states
            .borrow()
            .iter()
            .any(|state| state.macro_id == "vol" && state.value == Some(0.2));
        if shows_the_set {
            break;
        }
    }
}

#[tokio::test(start_paused = true)]
async fn keys_are_pressed_while_a_sound_read_holds_the_gate() {
    let Setup { fake, levels, .. } = setup();
    *fake.read_delay.lock().unwrap() = Duration::from_secs(2);
    let reading = {
        let levels = levels.clone();
        tokio::spawn(async move { levels.observe(&[("vol".into(), wheel(LevelOf::Pc))]).await })
    };
    tokio::task::yield_now().await;
    let started = Instant::now();
    levels
        .turn(1, "keys", &keys(&["right"], &["left"]), 1)
        .await
        .unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;
    let presses = fake.presses.lock().unwrap().clone();
    assert_eq!(presses.len(), 1, "the press did not wait for the read");
    assert!(presses[0].0.duration_since(started) < Duration::from_millis(50));
    reading.await.unwrap();
}

#[tokio::test(start_paused = true)]
async fn the_key_queue_is_dropped_when_the_connection_that_turned_ends() {
    let Setup { fake, levels, .. } = setup();
    let spec = keys(&["right"], &["left"]);
    levels.turn(7, "keys", &spec, 20).await.unwrap();
    tokio::time::sleep(Duration::from_millis(30)).await;
    levels.connection_ended(7);
    tokio::time::sleep(Duration::from_secs(1)).await;
    let pressed = fake.presses.lock().unwrap().len();
    assert!(pressed <= 2, "{pressed} presses after the connection ended");
}

#[tokio::test(start_paused = true)]
async fn the_key_queue_is_dropped_when_the_button_is_changed_meanwhile() {
    let Setup {
        fake,
        levels,
        buttons,
    } = setup();
    let spec = keys(&["right"], &["left"]);
    levels.turn(1, "keys", &spec, 20).await.unwrap();
    tokio::time::sleep(Duration::from_millis(30)).await;
    buttons.put("keys", keys(&["right"], &["left", "up"]));
    tokio::time::sleep(Duration::from_secs(1)).await;
    let pressed = fake.presses.lock().unwrap().len();
    assert!(pressed <= 2, "{pressed} presses after the button changed");
}

#[tokio::test(start_paused = true)]
async fn the_key_queue_is_dropped_when_the_button_is_deleted_meanwhile() {
    let Setup {
        fake,
        levels,
        buttons,
    } = setup();
    let spec = keys(&["right"], &["left"]);
    levels.turn(1, "keys", &spec, 20).await.unwrap();
    tokio::time::sleep(Duration::from_millis(30)).await;
    buttons.remove("keys");
    tokio::time::sleep(Duration::from_secs(1)).await;
    let pressed = fake.presses.lock().unwrap().len();
    assert!(
        pressed <= 2,
        "{pressed} presses after the button was deleted"
    );
}

#[tokio::test(start_paused = true)]
async fn a_turn_for_a_button_that_is_not_that_keys_wheel_is_refused() {
    let Setup { fake, levels, .. } = setup();
    assert!(matches!(
        levels.turn(1, "keys", &keys(&["up"], &["down"]), 1).await,
        Err(LevelError::Invalid(_))
    ));
    assert!(matches!(
        levels.turn(1, "vol", &wheel(LevelOf::Pc), 1).await,
        Err(LevelError::Invalid(_))
    ));
    assert!(fake.calls().is_empty());
}

#[tokio::test(start_paused = true)]
async fn a_keys_wheel_is_refused_for_set() {
    let Setup { fake, levels, .. } = setup();
    assert!(matches!(
        levels.set("keys", &keys(&["right"], &["left"]), 0.5).await,
        Err(LevelError::Invalid(_))
    ));
    assert!(fake.calls().is_empty());
}

#[tokio::test(start_paused = true)]
async fn a_turn_presses_one_key_per_step_in_its_direction_at_most_twenty() {
    let Setup { fake, levels, .. } = setup();
    let spec = keys(&["right"], &["left"]);
    // Twenty-five steps in one request are cut to twenty; the finger stays on
    // the wheel, which is what keeps the queue from being dropped.
    levels.turn(1, "keys", &spec, 25).await.unwrap();
    for _ in 0..10 {
        tokio::time::sleep(Duration::from_millis(100)).await;
        levels.turn(1, "keys", &spec, 0).await.unwrap();
    }
    levels.turn(1, "keys", &spec, -3).await.unwrap();
    tokio::time::sleep(Duration::from_secs(1)).await;
    let pressed: Vec<String> = fake
        .calls()
        .into_iter()
        .filter(|call| call.starts_with("press"))
        .collect();
    let rights = pressed
        .iter()
        .filter(|call| call.ends_with("right"))
        .count();
    let lefts = pressed.iter().filter(|call| call.ends_with("left")).count();
    assert_eq!((rights, lefts), (20, 3), "{pressed:?}");
}

#[tokio::test(start_paused = true)]
async fn no_more_than_forty_key_presses_in_any_second() {
    let Setup { fake, levels, .. } = setup();
    let spec = keys(&["right"], &["left"]);
    for _ in 0..10 {
        levels.turn(1, "keys", &spec, 20).await.unwrap();
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    tokio::time::sleep(Duration::from_secs(3)).await;
    let times: VecDeque<Instant> = fake
        .presses
        .lock()
        .unwrap()
        .iter()
        .map(|(at, _)| *at)
        .collect();
    assert!(!times.is_empty());
    for (index, start) in times.iter().enumerate() {
        let inside = times
            .iter()
            .skip(index)
            .take_while(|at| at.duration_since(*start) < Duration::from_secs(1))
            .count();
        assert!(inside <= 40, "{inside} presses within a second");
    }
}

#[tokio::test(start_paused = true)]
async fn the_steps_stop_when_the_finger_is_lifted_for_300_milliseconds() {
    let Setup { fake, levels, .. } = setup();
    let spec = keys(&["right"], &["left"]);
    let started = Instant::now();
    levels.turn(1, "keys", &spec, 20).await.unwrap();
    // Nothing more is sent: the finger is up.
    tokio::time::sleep(Duration::from_secs(2)).await;
    let presses = fake.presses.lock().unwrap().clone();
    assert!(
        !presses.is_empty() && presses.len() < 20,
        "{}",
        presses.len()
    );
    let last = presses.last().unwrap().0;
    assert!(
        last.duration_since(started) <= Duration::from_millis(330),
        "{last:?}"
    );
}

#[tokio::test(start_paused = true)]
async fn offers_say_only_what_can_be_read_now() {
    let fake = Fake::new();
    *fake.pc.lock().unwrap() = Some(0.2);
    *fake.streams.lock().unwrap() = Some(Vec::new());
    let offers: Offers = super::service::offers_now(fake.clone()).await;
    assert!(offers.pc);
    assert!(!offers.mic);
    assert!(!offers.light);
    assert!(offers.program);
    assert!(offers.keys);
}

// ----- one of a few: the outputs of the sound server, pretended -----

fn port(name: &str, kind: &str, availability: Availability) -> Port {
    Port {
        name: name.to_string(),
        description: kind.to_string(),
        kind: kind.to_string(),
        availability,
    }
}

fn sink(name: &str, description: &str) -> Sink {
    Sink {
        name: name.to_string(),
        description: description.to_string(),
        form_factor: String::new(),
        bus: String::new(),
        icon_name: String::new(),
        ports: Vec::new(),
        active_port: None,
    }
}

/// A card with a speaker and a headphone port (the headphones are unplugged),
/// and a second card with one output, which is the default.
fn two_cards() -> Outputs {
    let mut card = sink("card", "Built-in Audio");
    card.ports = vec![
        port("out-speaker", "Speaker", Availability::Unknown),
        port("out-headphones", "Headphones", Availability::NotAvailable),
    ];
    card.active_port = Some("out-speaker".to_string());
    Outputs {
        default: Some("card".to_string()),
        sinks: vec![card, sink("other", "Other Card")],
    }
}

/// The three outputs a button offers: the card's speakers, its headphones, the other card.
fn outputs_spec() -> FewSpec {
    FewSpec {
        outputs: vec![
            FewOutput {
                name: "card".into(),
                port: Some("out-speaker".into()),
                label: "Speakers".into(),
                icon: ":speaker-high".into(),
            },
            FewOutput {
                name: "card".into(),
                port: Some("out-headphones".into()),
                label: "Headphones".into(),
                icon: ":headphones".into(),
            },
            FewOutput {
                name: "other".into(),
                port: None,
                label: "Other".into(),
                icon: String::new(),
            },
        ],
    }
}

fn few_setup() -> Setup {
    let setup = setup();
    setup.buttons.put_few("outputs", outputs_spec());
    *setup.fake.outputs.lock().unwrap() = Some(two_cards());
    setup
}

/// The calls the sound tools got, without the listings.
fn changes(fake: &Fake) -> Vec<String> {
    fake.calls()
        .into_iter()
        .filter(|call| call != "outputs" && !call.starts_with("list "))
        .collect()
}

#[tokio::test(start_paused = true)]
async fn choosing_sets_the_default_output_then_its_port_and_never_moves_or_mutes_a_stream() {
    let Setup { fake, levels, .. } = few_setup();
    // The headphones are plugged in: that port is there to be chosen.
    fake.outputs.lock().unwrap().as_mut().unwrap().sinks[0].ports[1].availability =
        Availability::Available;
    levels.choose("outputs", &outputs_spec(), 2).await.unwrap();
    assert_eq!(changes(&fake), ["default card", "port card out-headphones"]);
    assert!(
        fake.calls()
            .iter()
            .all(|call| !call.contains("move") && !call.contains("mute")),
        "{:?}",
        fake.calls()
    );
}

#[tokio::test(start_paused = true)]
async fn a_choice_without_a_port_only_sets_the_default_output() {
    let Setup { fake, levels, .. } = few_setup();
    levels.choose("outputs", &outputs_spec(), 3).await.unwrap();
    assert_eq!(changes(&fake), ["default other"]);
}

#[tokio::test(start_paused = true)]
async fn the_newest_choice_wins_and_the_last_one_is_always_set_one_tool_at_a_time() {
    let Setup {
        fake,
        levels,
        buttons,
    } = few_setup();
    *fake.outputs.lock().unwrap() = Some(Outputs {
        default: None,
        sinks: vec![sink("a", "A"), sink("b", "B"), sink("c", "C")],
    });
    let spec = FewSpec {
        outputs: ["a", "b", "c"]
            .iter()
            .map(|name| FewOutput {
                name: name.to_string(),
                port: None,
                label: name.to_uppercase(),
                icon: String::new(),
            })
            .collect(),
    };
    fake.set_delay(Duration::from_millis(10));
    buttons.put_few("outputs", spec.clone());
    let mut tasks = Vec::new();
    for step in 1..=20u32 {
        let levels = levels.clone();
        let spec = spec.clone();
        tasks.push(tokio::spawn(async move {
            levels.choose("outputs", &spec, (step - 1) % 3 + 1).await
        }));
        tokio::task::yield_now().await;
    }
    for task in tasks {
        assert_eq!(task.await.unwrap(), Ok(()));
    }
    let defaults: Vec<String> = changes(&fake)
        .into_iter()
        .filter(|call| call.starts_with("default"))
        .collect();
    // The last choice was 20: output 2 (19 % 3 + 1), which is "b".
    assert_eq!(
        defaults.last().map(String::as_str),
        Some("default b"),
        "{defaults:?}"
    );
    assert!(
        defaults.len() < 20,
        "superseded choices are dropped: {defaults:?}"
    );
    assert_eq!(fake.most_at_once.load(Ordering::SeqCst), 1);
}

#[tokio::test(start_paused = true)]
async fn an_output_that_is_not_there_is_refused_as_not_there_and_nothing_is_set() {
    let Setup { fake, levels, .. } = few_setup();
    // The headphones are not available: that port is not there.
    assert_eq!(
        levels.choose("outputs", &outputs_spec(), 2).await,
        Err(LevelError::NotThere)
    );
    // The other card is not listed at all.
    let mut listing = two_cards();
    listing.sinks.retain(|sink| sink.name != "other");
    *fake.outputs.lock().unwrap() = Some(listing);
    assert_eq!(
        levels.choose("outputs", &outputs_spec(), 3).await,
        Err(LevelError::NotThere)
    );
    assert!(changes(&fake).is_empty(), "{:?}", changes(&fake));
}

#[tokio::test(start_paused = true)]
async fn an_output_that_comes_back_is_there_again_without_a_restart() {
    let Setup { fake, levels, .. } = few_setup();
    let mut listing = two_cards();
    listing.sinks.retain(|sink| sink.name != "other");
    *fake.outputs.lock().unwrap() = Some(listing);
    assert_eq!(
        levels.choose("outputs", &outputs_spec(), 3).await,
        Err(LevelError::NotThere)
    );
    *fake.outputs.lock().unwrap() = Some(two_cards());
    levels.choose("outputs", &outputs_spec(), 3).await.unwrap();
    assert_eq!(changes(&fake), ["default other"]);
}

#[tokio::test(start_paused = true)]
async fn a_choice_made_elsewhere_shows_in_the_states() {
    let Setup { fake, levels, .. } = few_setup();
    let spec = outputs_spec();
    let state = levels
        .observe_few(&[("outputs".into(), spec.clone())])
        .await;
    assert_eq!(state[0].chosen, Some(1));
    // Chosen in the sound server's own mixer: the default is another output now. The outputs are
    // read again every two seconds, so the reading shows it within that time, not before.
    fake.outputs.lock().unwrap().as_mut().unwrap().default = Some("other".into());
    let state = levels
        .observe_few(&[("outputs".into(), spec.clone())])
        .await;
    assert_eq!(
        state[0].chosen,
        Some(1),
        "within two seconds, the last reading holds"
    );
    tokio::time::advance(LISTING_EVERY).await;
    let state = levels.observe_few(&[("outputs".into(), spec)]).await;
    assert_eq!(state[0].chosen, Some(3));
}

#[tokio::test(start_paused = true)]
async fn a_default_that_is_no_output_of_the_button_lights_nothing_and_an_unreadable_listing_claims_nothing()
 {
    let Setup { fake, levels, .. } = few_setup();
    let spec = outputs_spec();
    fake.outputs.lock().unwrap().as_mut().unwrap().default = Some("elsewhere".into());
    let state = levels
        .observe_few(&[("outputs".into(), spec.clone())])
        .await;
    assert_eq!(state[0].state, SwitchState::On as i32);
    assert_eq!(state[0].chosen, None);

    *fake.outputs.lock().unwrap() = None;
    tokio::time::advance(LISTING_EVERY).await;
    let state = levels.observe_few(&[("outputs".into(), spec)]).await;
    assert_eq!(state[0].state, SwitchState::Unknown as i32);
    assert_eq!(state[0].chosen, None);
    assert!(state[0].gone.is_empty());
}

#[tokio::test(start_paused = true)]
async fn an_output_that_is_not_there_is_listed_as_gone() {
    let Setup { levels, .. } = few_setup();
    let state = levels
        .observe_few(&[("outputs".into(), outputs_spec())])
        .await;
    // The headphones (output 2) are not available.
    assert_eq!(state[0].gone, [2]);
    assert_eq!(state[0].state, SwitchState::On as i32);
}

#[tokio::test(start_paused = true)]
async fn a_choice_out_of_range_or_for_a_button_that_is_not_one_of_a_few_is_refused() {
    let Setup {
        fake,
        levels,
        buttons,
    } = few_setup();
    for bad in [0u32, 4] {
        assert!(matches!(
            levels.choose("outputs", &outputs_spec(), bad).await,
            Err(LevelError::Invalid(_))
        ));
    }
    assert!(matches!(
        levels.choose("vol", &outputs_spec(), 1).await,
        Err(LevelError::Invalid(_))
    ));
    buttons.few.lock().unwrap().clear();
    assert!(matches!(
        levels.choose("outputs", &outputs_spec(), 1).await,
        Err(LevelError::Invalid(_))
    ));
    assert!(changes(&fake).is_empty(), "{:?}", changes(&fake));
}

#[tokio::test(start_paused = true)]
async fn the_states_are_dropped_when_nobody_looks_and_read_again_when_somebody_does() {
    let Setup { fake, levels, .. } = few_setup();
    let first = levels.watch();
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert!(
        first
            .states
            .borrow()
            .iter()
            .any(|state| state.macro_id == "outputs" && state.chosen == Some(1)),
        "a watched output shows its choice"
    );
    drop(first);

    // An hour passes with nobody looking, and the output is chosen elsewhere.
    fake.outputs.lock().unwrap().as_mut().unwrap().default = Some("other".into());
    tokio::time::sleep(Duration::from_secs(3600)).await;

    let again = levels.watch();
    assert!(
        again.states.borrow().is_empty(),
        "an hour-old reading is not shown as new"
    );
    tokio::time::sleep(Duration::from_millis(1500)).await;
    let shown = again.states.borrow().clone();
    let outputs = shown.iter().find(|state| state.macro_id == "outputs");
    assert_eq!(outputs.map(|state| state.chosen), Some(Some(3)));
}

#[tokio::test(start_paused = true)]
async fn offers_include_the_outputs_only_when_the_sound_server_lists_them() {
    let fake = Fake::new();
    *fake.outputs.lock().unwrap() = Some(two_cards());
    let offers = super::service::offers_now(fake.clone()).await;
    assert!(offers.few);
    *fake.outputs.lock().unwrap() = None;
    assert!(!super::service::offers_now(fake.clone()).await.few);
}

// ----- a control of the way's last page, before any button has it -----

#[tokio::test(start_paused = true)]
async fn a_control_being_made_is_read_and_set_before_any_button_has_it() {
    let Setup {
        fake,
        buttons,
        levels,
    } = setup();
    *fake.pc.lock().unwrap() = Some(0.2);
    let preview = "way-preview".to_string();
    levels.preview(Some((preview.clone(), wheel(LevelOf::Pc))));
    assert!(buttons.spec(&preview).is_none(), "nothing is stored");
    let watch = levels.watch();
    assert_eq!(
        levels.set(&preview, &wheel(LevelOf::Pc), 0.4).await,
        Ok(()),
        "a control that is being made turns the PC's level at once"
    );
    tokio::time::sleep(Duration::from_millis(1200)).await;
    let reading = watch
        .states
        .borrow()
        .iter()
        .find(|state| state.macro_id == preview)
        .cloned()
        .expect("the control being made is read");
    assert_eq!(reading.state(), SwitchState::On, "the PC's level is read");
    assert_eq!(reading.value, Some(0.2), "and it is the PC's level");
    levels.preview(None);
    tokio::time::sleep(Duration::from_millis(1200)).await;
    assert!(
        !watch
            .states
            .borrow()
            .iter()
            .any(|state| state.macro_id == preview),
        "when the way lets go of it, it is no longer read"
    );
}

/// Polls `done` for up to five seconds, in real time: the offers are asked on a thread of their own.
fn wait_until(mut done: impl FnMut() -> bool) -> bool {
    let started = std::time::Instant::now();
    while started.elapsed() < Duration::from_secs(5) {
        if done() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    false
}

#[test]
fn a_no_for_a_kind_is_asked_again_after_the_retry_time_until_it_works() {
    let fake = Fake::new();
    let levels = LevelService::new_retrying(
        fake.clone(),
        Buttons::with_defaults(),
        Duration::from_millis(50),
    );
    assert_eq!(levels.offers(), None, "not known yet: nothing is offered");
    assert!(wait_until(|| levels.offers().is_some()), "answered");
    assert!(!levels.offers().expect("answered").pc, "no reading: a no");
    *fake.pc.lock().unwrap() = Some(0.2);
    assert!(
        wait_until(|| levels.offers_again().is_some_and(|offers| offers.pc)),
        "a no is asked again, and this time it works"
    );
}

/// The same control given again and again, as a frame gives it, does not wake the
/// reader: the sound system is asked as often as it was before the frames came.
#[tokio::test(start_paused = true)]
async fn the_same_preview_given_again_and_again_does_not_read_the_pc_again() {
    let Setup { fake, levels, .. } = setup();
    *fake.pc.lock().unwrap() = Some(0.2);
    let _watch = levels.watch();
    tokio::time::sleep(Duration::from_millis(1500)).await;
    let before = fake.reads.load(Ordering::SeqCst);
    let control = Some(("way-preview".to_string(), wheel(LevelOf::Pc)));
    for _ in 0..200 {
        levels.preview(control.clone());
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    let during = fake.reads.load(Ordering::SeqCst) - before;
    assert!(
        during <= 3,
        "200 frames with the same control read the PC {during} times in one second"
    );
}

/// A control that changes is read at once, not on the next second.
#[tokio::test(start_paused = true)]
async fn a_changed_preview_is_read_at_once() {
    let Setup { fake, levels, .. } = setup();
    *fake.pc.lock().unwrap() = Some(0.2);
    let watch = levels.watch();
    levels.preview(Some(("way-preview".to_string(), wheel(LevelOf::Pc))));
    tokio::time::sleep(Duration::from_millis(1200)).await;
    levels.preview(Some(("way-preview".to_string(), wheel(LevelOf::Light))));
    tokio::time::sleep(Duration::from_millis(20)).await;
    let read = watch
        .states
        .borrow()
        .iter()
        .any(|state| state.macro_id == "way-preview");
    assert!(
        read,
        "the changed control is among the readings within 20 ms"
    );
}

/// What this PC has is asked once when it is first wanted; asking again after the
/// retry time happens only where the caller asks again (the way while it is open).
/// The sound system is counted: `offers` alone reads it no more after the first answer.
#[test]
fn offers_is_asked_once_and_only_asked_again_when_it_is_asked_again() {
    let fake = Fake::new();
    let levels = LevelService::new_retrying(
        fake.clone(),
        Buttons::with_defaults(),
        Duration::from_millis(50),
    );
    assert_eq!(levels.offers(), None, "not known yet");
    assert!(wait_until(|| levels.offers().is_some()), "answered");
    assert!(!levels.offers().expect("answered").pc, "no reading: a no");
    std::thread::sleep(Duration::from_millis(200));
    let reads_after_answer = fake.reads.load(Ordering::SeqCst);
    *fake.pc.lock().unwrap() = Some(0.2);
    for _ in 0..20 {
        levels.offers();
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(
        fake.reads.load(Ordering::SeqCst),
        reads_after_answer,
        "offers alone never asks the sound system again"
    );
    assert!(
        wait_until(|| levels.offers_again().is_some_and(|offers| offers.pc)),
        "asked again while the caller asks again"
    );
}

// ----- one of a few on the way's last page, before any button has it -----

/// The control of a button of one of a few being made, read and chosen like a stored one.
#[tokio::test(start_paused = true)]
async fn an_output_control_being_made_is_chosen_before_any_button_has_it_and_ends_with_the_sheet() {
    let Setup {
        fake,
        buttons,
        levels,
    } = few_setup();
    let preview = "way-preview".to_string();
    fake.outputs.lock().unwrap().as_mut().unwrap().sinks[0].ports[1].availability =
        Availability::Unknown;
    levels.preview_few(Some((preview.clone(), outputs_spec())));
    assert!(buttons.few_spec(&preview).is_none(), "nothing is stored");
    assert_eq!(
        levels.choose(&preview, &outputs_spec(), 2).await,
        Ok(()),
        "a control that is being made chooses its output at once"
    );
    assert_eq!(
        fake.calls()
            .iter()
            .filter(|call| call.starts_with("default "))
            .count(),
        1,
        "the default output is set once"
    );
    levels.preview_few(None);
    assert!(
        matches!(
            levels.choose(&preview, &outputs_spec(), 1).await,
            Err(LevelError::Invalid(_))
        ),
        "when the way lets go of it, it no longer chooses"
    );
}

/// What a control being made shows is read like a stored one's, so that the choice shows on it.
#[tokio::test(start_paused = true)]
async fn the_output_being_made_is_read_as_chosen_and_its_missing_outputs_as_gone() {
    let Setup { fake, levels, .. } = few_setup();
    let preview = "way-preview".to_string();
    let spec = outputs_spec();
    levels.preview_few(Some((preview.clone(), spec.clone())));
    fake.outputs.lock().unwrap().as_mut().unwrap().default = Some("other".into());
    let state = levels.observe_few(&[(preview.clone(), spec.clone())]).await;
    assert_eq!(state[0].chosen, Some(3), "the default is the third output");
    assert_eq!(
        state[0].gone,
        vec![2],
        "the headphones port is not available"
    );
}

/// The sound server is asked for its outputs at most once every two seconds, however often the
/// window asks and however often a reading is taken: "Which ones" is drawn every frame.
#[tokio::test(start_paused = true)]
async fn the_outputs_are_asked_at_most_every_two_seconds_while_the_window_asks() {
    let fake = Fake::new();
    *fake.outputs.lock().unwrap() = Some(two_cards());
    let levels = LevelService::new(fake.clone(), Buttons::with_defaults());
    let asked = |fake: &Fake| fake.calls().iter().filter(|c| *c == "outputs").count();
    assert!(
        levels.outputs_listing().is_none(),
        "not known yet: nothing waits"
    );
    assert!(
        wait_until(|| asked(&fake) == 1),
        "the first listing is asked once"
    );
    for _ in 0..50 {
        let _ = levels.outputs_listing();
    }
    assert_eq!(
        asked(&fake),
        1,
        "frames in the same second ask nothing more"
    );
    tokio::time::advance(Duration::from_millis(1900)).await;
    let spec = outputs_spec();
    let _ = levels
        .observe_few(&[("outputs".into(), spec.clone())])
        .await;
    let _ = levels.outputs_listing();
    assert_eq!(
        asked(&fake),
        1,
        "a reading within two seconds uses the listing already read"
    );
    tokio::time::advance(Duration::from_millis(200)).await;
    let _ = levels.outputs_listing();
    assert!(
        wait_until(|| asked(&fake) == 2),
        "two seconds on, it is asked again"
    );
    let _ = levels.observe_few(&[("outputs".into(), spec)]).await;
    assert_eq!(
        asked(&fake),
        2,
        "the reading shares the listing and asks nothing more"
    );
}
