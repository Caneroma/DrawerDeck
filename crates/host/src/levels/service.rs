//! The level service. A level set by a person goes to one lane per target (the
//! PC's sound, the microphone, the brightness, one program's sounds): the newest
//! value wins, and the last value always arrives. Every sound and brightness
//! tool call takes one gate, so they run one at a time. Key presses take no gate:
//! their own queue orders them. The levels are read by one reader, and only while
//! somebody watches (see `LevelWatch`).

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use deck_protocol::{MacroState, Modifier, SwitchState};
use tokio::runtime::Handle;
use tokio::sync::{Mutex as AsyncMutex, Notify, oneshot, watch};
use tokio::time::Instant;

use super::buttons::LevelButtons;
use super::few::{few_reading, output_there};
use super::keys::Turns;
use super::outputs::Outputs;
use super::tools::{LevelTools, Stream};
use crate::macros::actions::chord_from_keys;
use crate::macros::few::FewSpec;
use crate::macros::level::{LevelOf, LevelSpec};
use crate::watchers::{WatcherCount, WatcherGuard, new_watcher_count};

/// The dimmest the screen is set: nobody is left in the dark.
pub const LIGHT_FLOOR: f64 = 0.05;
/// How often the levels are read while somebody watches them.
const READ_EVERY: Duration = Duration::from_secs(1);
/// A stream whose level is this far from the one a person set was changed elsewhere.
const MOVED_BY: f64 = 0.01;
/// How long a "no" of what this PC offers waits before it is asked again.
pub const RETRY: Duration = Duration::from_secs(10);
/// The least time between two askings of the sound server's outputs: the window asks every
/// frame of the page that lists them, and the answer is kept between the askings.
pub const LISTING_EVERY: Duration = Duration::from_secs(2);

/// Why a level change did not happen. Words are for the person; nothing is logged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LevelError {
    /// The request itself is wrong: a value that is not a number, or a button of another kind.
    Invalid(&'static str),
    /// The program makes no sound now: nothing was changed.
    NotPlaying,
    /// The PC refused, or could not be asked.
    Failed,
    /// The button is not allowed yet (a deck added from a file): nothing was set.
    NotAllowed,
    /// The output a person chose is not there now (not listed, or its port is not available).
    NotThere,
}

/// What this PC can offer. Each control is offered only when its own reading works now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Offers {
    pub pc: bool,
    pub mic: bool,
    pub program: bool,
    pub light: bool,
    pub keys: bool,
    /// The sound server lists its outputs, so a button of one of a few can choose one.
    pub few: bool,
}

type Answer = Result<(), LevelError>;

#[derive(Clone)]
pub struct LevelService {
    inner: Arc<Inner>,
}

struct Inner {
    tools: Arc<dyn LevelTools>,
    buttons: Arc<dyn LevelButtons>,
    /// Held for each sound and brightness tool call: they run one at a time.
    gate: AsyncMutex<()>,
    /// One lane per target, and one for the default output that every button of one of a few shares.
    lanes: Mutex<HashMap<String, Lane>>,
    turns: Mutex<HashMap<String, KeyLane>>,
    /// The level a person set for each program's sound, kept while the streams
    /// still carry it.
    wanted: Mutex<HashMap<String, f64>>,
    /// The streams of each program that have the wanted level.
    applied: Mutex<HashMap<String, HashSet<u64>>>,
    /// The readings published to the watchers.
    readings: watch::Sender<Vec<MacroState>>,
    /// The number of watchers; the reader runs while it is above zero.
    watchers: WatcherCount,
    /// Whether the reader is running; checked and changed together with `watchers`.
    reader: Mutex<bool>,
    /// Wakes the reader: after a set, and when the last watcher goes.
    nudge: Notify,
    /// The runtime the service was made on, which the host keeps while it runs.
    home: Option<Handle>,
    offered: Mutex<Option<Offers>>,
    /// When the offers were last asked, and whether a probe is going now.
    offered_at: Mutex<Option<std::time::Instant>>,
    probing: AtomicBool,
    /// How long a "no" waits before it is asked again.
    retry: Duration,
    /// The control of the way's last page that no button has yet: read and set like a button.
    preview: Mutex<Option<(String, LevelSpec)>>,
    /// The one of a few of the way's last page that no button has yet: read and chosen like a button.
    preview_few: Mutex<Option<(String, FewSpec)>>,
    /// The sound server's outputs as last read, and when they were asked.
    listing: Mutex<Listing>,
    listing_probing: AtomicBool,
}

