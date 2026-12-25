//! The window's link to this PC's levels: what the wheels, sliders and buttons
//! of one of a few show is read by the host's reader, and only while Your Decks
//! is on the screen; what a person turns or chooses goes to the PC on the host's
//! runtime, so that the drawing never waits for it. Each control sends at most
//! one change at a time (see `controls::Sender`).

use std::collections::HashMap;
use std::sync::mpsc::{Receiver, Sender as Channel, channel};
use std::time::Duration;

use deck_host::levels::outputs::Outputs;
use deck_host::levels::{LevelError, LevelService, LevelWatch, Offers};
use deck_host::macros::few::FewSpec;
use deck_host::macros::level::LevelSpec;
use deck_protocol::MacroState;
use eframe::egui::Context;
use tokio::runtime::Handle;

use super::controls::{self, Send, Sender};

/// The holder the window's turns have at the PC: a number no connection gets.
const WINDOW_OWNER: u64 = u64::MAX;
/// How long a change the PC did not make is said on its control.
const FAILURE_SECS: f64 = 3.0;
/// How often the window asks for a repaint while readings are watched: the reader
/// reads once a second.
const WATCHED_EVERY: Duration = Duration::from_millis(500);

/// What a control sets or chooses: a level's spec, or one of a few's outputs.
#[derive(Clone, Debug)]
pub enum Target {
    Level(LevelSpec),
    Few(FewSpec),
}

/// One change that the PC has answered.
struct Done {
    macro_id: String,
    result: Result<(), LevelError>,
    /// The control is one of a few, and the output it was asked to choose (if so).
    few: bool,
    choice: Option<u32>,
}

/// A change the PC did not make: when, what is said, and the output it was for.
#[derive(Clone, Copy, Debug)]
struct Failure {
    at: f64,
    words: &'static str,
    choice: Option<u32>,
}

/// The changes of one control: the target and the sender that keeps one at a time.
#[derive(Default)]
struct Lane {
    target: Option<Target>,
    sender: Sender,
}

#[derive(Default)]
pub struct Levels {
    service: Option<LevelService>,
    context: Option<Context>,
    watch: Option<LevelWatch>,
    /// The host's runtime, from the last frame the page was shown: the sends run on it.
    runtime: Option<Handle>,
    lanes: HashMap<String, Lane>,
    answers: Option<(Channel<Done>, Receiver<Done>)>,
    failures: HashMap<String, Failure>,
}

impl Levels {
    /// Takes the host's level service each frame it exists: when the host starts
    /// again, its service is the new one. Nothing is read before this.
    pub fn attach(&mut self, service: Option<LevelService>, context: &Context) {
        if service.is_some() {
            self.service = service;
        }
        self.context = Some(context.clone());
    }

    /// What this PC offers, as the service has it: None until the first answer.
    /// Asking is in the background; nothing waits for it. Not asked again.
    pub fn offers(&self) -> Option<Offers> {
        self.service.as_ref().and_then(LevelService::offers)
    }

    /// `offers`, and a kind that is not there is asked again while the way is open.
    pub fn offers_again(&self) -> Option<Offers> {
        self.service.as_ref().and_then(LevelService::offers_again)
    }

    /// The sound server's outputs as they were last read, asked at most every two seconds
    /// (None: not known yet, or not readable). Never waits for the sound server.
    pub fn outputs_listing(&self) -> Option<Outputs> {
        self.service
            .as_ref()
            .and_then(LevelService::outputs_listing)
    }

    /// The one of a few of the way's last page that no button has yet, while the page
    /// shows it (None when the page lets go of it). Read and chosen like a button.
    pub fn preview_few(&self, control: Option<(String, FewSpec)>) {
        if let Some(service) = self.service.as_ref() {
            service.preview_few(control);
        }
    }

    /// The control of the way's last page that no button has yet, while the page
    /// shows it (None when the page lets go of it). It is read and set like a button.
    pub fn preview(&self, control: Option<(String, LevelSpec)>) {
        if let Some(service) = self.service.as_ref() {
            service.preview(control);
        }
    }

