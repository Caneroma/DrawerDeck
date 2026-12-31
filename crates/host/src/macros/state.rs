//! What the buttons that show a state show: every switch, and every button that
//! opens a program. The PC is read while somebody looks; from those readings and
//! the runs, the keeper makes each button's state. A state that cannot be read
//! is unknown, and a device then claims nothing.

use std::collections::{HashMap, HashSet};

use async_trait::async_trait;
use deck_protocol::{MacroState, SwitchState};

use super::MacroDefinition;
use super::open::opens_program;
use super::program_mic::OfMic;
use super::registry::MacroKind;
use super::switch::When;
use crate::media::mute::Side;
use crate::programs::is_program;

/// How the PC is read and changed for the buttons that show a state. Another
/// way to know a state is one more thing to ask here.
#[async_trait]
pub trait StateProbes: Send + Sync + 'static {
    /// Whether the mic or the sound is muted; none when it cannot be told.
    async fn muted(&self, side: Side, device: Option<String>) -> Option<bool>;

    /// Mutes what is not muted, and the other way round. False when it did not work.
    async fn toggle_mute(&self, side: Side, device: Option<String>) -> bool;

    /// For each of these programs: since when it has been open, in
    /// milliseconds since 1970; none inside: it is not. None at all: the
    /// running programs cannot be read.
    async fn open_since(&self, programs: Vec<(String, Vec<String>)>) -> Option<Vec<Option<u64>>>;

    /// For each of these programs: whether it records sound from a microphone
    /// now; none where that cannot be told. All of them are asked together, so
    /// that one look reads the PC's recordings once.
    async fn records(&self, programs: Vec<String>) -> Vec<Option<bool>> {
        programs.iter().map(|_| None).collect()
    }

    /// For each of these programs: whether it has a camera open now; none where
    /// that cannot be told. Asked together, like the recordings.
    async fn cameras(&self, programs: Vec<String>) -> Vec<Option<bool>> {
        programs.iter().map(|_| None).collect()
    }

    /// For each of these programs: whether one of its processes has a window
    /// shown; none at all where the windows cannot be read. Asked only while a
    /// program is opening, and after `open_since` has looked at it. Beside each
    /// program are the ids of the processes that the button's run, still going,
    /// started: they belong to the program whatever they are called now.
    async fn windowed(&self, programs: Vec<Started>) -> Option<Vec<bool>> {
        let _ = programs;
        None
    }

    /// For each of these programs: whether it plays sound now; none where that
    /// cannot be told. Asked together, like the recordings.
    async fn plays(&self, programs: Vec<String>) -> Vec<Option<bool>> {
        programs.iter().map(|_| None).collect()
    }

    /// The microphone of each of these programs, as its recordings are now; all
    /// unreadable where the PC cannot say. Asked together, like the recordings.
    async fn program_mics(&self, programs: Vec<Command>) -> Vec<OfMic> {
        programs.iter().map(|_| OfMic::Unreadable).collect()
    }

    /// A press on the microphone of one program: mutes or unmutes its recordings,
    /// or remembers the press for its next one. False when it did not work.
    async fn toggle_program_mic(&self, program: Command) -> bool {
        let _ = program;
        false
    }

    /// Holds the microphones that are held muted: a recording that the program
    /// opened since the last look is muted. Asked while nobody looks.
    async fn hold_program_mics(&self) {}

    /// Unmutes what was muted for the programs' microphones, as the host ends.
    async fn release_program_mics(&self) {}

    /// Deals with what an earlier run left for the programs' microphones, as the
    /// host starts.
    async fn recover_program_mics(&self) {}
}

/// What was seen of a program's processes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Seen {
    Unreadable,
    Not,
    /// Since this time, in milliseconds since 1970.
    Since(u64),
}

/// A program as a button starts it: the command and its arguments.
pub(super) type Command = (String, Vec<String>);
/// A program, with the ids of the processes that its button's run started.
pub(super) type Started = (Command, Vec<u32>);