/// The outputs as the sound server last gave them (None: they could not be read), and
/// when they were asked for. Every reader of the outputs takes them from here while they
/// are fresh, so the sound server is asked at most once in `LISTING_EVERY`.
#[derive(Default)]
struct Listing {
    asked: Option<Instant>,
    outputs: Option<Outputs>,
}

#[derive(Default)]
struct Lane {
    pending: Option<Pending>,
    running: bool,
}

/// The newest request for a lane, and every request waiting for an answer to it.
struct Pending {
    ask: Ask,
    waiters: Vec<oneshot::Sender<Answer>>,
}

/// What a lane is asked to do: set a level, or make one output of a button of one
/// of a few the default.
enum Ask {
    Level { spec: LevelSpec, value: f64 },
    Choice { spec: FewSpec, index: usize },
}

/// The lane of the default output: one for all the buttons of one of a few.
const OUTPUT_LANE: &str = "output";

struct KeyLane {
    turns: Turns,
    /// What the button sets when it was turned.
    spec: LevelSpec,
    /// The connection that turned it last.
    owner: Option<u64>,
}

/// One watcher of the levels: the states as the reader publishes them, for as
/// long as this is held. The last one going stops the reader.
pub struct LevelWatch {
    inner: Arc<Inner>,
    guard: Option<WatcherGuard>,
    pub states: watch::Receiver<Vec<MacroState>>,
}

impl Drop for LevelWatch {
    fn drop(&mut self) {
        // The count goes down first, so that the reader sees that nobody is left.
        self.guard.take();
        self.inner.nudge.notify_one();
    }
}

/// What one reading of a program's sound found.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Reading {
    Value(f64),
    /// The program plays nothing now: there is nothing to turn.
    NotPlaying,
    Unknown,
}

impl LevelService {
    pub fn new(tools: Arc<dyn LevelTools>, buttons: Arc<dyn LevelButtons>) -> Self {
        let (readings, _) = watch::channel(Vec::new());
        Self {
            inner: Arc::new(Inner {
                tools,
                buttons,
                gate: AsyncMutex::new(()),
                lanes: Mutex::new(HashMap::new()),
                turns: Mutex::new(HashMap::new()),
                wanted: Mutex::new(HashMap::new()),
                applied: Mutex::new(HashMap::new()),
                readings,
                watchers: new_watcher_count(),
                reader: Mutex::new(false),
                nudge: Notify::new(),
                home: Handle::try_current().ok(),
                offered: Mutex::new(None),
                offered_at: Mutex::new(None),
                probing: AtomicBool::new(false),
                retry: RETRY,
                preview: Mutex::new(None),
                preview_few: Mutex::new(None),
                listing: Mutex::new(Listing::default()),
                listing_probing: AtomicBool::new(false),
            }),
        }
    }

    /// `new`, asking again after `retry` (the tests do not wait ten seconds).
    #[cfg(test)]
    pub fn new_retrying(
        tools: Arc<dyn LevelTools>,
        buttons: Arc<dyn LevelButtons>,
        retry: Duration,
    ) -> Self {
        let mut service = Self::new(tools, buttons);
        Arc::get_mut(&mut service.inner)
            .expect("a new service has one owner")
            .retry = retry;
        service
    }

