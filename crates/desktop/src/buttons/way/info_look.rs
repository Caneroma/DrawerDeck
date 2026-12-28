//! The preview of the info tile page: the value the tile would show, asked from the
//! host while the page is open. The asks run on the host's runtime, never on the
//! drawing thread: a reply comes back in an inbox and is read in the next frame.
//! An old reply never replaces a newer choice: each ask has a number, and a change
//! of the choice or a new ask ends the one before. A script runs once the choice
//! has been still for a second, never while the person types, and at once by
//! "Try it". The value is asked again every ten seconds while the page is open.
//! Leaving the page (or the way closing) drops the host's preview, and dropping
//! the preview ends a script that runs. Tests give a pretend source, so no script
//! runs and nothing is read.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use deck_host::infos::service::{InfoPreview, InfoService};
use deck_host::macros::info::{InfoSpec, Shows};
use deck_protocol::InfoValue;
use eframe::egui;

/// While the page is open a value that is there is asked again this often, in seconds.
pub const REFRESH: f64 = 10.0;
/// A value that is not read yet is asked again this soon, in seconds.
pub const RETRY: f64 = 1.0;

/// Where the values come from.
pub enum Source {
    /// Nothing can be asked (the host has not started): the page shows the name and "One moment".
    Nothing,
    /// The host's preview, asked on its runtime; `ctx` wakes the window when a reply is in.
    Host {
        service: InfoService,
        runtime: tokio::runtime::Handle,
        ctx: egui::Context,
    },
    /// Tests: the value a spec gets, given at once.
    #[cfg(test)]
    Pretend(Answer),
}

type Inbox = Arc<Mutex<Vec<(u64, Option<InfoValue>)>>>;
/// What a pretend source answers for a spec.
#[cfg(test)]
pub type Answer = Box<dyn Fn(&InfoSpec) -> Option<InfoValue> + Send + Sync>;

/// The preview's state: what is asked, what is shown, and the asks in the air.
pub struct Looks {
    source: Source,
    /// Held while the page is open, when the source is the host's.
    preview: Option<Arc<InfoPreview>>,
    /// Counts the asks; a reply for any other number is dropped.
    number: u64,
    inbox: Inbox,
    task: Option<tokio::task::JoinHandle<()>>,
    /// The choice the page has now, and the one last asked for.
    want: Option<InfoSpec>,
    asked: Option<InfoSpec>,
    /// When the value was last asked for.
    asked_at: f64,
    /// "Try it" was pressed: the script runs at the next frame.
    try_now: bool,
    /// The value shown; none while it is not read yet.
    shown: Option<InfoValue>,
    /// The ask in hand has been answered (with a value or with "not read yet").
    answered: bool,
}

impl std::fmt::Debug for Looks {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Looks")
            .field("shown", &self.shown)
            .field("asked", &self.asked)
            .finish_non_exhaustive()
    }
}

impl Default for Looks {
    fn default() -> Self {
        Self::new(Source::Nothing)
    }
}