/// One look at the PC. A later one has a higher number.
#[derive(Debug, Default)]
pub(super) struct Reading {
    pub sequence: u64,
    pub muted: HashMap<(Side, Option<String>), Option<bool>>,
    pub open: HashMap<Command, Seen>,
    /// Whether each program that records sound is recording, by its name.
    pub records: HashMap<String, Option<bool>>,
    /// Whether each program that has a camera open has it, by its name.
    pub cameras: HashMap<String, Option<bool>>,
    /// Whether each program that plays sound is playing, by its name.
    pub plays: HashMap<String, Option<bool>>,
    /// For a program that is opening: whether one of its windows is shown. None
    /// where the windows cannot be read; a program that is not asked for has no
    /// entry.
    pub shown: HashMap<Command, Option<bool>>,
    /// The microphone of each program that a mic button holds, as its recordings are.
    pub mic_of: HashMap<Command, OfMic>,
}

impl Reading {
    pub fn new(sequence: u64) -> Self {
        Self {
            sequence,
            ..Self::default()
        }
    }
}

/// A program that was never seen as a process and ran at least this long is
/// taken as closed when its run ends. One that ends sooner has handed over.
const OPENED_AFTER_MS: u64 = 5000;
/// One that was seen but was gone sooner than this was only a starter.
const SEEN_AFTER_MS: u64 = 1000;
/// A program that is opening is waited for at most this long from its start,
/// where its windows can be read, until its window is seen.
const OPENING_WINDOWS_MS: u64 = 15_000;
/// The same where the windows cannot be read: they are not waited for longer.
const OPENING_NO_WINDOWS_MS: u64 = 3_000;

/// What a button shows a state of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Shows {
    /// It opens a program: on while the program is open.
    Program(Command),
    /// A mic button of one program: on while its recordings are not muted.
    MicOf(Command),
    Switch(When),
}

pub(super) fn shows(button: &MacroDefinition) -> Option<Shows> {
    if let (MacroKind::Mic | MacroKind::Talk, Some(of)) = (button.kind, &button.of) {
        return Some(Shows::MicOf((of.command.clone(), of.args.clone())));
    }
    match button.read_from() {
        Some(way) => Some(Shows::Switch(way)),
        // The file of a button that is not allowed yet is not looked at.
        None if button.kind == MacroKind::Open => (button.allowed
            && opens_program(&button.file, cfg!(windows)))
        .then(|| Shows::Program((button.file.clone(), Vec::new()))),
        None => (button.kind == MacroKind::Command && is_program(&button.command, &button.args))
            .then(|| Shows::Program((button.command.clone(), button.args.clone()))),
    }
}

/// The last thing read for a button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Observed {
    Muted(Option<bool>),
    Open(Seen),
    /// What the button's own check said: on, off, or none when it did not say.
    Checked(Option<bool>),
    /// Whether the program of a switch that is read from its use is using it:
    /// recording, having a camera open, or playing sound.
    Using(Option<bool>),
    /// The microphone of a program that a mic button holds.
    Mic(OfMic),
}

impl Shows {
    /// What `reading` has to say about this button, if it looked at it.
    fn observed(&self, reading: &Reading) -> Option<Observed> {
        let muted = |side, device: &Option<String>| {
            reading
                .muted
                .get(&(side, device.clone()))
                .map(|muted| Observed::Muted(*muted))
        };
        let open = |program: &Command| reading.open.get(program).copied().map(Observed::Open);
        match self {
            Self::Program(program) => open(program),
            Self::MicOf(program) => reading.mic_of.get(program).map(|mic| Observed::Mic(*mic)),
            Self::Switch(When::Mic { device }) => muted(Side::Mic, device),
            Self::Switch(When::Sound { device }) => muted(Side::Sound, device),
            Self::Switch(When::Running { command, args }) => open(&(command.clone(), args.clone())),
            // Set by presses, never read from the PC.
            Self::Switch(When::LastPress) => None,
            // A check reports its own result; see `Keeper::checked`.
            Self::Switch(When::Check { .. }) => None,
            Self::Switch(When::Records { program }) => reading
                .records
                .get(program)
                .map(|recording| Observed::Using(*recording)),
            Self::Switch(When::Camera { program }) => reading
                .cameras
                .get(program)
                .map(|camera| Observed::Using(*camera)),
            Self::Switch(When::Plays { program }) => reading
                .plays
                .get(program)
                .map(|playing| Observed::Using(*playing)),
        }
    }
}