    /// The control of the way's last page, while the way shows it and no button
    /// has it yet: it is read and set like a button. None when the way lets go of it.
    /// Given again and again while nothing changes (every frame of the page does),
    /// it wakes nothing: the reader is woken only by a control that is new.
    pub fn preview(&self, control: Option<(String, LevelSpec)>) {
        {
            let mut current = lock(&self.inner.preview);
            if *current == control {
                return;
            }
            *current = control;
        }
        self.inner.nudge.notify_one();
    }

    /// The one of a few of the way's last page while the way shows it and no button has it
    /// yet: its outputs are read and chosen like a stored button's. None when the way lets go.
    pub fn preview_few(&self, control: Option<(String, FewSpec)>) {
        {
            let mut current = lock(&self.inner.preview_few);
            if *current == control {
                return;
            }
            *current = control;
        }
        self.inner.nudge.notify_one();
    }

    /// Sets a wheel or slider of `spec` to `value`. A value that is not finite is
    /// refused; any other is clamped to 0..1 (brightness: never under 5 %). Returns
    /// when the value that replaced this one, or this one, has been applied.
    pub async fn set(&self, macro_id: &str, spec: &LevelSpec, value: f64) -> Answer {
        if !self.inner.buttons.allowed(macro_id) {
            return Err(LevelError::NotAllowed);
        }
        if spec.of == LevelOf::Keys {
            return Err(LevelError::Invalid("keys are turned, not set"));
        }
        let value = level_value(spec.of, value)?;
        let waiting = self.enqueue(
            lane_key(spec),
            Ask::Level {
                spec: spec.clone(),
                value,
            },
        );
        let outcome = waiting.await.unwrap_or(Err(LevelError::Failed));
        // The states are read at once, so that the change shows without a second's wait.
        self.inner.nudge.notify_one();
        outcome
    }

    /// Makes output number `choice` (1 to the number of outputs) of a button of
    /// one of a few the PC's default output, and its port where it has one. The
    /// newest choice wins, across every such button. Nothing is moved or muted.
    pub async fn choose(&self, macro_id: &str, spec: &FewSpec, choice: u32) -> Answer {
        if !self.inner.buttons.allowed(macro_id) {
            return Err(LevelError::NotAllowed);
        }
        let count = spec.outputs.len();
        let index = match usize::try_from(choice) {
            Ok(number) if (1..=count).contains(&number) => number - 1,
            _ => return Err(LevelError::Invalid("not one of this button's outputs")),
        };
        let stored = self.inner.buttons.few_spec(macro_id);
        let previewed = lock(&self.inner.preview_few)
            .as_ref()
            .is_some_and(|(id, shown)| id == macro_id && shown == spec);
        if stored.as_ref() != Some(spec) && !previewed {
            return Err(LevelError::Invalid("this button is not one of a few now"));
        }
        let waiting = self.enqueue(
            OUTPUT_LANE.to_string(),
            Ask::Choice {
                spec: spec.clone(),
                index,
            },
        );
        let outcome = waiting.await.unwrap_or(Err(LevelError::Failed));
        self.inner.nudge.notify_one();
        outcome
    }

    /// Queues `ask` on the lane `key`, replacing a request not yet started (its
    /// waiters are answered with the next one), and starts the lane when it is idle.
    fn enqueue(&self, key: String, ask: Ask) -> oneshot::Receiver<Answer> {
        let (answer, waiting) = oneshot::channel();
        let start = {
            let mut lanes = lock(&self.inner.lanes);
            let lane = lanes.entry(key.clone()).or_default();
            let mut waiters = lane
                .pending
                .take()
                .map(|pending| pending.waiters)
                .unwrap_or_default();
            waiters.push(answer);
            lane.pending = Some(Pending { ask, waiters });
            !std::mem::replace(&mut lane.running, true)
        };
        if start {
            tokio::spawn(run_lane(Arc::clone(&self.inner), key));
        }
        waiting
    }