    /// Whether the readings are being watched now.
    pub fn watching(&self) -> bool {
        self.watch.is_some()
    }

    /// Watches the readings while `shown` is true, and stops when it is not. The
    /// watch is only made on the host's runtime.
    pub fn hold(&mut self, shown: bool, runtime: Option<&Handle>) {
        if !shown {
            self.watch = None;
            return;
        }
        if let Some(runtime) = runtime
            && self.runtime.as_ref().map(Handle::id) != Some(runtime.id())
        {
            // A different runtime: the host started again. What was watched or sent
            // belongs to the runtime that has ended, so it is let go.
            self.watch = None;
            self.lanes.clear();
            self.runtime = Some(runtime.clone());
        }
        if self.watch.is_some() {
            return;
        }
        let (Some(service), Some(runtime)) = (self.service.as_ref(), self.runtime.as_ref()) else {
            return;
        };
        let _entered = runtime.enter();
        self.watch = Some(service.watch());
    }

    /// The reading of a control now, if one has come.
    pub fn reading(&self, macro_id: &str) -> Option<MacroState> {
        let watch = self.watch.as_ref()?;
        let states = watch.states.borrow();
        states
            .iter()
            .find(|state| state.macro_id == macro_id)
            .cloned()
    }

    /// Whether a change of this control is with the PC now.
    pub fn sending(&self, macro_id: &str) -> bool {
        self.lanes
            .get(macro_id)
            .is_some_and(|lane| lane.sender.sending())
    }

    /// Makes `what` happen on the PC for the control `macro_id`: now, or when the
    /// change before it is answered. Never waits for the PC.
    pub fn offer(&mut self, macro_id: &str, target: Target, what: Send) {
        // Without a host and its runtime nothing can be sent: the change is not taken,
        // so that the control does not wait for an answer that never comes.
        if self.service.is_none() || self.runtime.is_none() {
            return;
        }
        let lane = self.lanes.entry(macro_id.to_string()).or_default();
        lane.target = Some(target.clone());
        if let Some(now) = lane.sender.offer(what) {
            self.start(macro_id, target, now);
        }
    }

    /// Takes the answers the PC has given since the last frame. A change that the PC
    /// did not make is said on its control for three seconds; the newest change
    /// that waited goes next.
    pub fn poll(&mut self, now: f64) {
        let Some((_, answers)) = self.answers.as_ref() else {
            return;
        };
        let answers: Vec<Done> = answers.try_iter().collect();
        for done in answers {
            if let Err(error) = done.result {
                self.failures.insert(
                    done.macro_id.clone(),
                    Failure {
                        at: now,
                        words: controls::failure_words(&error, done.few),
                        choice: done.choice,
                    },
                );
            }
            let Some(lane) = self.lanes.get_mut(&done.macro_id) else {
                continue;
            };
            let next = lane.sender.answered();
            let target = lane.target.clone();
            if let (Some(next), Some(target)) = (next, target) {
                self.start(&done.macro_id, target, next);
            }
        }
    }