#[derive(Debug)]
struct Kept {
    shows: Shows,
    observed: Option<Observed>,
    state: SwitchState,
    since_ms: u64,
    closed_at_ms: u64,
    /// A process of the program was seen while it has been on.
    was_seen: bool,
    /// Whether the program is opening: on, started while looked at, and its
    /// window not seen yet.
    opening: bool,
    /// The wait for its window is over until the program is closed.
    wait_over: bool,
    /// Whether the windows of the program could be read at the last look that
    /// asked for them.
    windows_readable: bool,
}

impl Kept {
    fn new(shows: Shows) -> Self {
        Self {
            shows,
            observed: None,
            state: SwitchState::Unknown,
            since_ms: 0,
            closed_at_ms: 0,
            was_seen: false,
            opening: false,
            wait_over: false,
            windows_readable: false,
        }
    }

    /// The state that what was read, and a run of the button, make. `shown` is
    /// what the windows of the program said, if they were asked.
    fn settle(&mut self, run_since: Option<u64>, shown: Option<Option<bool>>, now: u64) {
        if let Some(shown) = shown {
            self.windows_readable = shown.is_some();
        }
        let limit = if self.windows_readable {
            OPENING_WINDOWS_MS
        } else {
            OPENING_NO_WINDOWS_MS
        };
        let program = matches!(self.shows, Shows::Program(_));
        let run_since = run_since.filter(|_| program);
        let seen_since = match self.observed {
            Some(Observed::Open(Seen::Since(since))) => Some(since),
            _ => None,
        };
        let on = match self.observed {
            _ if self.shows == Shows::Switch(When::LastPress) => match self.state {
                SwitchState::On => Some(true),
                SwitchState::Off => Some(false),
                SwitchState::Unknown => None,
            },
            _ if run_since.is_some() || seen_since.is_some() => Some(true),
            Some(Observed::Muted(muted)) => muted.map(|muted| !muted),
            Some(Observed::Open(Seen::Not)) => Some(false),
            Some(Observed::Checked(on) | Observed::Using(on)) => on,
            Some(Observed::Mic(OfMic::Live)) => Some(true),
            Some(Observed::Mic(OfMic::Muted)) => Some(false),
            Some(Observed::Mic(_)) => None,
            _ => None,
        };
        let state = match on {
            Some(true) => SwitchState::On,
            Some(false) => SwitchState::Off,
            None => SwitchState::Unknown,
        };
        if state != self.state {
            let open_for = now.saturating_sub(self.since_ms);
            let closed = program
                && self.state == SwitchState::On
                && state == SwitchState::Off
                && (self.was_seen && open_for >= SEEN_AFTER_MS || open_for >= OPENED_AFTER_MS);
            if closed {
                self.closed_at_ms = now;
            }
            // Started while looked at: a press, or a program that was known not open.
            let started = run_since.is_some() || self.state == SwitchState::Off;
            // A program is open since its first process, or since its button started it.
            self.since_ms = run_since
                .into_iter()
                .chain(seen_since)
                .min()
                .filter(|_| program)
                .unwrap_or(now);
            if state == SwitchState::Off {
                self.wait_over = false;
            }
            self.state = state;
            self.was_seen = false;
            // Opening starts only for a program that came on while looked at.
            // Its wait is not renewed once it is over, until it is closed.
            let fresh =
                program && started && !self.wait_over && now.saturating_sub(self.since_ms) < limit;
            self.opening = state == SwitchState::On && fresh;
        }
        self.was_seen |= program && seen_since.is_some();
        if self.opening {
            let window_shown = shown == Some(Some(true));
            if window_shown || now.saturating_sub(self.since_ms) >= limit {
                self.opening = false;
                self.wait_over = true;
            }
        }
        if self.state != SwitchState::On {
            self.opening = false;
        }
    }
}

/// What a talk button tells beyond its mic: its mic could not be set, and the
/// connection that held it ended (the mic was closed by that).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(super) struct TalkFlags {
    pub unknown: bool,
    pub closed_by_link: bool,
}

#[derive(Debug, Default)]
pub(super) struct Keeper {
    /// The talk buttons' flags, by button.
    pub talk: HashMap<String, TalkFlags>,
    /// The buttons that have a state, in their order.
    order: Vec<String>,
    kept: HashMap<String, Kept>,
    /// The number of the newest reading taken in.
    newest: u64,
}