    /// Presses the keys of a blind wheel for `steps` steps: right when positive,
    /// left when negative, at most 20 of them. Answers at once; the presses follow
    /// at 40 a second. The steps still waiting are dropped when no request comes
    /// for 300 ms, when the connection `owner` ends, or when the button is changed
    /// or deleted.
    pub async fn turn(&self, owner: u64, macro_id: &str, spec: &LevelSpec, steps: i32) -> Answer {
        if !self.inner.buttons.allowed(macro_id) {
            return Err(LevelError::NotAllowed);
        }
        if spec.of != LevelOf::Keys {
            return Err(LevelError::Invalid("only a wheel of keys is turned"));
        }
        if !self.inner.tools.keys_available() {
            return Err(LevelError::Failed);
        }
        if self.inner.buttons.spec(macro_id).as_ref() != Some(spec) {
            return Err(LevelError::Invalid(
                "this button is not a wheel of keys now",
            ));
        }
        let now = Instant::now();
        let start = {
            let mut lanes = lock(&self.inner.turns);
            let lane = lanes
                .entry(macro_id.to_string())
                .or_insert_with(|| KeyLane {
                    turns: Turns::default(),
                    spec: spec.clone(),
                    owner: None,
                });
            lane.spec = spec.clone();
            lane.owner = Some(owner);
            lane.turns.request(steps, now);
            !std::mem::replace(&mut lane.turns.running, true)
        };
        if start {
            tokio::spawn(run_keys(Arc::clone(&self.inner), macro_id.to_string()));
        }
        Ok(())
    }

    /// The connection `owner` has ended: the key presses it turned that still wait are dropped.
    pub fn connection_ended(&self, owner: u64) {
        for lane in lock(&self.inner.turns).values_mut() {
            if lane.owner == Some(owner) {
                lane.turns.pending = 0;
            }
        }
    }

    /// Watches the levels. The reader runs while any watch is held, reads every
    /// level button once a second and right after a set, and publishes the states.
    pub fn watch(&self) -> LevelWatch {
        let guard = WatcherGuard::acquire(&self.inner.watchers);
        {
            let mut running = lock(&self.inner.reader);
            if !*running {
                *running = true;
                // A reading kept from before nobody looked is not shown as new.
                self.inner.readings.send_replace(Vec::new());
                tokio::spawn(run_reader(Arc::clone(&self.inner)));
            }
        }
        LevelWatch {
            inner: Arc::clone(&self.inner),
            guard: Some(guard),
            states: self.inner.readings.subscribe(),
        }
    }

    /// The states of the buttons of one of a few as they are now: the output
    /// chosen (when it is one of them), and the outputs that are not there. A
    /// listing that cannot be read says nothing; a default that is not known is
    /// not a choice either.
    pub async fn observe_few(&self, buttons: &[(String, FewSpec)]) -> Vec<MacroState> {
        if buttons.is_empty() {
            return Vec::new();
        }
        let outputs = self.listing_now().await;
        buttons
            .iter()
            .map(|(macro_id, spec)| {
                let (state, chosen, gone) = match outputs.as_ref() {
                    None => (SwitchState::Unknown, None, Vec::new()),
                    Some(outputs) => {
                        let reading = few_reading(spec, outputs);
                        let state = if reading.default_known {
                            SwitchState::On
                        } else {
                            SwitchState::Unknown
                        };
                        (state, reading.chosen, reading.gone)
                    }
                };
                MacroState {
                    macro_id: macro_id.clone(),
                    state: state as i32,
                    since_ms: 0,
                    closed_at_ms: 0,
                    opening: false,
                    value: None,
                    chosen,
                    gone,
                    closed_by_link: false,
                    info: None,
                }
            })
            .collect()
    }