    /// The words said on a control for a change the PC did not make, while they last.
    pub fn failure(&self, macro_id: &str, now: f64) -> Option<&'static str> {
        self.failures
            .get(macro_id)
            .filter(|failure| now - failure.at < FAILURE_SECS)
            .map(|failure| failure.words)
    }

    /// The output of a one of a few the last failed change was for, while its words last.
    pub fn failed_choice(&self, macro_id: &str, now: f64) -> Option<u32> {
        self.failures
            .get(macro_id)
            .filter(|failure| now - failure.at < FAILURE_SECS)
            .and_then(|failure| failure.choice)
    }

    /// Asks the window to draw again soon while readings are watched, so that a
    /// reading that changed shows.
    pub fn repaint_soon(&self) {
        if self.watching()
            && let Some(context) = self.context.as_ref()
        {
            context.request_repaint_after(WATCHED_EVERY);
        }
    }

    /// Starts one change on the runtime. The task only waits for the PC and tells
    /// the window when it has answered; nothing here runs on the drawing thread.
    fn start(&mut self, macro_id: &str, target: Target, what: Send) {
        let (Some(service), Some(runtime)) = (self.service.clone(), self.runtime.clone()) else {
            return;
        };
        let answers = self.answers.get_or_insert_with(channel).0.clone();
        let context = self.context.clone();
        let id = macro_id.to_string();
        let few = matches!(target, Target::Few(_));
        let choice = match what {
            Send::Choice(choice) => Some(choice),
            _ => None,
        };
        runtime.spawn(async move {
            let result = match (target, what) {
                (Target::Level(spec), Send::Level(value)) => service.set(&id, &spec, value).await,
                (Target::Level(spec), Send::Steps(steps)) => {
                    service.turn(WINDOW_OWNER, &id, &spec, steps).await
                }
                (Target::Few(spec), Send::Choice(choice)) => {
                    service.choose(&id, &spec, choice).await
                }
                _ => Err(LevelError::Invalid("this control does not send that")),
            };
            let _ = answers.send(Done {
                macro_id: id,
                result,
                few,
                choice,
            });
            if let Some(context) = context {
                context.request_repaint();
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::time::Instant;

    use deck_host::input::{InputController, MockInputSink};
    use deck_host::levels::{LevelButtons, pretend_tools};
    use deck_host::macros::level::{LevelHow, LevelOf};
    use deck_host::media::{MediaService, MediaSettings, MockMediaBackend};

    use super::*;

    /// No buttons: the tests call the service directly, with its pretended tools.
    struct NoButtons;

    impl LevelButtons for NoButtons {
        fn all(&self) -> Vec<(String, LevelSpec)> {
            Vec::new()
        }
        fn spec(&self, _macro_id: &str) -> Option<LevelSpec> {
            None
        }
    }

    /// The pretended service, made inside the runtime because its parts start tasks.
    fn service(runtime: &Handle) -> LevelService {
        let _entered = runtime.enter();
        let input = InputController::new(Arc::new(MockInputSink::new()));
        let media =
            MediaService::start(Arc::new(MockMediaBackend::new()), MediaSettings::default());
        LevelService::new(pretend_tools(media, input), Arc::new(NoButtons))
    }

    fn pc_wheel() -> LevelSpec {
        LevelSpec {
            of: LevelOf::Pc,
            how: LevelHow::Wheel,
            command: String::new(),
            args: Vec::new(),
            right: Vec::new(),
            left: Vec::new(),
        }
    }

    fn levels_with(service: Option<LevelService>) -> Levels {
        let mut levels = Levels::default();
        let context = Context::default();
        levels.attach(service, &context);
        levels
    }

    #[test]
    fn nothing_is_watched_until_the_page_is_shown_and_it_stops_when_it_is_left() {
        let runtime = tokio::runtime::Runtime::new().expect("runtime");
        let mut levels = levels_with(Some(service(runtime.handle())));
        assert!(!levels.watching(), "not shown: nothing is read");
        levels.hold(true, Some(runtime.handle()));
        assert!(levels.watching(), "shown: the readings are watched");
        levels.hold(false, None);
        assert!(!levels.watching(), "left: the reader is let go");
    }

    #[test]
    fn without_a_host_or_a_runtime_nothing_is_watched_and_nothing_is_sent() {
        let mut levels = levels_with(None);
        levels.hold(true, None);
        assert!(!levels.watching());
        levels.offer("pc", Target::Level(pc_wheel()), Send::Level(0.5));
        assert!(!levels.sending("pc"), "no runtime: nothing is with the PC");
    }

    #[test]
    fn a_change_goes_to_the_pc_on_the_runtime_and_the_window_is_free_at_once() {
        let runtime = tokio::runtime::Runtime::new().expect("runtime");
        let mut levels = levels_with(Some(service(runtime.handle())));
        levels.hold(true, Some(runtime.handle()));
        levels.offer("pc", Target::Level(pc_wheel()), Send::Level(0.4));
        assert!(levels.sending("pc"), "it is on its way");
        let started = Instant::now();
        while levels.sending("pc") && started.elapsed() < Duration::from_secs(10) {
            std::thread::sleep(Duration::from_millis(5));
            levels.poll(0.0);
        }
        assert!(!levels.sending("pc"), "the PC answered");
        assert_eq!(levels.failure("pc", 0.0), None, "the pretended PC took it");
    }

    #[test]
    fn a_change_is_queued_on_the_runtime_and_the_drawing_does_not_wait_for_it() {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .enable_all()
            .build()
            .expect("runtime");
        let mut levels = levels_with(Some(service(runtime.handle())));
        levels.hold(true, Some(runtime.handle()));
        // The only worker is busy for two seconds: a change must still be taken at once.
        runtime.spawn(async { std::thread::sleep(Duration::from_secs(2)) });
        std::thread::sleep(Duration::from_millis(20));
        let started = Instant::now();
        levels.offer("pc", Target::Level(pc_wheel()), Send::Level(0.4));
        levels.poll(0.0);
        assert!(
            started.elapsed() < Duration::from_millis(500),
            "the drawing waited: {:?}",
            started.elapsed()
        );
        assert!(levels.sending("pc"), "it is on its way to the PC");
    }

    #[test]
    fn when_the_host_starts_again_its_readings_are_watched_again_and_the_old_changes_are_let_go() {
        let first = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .enable_all()
            .build()
            .expect("runtime");
        let second = tokio::runtime::Runtime::new().expect("runtime");
        let mut levels = levels_with(Some(service(first.handle())));
        levels.hold(true, Some(first.handle()));
        // The only worker of the first runtime is busy, so the change stays with it.
        first.spawn(async { std::thread::sleep(Duration::from_millis(500)) });
        levels.offer("pc", Target::Level(pc_wheel()), Send::Level(0.2));
        assert!(levels.sending("pc"));
        levels.attach(Some(service(second.handle())), &Context::default());
        levels.hold(true, Some(second.handle()));
        assert!(levels.watching(), "watched on the new runtime");
        assert!(
            !levels.sending("pc"),
            "the change on the old runtime is let go"
        );
    }

    #[test]
    fn a_change_the_pc_refuses_is_said_on_its_control_for_three_seconds() {
        let runtime = tokio::runtime::Runtime::new().expect("runtime");
        let mut levels = levels_with(Some(service(runtime.handle())));
        levels.hold(true, Some(runtime.handle()));
        let mut keys = pc_wheel();
        keys.of = LevelOf::Keys;
        levels.offer("keys", Target::Level(keys), Send::Level(0.5));
        let started = Instant::now();
        while levels.sending("keys") && started.elapsed() < Duration::from_secs(10) {
            std::thread::sleep(Duration::from_millis(5));
            levels.poll(10.0);
        }
        assert_eq!(levels.failure("keys", 10.5), Some("Went wrong"));
        assert_eq!(
            levels.failure("keys", 13.5),
            None,
            "gone after three seconds"
        );
    }

    #[test]
    fn a_wheel_turned_again_while_its_change_is_with_the_pc_sends_the_newest_after_it() {
        let runtime = tokio::runtime::Runtime::new().expect("runtime");
        let mut levels = levels_with(Some(service(runtime.handle())));
        levels.hold(true, Some(runtime.handle()));
        levels.offer("pc", Target::Level(pc_wheel()), Send::Level(0.1));
        levels.offer("pc", Target::Level(pc_wheel()), Send::Level(0.2));
        levels.offer("pc", Target::Level(pc_wheel()), Send::Level(0.3));
        let started = Instant::now();
        while levels.sending("pc") && started.elapsed() < Duration::from_secs(10) {
            std::thread::sleep(Duration::from_millis(5));
            levels.poll(0.0);
        }
        assert!(!levels.sending("pc"), "the last one was answered too");
    }
}