impl Keeper {
    /// Brings every button's state up to date with `buttons`, their runs and, if
    /// there is one, a new reading. Returns whether anything a device is told
    /// has changed.
    pub fn settle(
        &mut self,
        buttons: &[MacroDefinition],
        run_since: impl Fn(&str) -> Option<u64>,
        reading: Option<&Reading>,
        now: u64,
    ) -> bool {
        let before = self.list();
        // One that began before the newest is stale.
        let reading = reading.filter(|reading| reading.sequence >= self.newest);
        if let Some(reading) = reading {
            self.newest = reading.sequence;
        }
        self.order.clear();
        let mut there = HashSet::new();
        for button in buttons {
            let Some(shows) = shows(button) else {
                continue;
            };
            let mut kept = self
                .kept
                .remove(&button.id)
                .filter(|kept| kept.shows == shows)
                .unwrap_or_else(|| Kept::new(shows));
            if let Some(observed) = reading.and_then(|reading| kept.shows.observed(reading)) {
                kept.observed = Some(observed);
            }
            let shown = match &kept.shows {
                Shows::Program(program) => reading
                    .and_then(|reading| reading.shown.get(program))
                    .copied(),
                _ => None,
            };
            kept.settle(run_since(&button.id), shown, now);
            there.insert(button.id.clone());
            self.order.push(button.id.clone());
            self.kept.insert(button.id.clone(), kept);
        }
        self.kept.retain(|id, _| there.contains(id));
        before != self.list()
    }

    pub fn list(&self) -> Vec<MacroState> {
        self.order
            .iter()
            .filter_map(|id| {
                let kept = self.kept.get(id)?;
                let flags = self.talk.get(id).copied().unwrap_or_default();
                let state = if flags.unknown {
                    SwitchState::Unknown
                } else {
                    kept.state
                };
                Some(MacroState {
                    macro_id: id.clone(),
                    state: state as i32,
                    since_ms: kept.since_ms,
                    closed_at_ms: kept.closed_at_ms,
                    opening: kept.opening,
                    value: None,
                    chosen: None,
                    gone: Vec::new(),
                    closed_by_link: flags.closed_by_link,
                    info: None,
                })
            })
            .collect()
    }

    /// The programs that a button opens and that are opening now, once each: the
    /// windows of these are asked for.
    pub fn opening_programs(&self) -> Vec<Command> {
        let mut programs: Vec<Command> = Vec::new();
        for kept in self.order.iter().filter_map(|id| self.kept.get(id)) {
            if let (true, Shows::Program(program)) = (kept.opening, &kept.shows)
                && !programs.contains(program)
            {
                programs.push(program.clone());
            }
        }
        programs
    }

    /// Lets go of everything read, for the time nobody looks: what was true
    /// then may not be true when someone looks again. A last press is no
    /// reading, so it is kept.
    pub fn forget(&mut self) {
        for kept in self.kept.values_mut() {
            if kept.shows != Shows::Switch(When::LastPress) {
                *kept = Kept::new(kept.shows.clone());
            }
        }
    }

    /// The result of the check of button `id`: on, off, or none when it did not
    /// say. Only a check button takes it.
    pub fn checked(&mut self, id: &str, on: Option<bool>) {
        if let Some(kept) = self
            .kept
            .get_mut(id)
            .filter(|kept| matches!(kept.shows, Shows::Switch(When::Check { .. })))
        {
            kept.observed = Some(Observed::Checked(on));
        }
    }

    /// A press of button `id` went well at `now`: a last-press switch turns to
    /// the other side. Nothing else is a last-press switch.
    pub fn pressed(&mut self, id: &str, now: u64) {
        let Some(kept) = self.kept.get_mut(id) else {
            return;
        };
        if kept.shows != Shows::Switch(When::LastPress) {
            return;
        }
        kept.state = match kept.state {
            SwitchState::On => SwitchState::Off,
            SwitchState::Off | SwitchState::Unknown => SwitchState::On,
        };
        kept.since_ms = now;
        kept.was_seen = false;
    }

    /// The state the button `id` shows now.
    pub fn state_of(&self, id: &str) -> SwitchState {
        self.kept
            .get(id)
            .map_or(SwitchState::Unknown, |kept| kept.state)
    }
}

#[cfg(test)]
#[path = "state_tests.rs"]
mod tests;