    /// The states of the level buttons as they are now. A program's streams that
    /// appeared since a set get the set level. Nothing is claimed that cannot be
    /// read: a state without a number says why there is none.
    pub async fn observe(&self, levels: &[(String, LevelSpec)]) -> Vec<MacroState> {
        let mut states = Vec::with_capacity(levels.len());
        for (macro_id, spec) in levels {
            let (state, value) = match spec.of {
                // Keys have no number a device can show: a wheel of keys is on.
                LevelOf::Keys => (SwitchState::On, None),
                LevelOf::Program => match self.observe_program(spec).await {
                    Reading::Value(value) => (SwitchState::On, Some(value)),
                    Reading::NotPlaying => (SwitchState::Off, None),
                    Reading::Unknown => (SwitchState::Unknown, None),
                },
                of => match self.read(of).await {
                    Some(value) => (SwitchState::On, Some(sane(value))),
                    None => (SwitchState::Unknown, None),
                },
            };
            states.push(MacroState {
                macro_id: macro_id.clone(),
                state: state as i32,
                since_ms: 0,
                closed_at_ms: 0,
                opening: false,
                value,
                chosen: None,
                gone: Vec::new(),
                closed_by_link: false,
                info: None,
            });
        }
        states
    }

    /// What this PC offers, as far as it was asked: None until the first probe
    /// finishes. The first call starts the probe in the background and returns at
    /// once. Later calls only read the answer: they do not ask the sound system again.
    pub fn offers(&self) -> Option<Offers> {
        self.offers_asked(false)
    }

    /// `offers`, and a kind that is not there is asked again after `RETRY`, as a
    /// `way/reach.rs` answer is. Only the caller that asks again does this (the way
    /// while it is open); the answer that is there is kept until then.
    pub fn offers_again(&self) -> Option<Offers> {
        self.offers_asked(true)
    }

    fn offers_asked(&self, again: bool) -> Option<Offers> {
        let current = *lock(&self.inner.offered);
        let asked = *lock(&self.inner.offered_at);
        let now = std::time::Instant::now();
        let due = match (current, asked) {
            (None, _) => true,
            (Some(offers), Some(at)) => {
                let missing = !(offers.pc && offers.mic && offers.program && offers.light);
                again && missing && now.saturating_duration_since(at) >= self.inner.retry
            }
            (Some(_), None) => false,
        };
        if due && !self.inner.probing.swap(true, Ordering::SeqCst) {
            match &self.inner.home {
                // On the host's runtime: what a tool makes while it is asked, such
                // as a connection to a bus, is kept and must not end with the asking.
                Some(home) => {
                    let service = self.clone();
                    home.spawn(async move {
                        let offers = service.probe().await;
                        service.answered(offers);
                    });
                }
                None => self.probe_on_a_thread(),
            }
        }
        *lock(&self.inner.offered)
    }

    /// Asks the PC on a thread of its own, for a service that was made on no runtime.
    fn probe_on_a_thread(&self) {
        let service = self.clone();
        let spawned = std::thread::Builder::new()
            .name("deck-levels-offers".into())
            .spawn(move || {
                let offers = match tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                {
                    Ok(runtime) => runtime.block_on(service.probe()),
                    Err(_) => Offers::default(),
                };
                service.answered(offers);
            });
        if spawned.is_err() {
            self.answered(Offers::default());
        }
    }

    fn answered(&self, offers: Offers) {
        *lock(&self.inner.offered) = Some(offers);
        *lock(&self.inner.offered_at) = Some(std::time::Instant::now());
        self.inner.probing.store(false, Ordering::SeqCst);
    }

    /// The sound server's outputs as it last said them: None until the first answer,
    /// and None while they cannot be read. The first call starts the asking in the
    /// background and returns at once; the outputs are asked again at most every
    /// `LISTING_EVERY`, whatever the number of calls in between.
    pub fn outputs_listing(&self) -> Option<Outputs> {
        let now = Instant::now();
        let (current, due) = {
            let listing = lock(&self.inner.listing);
            let due = listing
                .asked
                .is_none_or(|at| now.saturating_duration_since(at) >= LISTING_EVERY);
            (listing.outputs.clone(), due)
        };
        if due && !self.inner.listing_probing.swap(true, Ordering::SeqCst) {
            lock(&self.inner.listing).asked = Some(now);
            let service = self.clone();
            let spawned = std::thread::Builder::new()
                .name("deck-levels-outputs".into())
                .spawn(move || {
                    let outputs = match tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()
                    {
                        Ok(runtime) => runtime.block_on(async {
                            let _gate = service.inner.gate.lock().await;
                            service.inner.tools.outputs().await
                        }),
                        Err(_) => None,
                    };
                    lock(&service.inner.listing).outputs = outputs;
                    service.inner.listing_probing.store(false, Ordering::SeqCst);
                });
            if spawned.is_err() {
                self.inner.listing_probing.store(false, Ordering::SeqCst);
            }
        }
        current
    }