impl Drop for Looks {
    /// A running ask is aborted: dropping its handle alone would let it run on.
    fn drop(&mut self) {
        self.cancel();
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Looks {
    pub fn new(source: Source) -> Self {
        Self {
            source,
            preview: None,
            number: 0,
            inbox: Arc::new(Mutex::new(Vec::new())),
            task: None,
            want: None,
            asked: None,
            asked_at: 0.0,
            try_now: false,
            shown: None,
            answered: false,
        }
    }

    /// Takes the host's source once it is there; a source already in place is kept.
    pub fn attach(
        &mut self,
        service: Option<&InfoService>,
        runtime: Option<&tokio::runtime::Handle>,
        ctx: &egui::Context,
    ) {
        if matches!(self.source, Source::Host { .. }) {
            return;
        }
        if let (Some(service), Some(runtime)) = (service, runtime) {
            self.cancel();
            self.preview = None;
            self.source = Source::Host {
                service: service.clone(),
                runtime: runtime.clone(),
                ctx: ctx.clone(),
            };
        }
    }

    /// The value the tile shows now, none while it is not read yet.
    pub fn shown(&self) -> Option<&InfoValue> {
        self.shown.as_ref()
    }

    /// Whether nothing has been asked for the choice yet: a script then says "Press Try it".
    pub fn waiting_for_try(&self) -> bool {
        self.asked.is_none()
    }

    /// How long a value waits before it is asked again: ten seconds when there is one, else a second.
    fn interval(&self) -> f64 {
        if self.shown.is_some() { REFRESH } else { RETRY }
    }

    /// When the next look is due, in seconds from `now`; none when nothing is due by itself: a
    /// script (it runs only by Try it), and an ask still in the air (its reply wakes the window).
    pub fn next_look(&self, now: f64) -> Option<f64> {
        let script = self
            .want
            .as_ref()
            .is_some_and(|spec| spec.shows == Shows::Script);
        if script || !self.answered || self.asked.is_none() {
            return None;
        }
        Some((self.asked_at + self.interval() - now).max(0.0))
    }

    /// "Try it": a script runs at once, without waiting for the choice to be still.
    pub fn try_now(&mut self) {
        self.try_now = true;
    }

    /// Ends what is asked: the number moves on and a running ask is aborted.
    fn cancel(&mut self) {
        self.number += 1;
        self.answered = false;
        if let Some(task) = self.task.take() {
            task.abort();
        }
        lock(&self.inbox).clear();
    }

    /// Ends the preview: the page is left. Nothing is shown or asked after it, and the
    /// host's preview is dropped, so a script that runs ends.
    pub fn close(&mut self) {
        self.cancel();
        self.preview = None;
        self.want = None;
        self.asked = None;
        self.shown = None;
        self.try_now = false;
    }

    /// One frame of the page at `now` seconds. `want` is the tile as the page has it
    /// (none while it is not ready: nothing is asked, and nothing is shown).
    pub fn tick(&mut self, now: f64, want: Option<InfoSpec>) {
        let Some(spec) = want else {
            self.cancel();
            self.want = None;
            self.asked = None;
            self.shown = None;
            return;
        };
        if let Source::Host { service, .. } = &self.source
            && self.preview.is_none()
        {
            self.preview = Some(Arc::new(service.previewing()));
        }
        self.take_replies();
        if self.want.as_ref() != Some(&spec) {
            self.want = Some(spec.clone());
            self.shown = None;
            self.cancel();
            self.asked = None;
        }
        // A script runs only when "Try it" is pressed. Other values are asked again every ten seconds.
        let script = spec.shows == Shows::Script;
        let due = if self.try_now {
            self.try_now = false;
            true
        } else if self.asked.as_ref() != Some(&spec) {
            !script
        } else {
            !script && self.answered && now - self.asked_at >= self.interval()
        };
        if due {
            self.ask(spec, now);
            self.take_replies();
        }
    }

    /// Shows the replies of the current number; any other are dropped.
    fn take_replies(&mut self) {
        let replies: Vec<(u64, Option<InfoValue>)> = lock(&self.inbox).drain(..).collect();
        for (number, value) in replies {
            if number == self.number {
                self.shown = value;
                self.answered = true;
            }
        }
    }

    /// Asks for the value of `spec`, away from the drawing: the host's preview runs it on
    /// its runtime, and the reply is put in the inbox under this ask's number.
    fn ask(&mut self, spec: InfoSpec, now: f64) {
        self.cancel();
        self.asked = Some(spec.clone());
        self.asked_at = now;
        self.answered = false;
        let number = self.number;
        match &self.source {
            Source::Nothing => {}
            #[cfg(test)]
            Source::Pretend(answer) => {
                let value = answer(&spec);
                lock(&self.inbox).push((number, value));
            }
            Source::Host { runtime, ctx, .. } => {
                let Some(preview) = self.preview.clone() else {
                    return;
                };
                let inbox = Arc::clone(&self.inbox);
                let ctx = ctx.clone();
                self.task = Some(runtime.spawn(async move {
                    let value = preview.value(&spec, 1).await;
                    lock(&inbox).push((number, value));
                    ctx.request_repaint();
                }));
            }
        }
    }

    /// For tests: a reply under the number it names.
    #[cfg(test)]
    pub fn reply_for_this_test(&self, number: u64, value: Option<InfoValue>) {
        lock(&self.inbox).push((number, value));
    }

    /// For tests: the number of the ask now.
    #[cfg(test)]
    pub fn number(&self) -> u64 {
        self.number
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use deck_protocol::InfoKind;

    use super::*;

    fn value(words: &str) -> InfoValue {
        InfoValue {
            value: words.into(),
            line: "Almost full".into(),
            meter: None,
            warn: false,
            at_ms: 1,
            kind: InfoKind::Ok as i32,
            zone: String::new(),
            ..Default::default()
        }
    }

    fn disk() -> InfoSpec {
        spec(Shows::Disk)
    }

    fn script() -> InfoSpec {
        spec(Shows::Script)
    }

    fn spec(shows: Shows) -> InfoSpec {
        InfoSpec {
            shows,
            path: None,
            provider: None,
            period: None,
            date: None,
            zone: None,
            warn_over: None,
            interpreter: None,
            script: None,
            every: None,
            project: None,
            workflow: None,
        }
    }

    /// A source that answers each ask with a value, counting the asks.
    fn counting(asks: Arc<AtomicUsize>) -> Source {
        Source::Pretend(Box::new(move |spec: &InfoSpec| {
            asks.fetch_add(1, Ordering::SeqCst);
            Some(value(spec.shows.as_str()))
        }))
    }

    #[test]
    fn a_disk_is_asked_at_once_and_shown() {
        let asks = Arc::new(AtomicUsize::new(0));
        let mut looks = Looks::new(counting(Arc::clone(&asks)));
        looks.tick(0.0, Some(disk()));
        assert_eq!(asks.load(Ordering::SeqCst), 1);
        assert_eq!(looks.shown().map(|v| v.value.as_str()), Some("disk"));
    }

    /// A script is never run by itself: not when the choice is still, not while the person types,
    /// not after a minute, not when the page is opened again with Change.
    #[test]
    fn a_script_is_never_run_by_itself() {
        let asks = Arc::new(AtomicUsize::new(0));
        let mut looks = Looks::new(counting(Arc::clone(&asks)));
        looks.tick(0.0, Some(script()));
        looks.tick(60.0, Some(script()));
        let mut typed = script();
        typed.script = Some("rm -rf".into());
        looks.tick(61.0, Some(typed.clone()));
        looks.tick(61.5, Some(typed.clone()));
        looks.tick(120.0, Some(typed));
        assert_eq!(asks.load(Ordering::SeqCst), 0);
        assert!(looks.waiting_for_try(), "it says Press Try it");
        assert!(looks.shown().is_none());
    }

    /// Each press of "Try it" runs the script once, and nothing repeats it.
    #[test]
    fn each_press_of_try_it_runs_the_script_once() {
        let asks = Arc::new(AtomicUsize::new(0));
        let mut looks = Looks::new(counting(Arc::clone(&asks)));
        looks.tick(0.0, Some(script()));
        looks.try_now();
        looks.tick(0.1, Some(script()));
        looks.tick(10.0, Some(script()));
        looks.tick(30.0, Some(script()));
        assert_eq!(asks.load(Ordering::SeqCst), 1, "one press, one run");
        looks.try_now();
        looks.tick(31.0, Some(script()));
        assert_eq!(
            asks.load(Ordering::SeqCst),
            2,
            "a second press, a second run"
        );
    }

    /// A change of the text ends a run: the value goes, and the tile says "Press Try it" again.
    #[test]
    fn a_change_of_the_text_clears_the_value_and_waits_for_try_it() {
        let asks = Arc::new(AtomicUsize::new(0));
        let mut looks = Looks::new(counting(Arc::clone(&asks)));
        looks.tick(0.0, Some(script()));
        looks.try_now();
        looks.tick(0.1, Some(script()));
        assert_eq!(looks.shown().map(|v| v.value.as_str()), Some("script"));
        let mut typed = script();
        typed.script = Some("echo 2".into());
        looks.tick(0.2, Some(typed.clone()));
        assert!(looks.shown().is_none(), "the value is cleared");
        assert!(looks.waiting_for_try());
        looks.tick(40.0, Some(typed));
        assert_eq!(
            asks.load(Ordering::SeqCst),
            1,
            "nothing ran after the change"
        );
    }

    #[test]
    fn try_it_runs_a_script_at_once() {
        let asks = Arc::new(AtomicUsize::new(0));
        let mut looks = Looks::new(counting(Arc::clone(&asks)));
        looks.tick(0.0, Some(script()));
        looks.try_now();
        looks.tick(0.1, Some(script()));
        assert_eq!(asks.load(Ordering::SeqCst), 1);
    }

    /// An old reply never replaces a newer choice.
    #[test]
    fn an_old_reply_never_replaces_a_newer_choice() {
        let asks = Arc::new(AtomicUsize::new(0));
        let mut looks = Looks::new(counting(Arc::clone(&asks)));
        looks.tick(0.0, Some(disk()));
        let old = looks.number();
        looks.tick(0.1, Some(spec(Shows::Days)));
        looks.reply_for_this_test(old, Some(value("old disk")));
        looks.tick(0.2, Some(spec(Shows::Days)));
        assert_eq!(looks.shown().map(|v| v.value.as_str()), Some("days"));
    }

    #[test]
    fn the_value_is_asked_again_every_ten_seconds_and_kept_meanwhile() {
        let asks = Arc::new(AtomicUsize::new(0));
        let mut looks = Looks::new(counting(Arc::clone(&asks)));
        looks.tick(0.0, Some(disk()));
        looks.tick(9.9, Some(disk()));
        assert_eq!(asks.load(Ordering::SeqCst), 1);
        assert!(looks.shown().is_some(), "kept while it is asked again");
        looks.tick(10.0, Some(disk()));
        assert_eq!(asks.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn a_tile_that_is_not_ready_asks_nothing_and_shows_nothing() {
        let asks = Arc::new(AtomicUsize::new(0));
        let mut looks = Looks::new(counting(Arc::clone(&asks)));
        looks.tick(0.0, Some(disk()));
        looks.tick(1.0, None);
        assert!(looks.shown().is_none());
        assert_eq!(asks.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn closing_the_page_drops_the_value_and_asks_nothing_until_it_opens_again() {
        let asks = Arc::new(AtomicUsize::new(0));
        let mut looks = Looks::new(counting(Arc::clone(&asks)));
        looks.tick(0.0, Some(disk()));
        looks.close();
        assert!(looks.shown().is_none());
        looks.tick(20.0, None);
        assert_eq!(asks.load(Ordering::SeqCst), 1);
        looks.tick(20.0, Some(disk()));
        assert_eq!(asks.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn nothing_to_ask_from_shows_the_name_only() {
        let mut looks = Looks::default();
        looks.tick(0.0, Some(disk()));
        assert!(looks.shown().is_none());
    }

    /// A value that is not read yet is asked again after a second, not after the ten of a value that is there.
    #[test]
    fn a_value_not_read_yet_is_asked_again_after_a_second() {
        let asks = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&asks);
        let mut looks = Looks::new(Source::Pretend(Box::new(move |spec: &InfoSpec| {
            // The first answer is "not read yet"; then the value is there.
            if counter.fetch_add(1, Ordering::SeqCst) == 0 {
                None
            } else {
                Some(value(spec.shows.as_str()))
            }
        })));
        looks.tick(0.0, Some(disk()));
        assert_eq!(asks.load(Ordering::SeqCst), 1);
        looks.tick(0.5, Some(disk()));
        assert_eq!(asks.load(Ordering::SeqCst), 1, "not before the second");
        looks.tick(1.0, Some(disk()));
        assert_eq!(asks.load(Ordering::SeqCst), 2, "asked again after a second");
        assert_eq!(looks.shown().map(|v| v.value.as_str()), Some("disk"));
    }

    /// The window is asked for a frame when the next look is due: a second for a value not read yet,
    /// ten seconds for a value that is there, and none for a script (it runs only by Try it).
    #[test]
    fn the_next_look_is_announced_for_the_frame() {
        let asks = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&asks);
        let mut looks = Looks::new(Source::Pretend(Box::new(move |spec: &InfoSpec| {
            if counter.fetch_add(1, Ordering::SeqCst) == 0 {
                None
            } else {
                Some(value(spec.shows.as_str()))
            }
        })));
        looks.tick(0.0, Some(disk()));
        assert_eq!(looks.next_look(0.0), Some(1.0), "not read yet: a second");
        looks.tick(1.0, Some(disk()));
        assert_eq!(looks.next_look(1.0), Some(10.0), "read: ten seconds later");
        let mut script_looks = Looks::new(counting(Arc::new(AtomicUsize::new(0))));
        script_looks.tick(0.0, Some(script()));
        assert_eq!(
            script_looks.next_look(0.0),
            None,
            "a script is never due by itself"
        );
    }
}