    /// The outputs for a reading: the ones read less than `LISTING_EVERY` ago, else asked now.
    async fn listing_now(&self) -> Option<Outputs> {
        {
            let listing = lock(&self.inner.listing);
            if let Some(at) = listing.asked
                && Instant::now().saturating_duration_since(at) < LISTING_EVERY
            {
                return listing.outputs.clone();
            }
        }
        let outputs = {
            let _gate = self.inner.gate.lock().await;
            self.inner.tools.outputs().await
        };
        let mut listing = lock(&self.inner.listing);
        listing.asked = Some(Instant::now());
        listing.outputs.clone_from(&outputs);
        outputs
    }

    /// Asks each control for itself, one tool call at a time.
    async fn probe(&self) -> Offers {
        // The outputs come from the shared listing, so that they are asked no more often than it allows.
        let few = self.listing_now().await.is_some();
        let tools = &self.inner.tools;
        let _gate = self.inner.gate.lock().await;
        Offers {
            pc: tools.pc().await.is_some(),
            mic: tools.mic().await.is_some(),
            light: tools.light().await.is_some(),
            program: tools.streams("", &[]).await.is_some(),
            keys: tools.keys_available(),
            few,
        }
    }

    async fn read(&self, of: LevelOf) -> Option<f64> {
        let _gate = self.inner.gate.lock().await;
        match of {
            LevelOf::Pc => self.inner.tools.pc().await,
            LevelOf::Mic => self.inner.tools.mic().await,
            LevelOf::Light => self.inner.tools.light().await,
            LevelOf::Program | LevelOf::Keys => None,
        }
    }

    async fn observe_program(&self, spec: &LevelSpec) -> Reading {
        let key = lane_key(spec);
        let _gate = self.inner.gate.lock().await;
        let Some(streams) = self.inner.tools.streams(&spec.command, &spec.args).await else {
            return Reading::Unknown;
        };
        // A stream number the sound server has let go of is no longer ours.
        lock(&self.inner.applied)
            .entry(key.clone())
            .or_default()
            .retain(|id| streams.iter().any(|stream| stream.id == *id));
        if streams.is_empty() {
            return Reading::NotPlaying;
        }
        // A stream that has the person's level but is now at another one was
        // turned elsewhere: that level is forgotten and nothing is put back.
        // The lock is let go before the block: the block takes it again.
        let wanted_now = lock(&self.inner.wanted).get(&key).copied();
        if let Some(level) = wanted_now {
            let ours = lock(&self.inner.applied)
                .get(&key)
                .cloned()
                .unwrap_or_default();
            let moved = streams.iter().any(|stream| {
                ours.contains(&stream.id)
                    && stream
                        .volume
                        .is_some_and(|volume| (volume - level).abs() > MOVED_BY)
            });
            if moved {
                lock(&self.inner.wanted).remove(&key);
                lock(&self.inner.applied).remove(&key);
            }
        }
        let wanted = lock(&self.inner.wanted).get(&key).copied();
        let mut volumes: Vec<f64> = Vec::new();
        for stream in &streams {
            let done = lock(&self.inner.applied)
                .get(&key)
                .is_some_and(|ids| ids.contains(&stream.id));
            match wanted {
                Some(level) if !done => {
                    if self.inner.tools.set_stream(stream.id, level).await {
                        lock(&self.inner.applied)
                            .entry(key.clone())
                            .or_default()
                            .insert(stream.id);
                        volumes.push(level);
                    }
                }
                _ => volumes.extend(stream.volume),
            }
        }
        match mean(&volumes) {
            Some(value) => Reading::Value(value),
            None => Reading::Unknown,
        }
    }

    /// Makes the output of `index` the default and its port the active one. An
    /// output that is not there is refused, and nothing is set then.
    async fn apply_choice(&self, spec: &FewSpec, index: usize) -> Answer {
        let tools = &self.inner.tools;
        let _gate = self.inner.gate.lock().await;
        let output = spec
            .outputs
            .get(index)
            .ok_or(LevelError::Invalid("not one of this button's outputs"))?;
        let outputs: Outputs = tools.outputs().await.ok_or(LevelError::Failed)?;
        if !output_there(output, &outputs) {
            return Err(LevelError::NotThere);
        }
        // The outputs are read again at the next reading: the choice shows at once.
        lock(&self.inner.listing).asked = None;
        if !tools.set_default_output(&output.name).await {
            return Err(LevelError::Failed);
        }
        if let Some(port) = &output.port
            && !tools.set_output_port(&output.name, port).await
        {
            return Err(LevelError::Failed);
        }
        Ok(())
    }

    async fn apply(&self, key: &str, spec: &LevelSpec, value: f64) -> Answer {
        let tools = &self.inner.tools;
        let _gate = self.inner.gate.lock().await;
        let done = match spec.of {
            LevelOf::Pc => tools.set_pc(value).await,
            LevelOf::Mic => tools.set_mic(value).await,
            LevelOf::Light => tools.set_light(value).await,
            LevelOf::Program => {
                let streams: Vec<Stream> = tools
                    .streams(&spec.command, &spec.args)
                    .await
                    .ok_or(LevelError::Failed)?;
                if streams.is_empty() {
                    return Err(LevelError::NotPlaying);
                }
                lock(&self.inner.wanted).insert(key.to_string(), value);
                let mut all = true;
                for stream in streams {
                    if tools.set_stream(stream.id, value).await {
                        lock(&self.inner.applied)
                            .entry(key.to_string())
                            .or_default()
                            .insert(stream.id);
                    } else {
                        all = false;
                    }
                }
                all
            }
            LevelOf::Keys => return Err(LevelError::Invalid("keys are turned, not set")),
        };
        if done {
            Ok(())
        } else {
            Err(LevelError::Failed)
        }
    }
}

/// What this PC offers, asked once now, for a service made for the probe alone.
pub async fn offers_now(tools: Arc<dyn LevelTools>) -> Offers {
    struct NoButtons;
    impl LevelButtons for NoButtons {
        fn all(&self) -> Vec<(String, LevelSpec)> {
            Vec::new()
        }
        fn spec(&self, _macro_id: &str) -> Option<LevelSpec> {
            None
        }
    }
    LevelService::new(tools, Arc::new(NoButtons)).probe().await
}

/// The reader: runs while somebody watches, and stops when nobody does.
async fn run_reader(inner: Arc<Inner>) {
    let service = LevelService { inner };
    loop {
        {
            let mut running = lock(&service.inner.reader);
            if *service.inner.watchers.borrow() == 0 {
                *running = false;
                // Nobody looks now: the last reading is dropped, not shown later as new.
                service.inner.readings.send_replace(Vec::new());
                return;
            }
        }
        let mut buttons = service.inner.buttons.all();
        if let Some(preview) = lock(&service.inner.preview).clone() {
            buttons.push(preview);
        }
        let mut states = service.observe(&buttons).await;
        // The buttons of one of a few are read by this same reader, the one being made too.
        let mut few = service.inner.buttons.few();
        if let Some(preview) = lock(&service.inner.preview_few).clone() {
            few.push(preview);
        }
        states.extend(service.observe_few(&few).await);
        service.inner.readings.send_if_modified(|current| {
            if *current == states {
                false
            } else {
                *current = states;
                true
            }
        });
        tokio::select! {
            () = tokio::time::sleep(READ_EVERY) => {}
            () = service.inner.nudge.notified() => {}
        }
    }
}

/// Runs the lane until nothing is pending: each round applies the newest value
/// and answers everyone who asked for a value up to then.
async fn run_lane(inner: Arc<Inner>, key: String) {
    let service = LevelService { inner };
    loop {
        let next = {
            let mut lanes = lock(&service.inner.lanes);
            let Some(lane) = lanes.get_mut(&key) else {
                return;
            };
            match lane.pending.take() {
                Some(pending) => pending,
                None => {
                    lane.running = false;
                    return;
                }
            }
        };
        let answer = match next.ask {
            Ask::Level { spec, value } => service.apply(&key, &spec, value).await,
            Ask::Choice { spec, index } => service.apply_choice(&spec, index).await,
        };
        for waiter in next.waiters {
            let _ = waiter.send(answer.clone());
        }
    }
}

/// Presses the chord of each step, in order, until no step waits. The queue is
/// dropped when the button is no longer the wheel that was turned. A press that
/// fails drops the steps still waiting. Presses take no gate.
async fn run_keys(inner: Arc<Inner>, macro_id: String) {
    loop {
        let slot = {
            let lanes = lock(&inner.turns);
            let Some(lane) = lanes.get(&macro_id) else {
                return;
            };
            lane.turns.next_press_at(Instant::now())
        };
        tokio::time::sleep_until(slot).await;
        let step = {
            let mut lanes = lock(&inner.turns);
            let Some(lane) = lanes.get_mut(&macro_id) else {
                return;
            };
            let now = Instant::now();
            lane.turns.drop_if_lifted(now);
            if inner.buttons.spec(&macro_id).as_ref() != Some(&lane.spec) {
                lane.turns.pending = 0;
            }
            if lane.turns.pending == 0 {
                lane.turns.running = false;
                return;
            }
            let right = lane.turns.take_step(now);
            if right {
                lane.spec.right.clone()
            } else {
                lane.spec.left.clone()
            }
        };
        let Some((modifiers, key)) = chord_from_keys(&step).map(|(m, k)| (m, k.to_string())) else {
            lock(&inner.turns)
                .entry(macro_id.clone())
                .and_modify(|lane| {
                    lane.turns.pending = 0;
                    lane.turns.running = false;
                });
            return;
        };
        let pressed = press(&inner, &modifiers, &key).await;
        if !pressed {
            lock(&inner.turns)
                .entry(macro_id.clone())
                .and_modify(|lane| {
                    lane.turns.pending = 0;
                });
        }
    }
}

async fn press(inner: &Inner, modifiers: &[Modifier], key: &str) -> bool {
    inner.tools.press(modifiers, key).await
}

/// The value as a level is set: finite, 0 to 1, and never under the brightness floor.
fn level_value(of: LevelOf, value: f64) -> Result<f64, LevelError> {
    if !value.is_finite() {
        return Err(LevelError::Invalid("the level must be a number"));
    }
    let value = value.clamp(0.0, 1.0);
    Ok(match of {
        LevelOf::Light => value.max(LIGHT_FLOOR),
        _ => value,
    })
}

fn sane(value: f64) -> f64 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

fn mean(values: &[f64]) -> Option<f64> {
    let finite: Vec<f64> = values.iter().copied().filter(|v| v.is_finite()).collect();
    if finite.is_empty() {
        return None;
    }
    Some(finite.iter().sum::<f64>() / finite.len() as f64)
}

/// The lane a level's values are sent along: one for each target. Two buttons of
/// the same program share one lane, as they set the same streams.
fn lane_key(spec: &LevelSpec) -> String {
    match spec.of {
        LevelOf::Pc => "pc".to_string(),
        LevelOf::Mic => "mic".to_string(),
        LevelOf::Light => "light".to_string(),
        LevelOf::Keys => "keys".to_string(),
        LevelOf::Program => {
            let mut key = format!("program\u{1f}{}", spec.command);
            for arg in &spec.args {
                key.push('\u{1f}');
                key.push_str(arg);
            }
            key
        }
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
