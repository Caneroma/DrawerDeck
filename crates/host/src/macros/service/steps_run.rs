//! A button of several steps: the checks before its first step, then the steps one after
//! another. Each step's state is published as it changes. A stop ends the step that runs
//! and skips the rest; a failed step skips the rest too, unless the button goes on.
//!
//! In a dev host (`MacroActions::pretend`) nothing real is done: each step waits a second
//! and succeeds, and the checks pass.

use std::collections::BTreeMap;
use std::path::Path;
use std::process::Stdio;
use std::sync::Arc;
use std::time::Duration;

use deck_protocol::{MacroRunState, RunFault, RunStepState};
use tokio::process::Command;
use tokio::sync::Notify;
use tokio::time::Instant;

use super::super::actions::chord_from_keys;
use super::super::keys_to::KeysTo;
use super::super::program_keys::{Failure, ProgramLook, Target, press};
use super::super::script::{find_on_path, interpreter_available};
use super::super::steps::{self, Action, OnFail, Step};
use super::super::{MacroDefinition, MacroError, MacroKind};
use super::{
    Inner, RunOutcome, STOPPED, detach, exit_says_nothing, finish_run, run_script, run_url,
    set_environment,
};

/// How long keys for a program wait for the program to be in front.
const IN_FRONT_WAIT: Duration = Duration::from_secs(10);
/// How often the program is asked again while the keys wait.
const IN_FRONT_LOOK: Duration = Duration::from_millis(250);
/// How long a program that was started is watched for an end with an error.
const START_WATCH: Duration = Duration::from_secs(1);
/// What a step takes in a dev host.
const PRETEND_STEP: Duration = Duration::from_secs(1);
/// How close the sound read back must be to the level that was set.
const SOUND_TOLERANCE: f64 = 0.02;

/// Why a step did not succeed: a person stopped the run, the step failed with one of the
/// fixed sentences of `steps`, or the step was not done here (keys of a try).
enum Halt {
    Stopped,
    Failed(String),
    NotHere,
}

fn failed(reason: &str) -> Halt {
    Halt::Failed(reason.to_string())
}

/// Every step must be able to work before the first one runs. Nothing is pressed,
/// opened, set or read to find out: only what is there is looked at. A try presses no
/// keys without a program, so those are not looked at either.
pub(super) async fn check(
    inner: &Inner,
    definition: &MacroDefinition,
    trying: bool,
) -> Result<(), MacroError> {
    if inner.actions.pretend() {
        return Ok(());
    }
    for step in &definition.steps {
        if let Some(words) = not_ready(inner, step, trying).await {
            return Err(MacroError::NotReady(words));
        }
    }
    Ok(())
}

async fn not_ready(inner: &Inner, step: &Step, trying: bool) -> Option<String> {
    match &step.action {
        Action::Open { command, .. } => {
            (!program_here(command)).then(|| steps::not_on_pc(&steps::program_label(step, command)))
        }
        Action::Url { url } => {
            let (opener, _) = inner.actions.open_url_command(url);
            (!find_on_path(&opener)).then(|| steps::LINK_NOT_READY.to_string())
        }
        Action::Keys { to: None, .. } if trying => None,
        Action::Keys { keys: _, to } => {
            if !inner.actions.keys_ready() {
                return Some(steps::KEYS_NOT_READY.to_string());
            }
            let to = to.as_ref()?;
            let name = steps::keys_program_label(step, to);
            if !program_here(&to.command) {
                return Some(steps::not_on_pc(&name));
            }
            inner
                .actions
                .desk()
                .is_none()
                .then(|| steps::no_desk(&name))
        }
        Action::Volume { .. } => {
            let Some(sound) = inner.states.sound.get() else {
                return Some(steps::SOUND_NOT_READY.to_string());
            };
            sound
                .pc()
                .await
                .is_none()
                .then(|| steps::SOUND_NOT_READY.to_string())
        }
        Action::Wait { .. } => None,
        Action::Script { interpreter, .. } => {
            (!interpreter_available(*interpreter)).then(|| steps::not_on_pc(interpreter.as_str()))
        }
    }
}

/// Whether a program is on this PC: an absolute path to a file, or a bare name on PATH.
fn program_here(command: &str) -> bool {
    let path = Path::new(command);
    if path.is_absolute() {
        path.is_file()
    } else {
        !command.contains(['/', '\\']) && find_on_path(command)
    }
}

/// Runs the steps of a button from step `from` (counted from 0) on, to the end, a stop,
/// or the first failure of a button that stops at one. A try (`trying`) presses no keys
/// without a program: those steps are skipped.
pub(super) async fn execute(
    inner: Arc<Inner>,
    definition: MacroDefinition,
    run_id: String,
    from: usize,
    stop: Arc<Notify>,
    trying: bool,
) {
    let mut halted = false;
    let mut stopped = false;
    let mut first_failure: Option<String> = None;
    for (index, step) in definition.steps.iter().enumerate() {
        if index < from {
            continue;
        }
        if !halted && asked_to_stop(&stop).await {
            stopped = true;
            halted = true;
        }
        if halted {
            set_step(&inner, &run_id, index, RunStepState::Skipped, "");
            continue;
        }
        set_step(&inner, &run_id, index, RunStepState::Running, "");
        match perform(&inner, &definition, &run_id, step, &stop, trying).await {
            Ok(()) => set_step(&inner, &run_id, index, RunStepState::Done, ""),
            Err(Halt::NotHere) => {
                set_step(
                    &inner,
                    &run_id,
                    index,
                    RunStepState::Skipped,
                    steps::NOT_PRESSED_HERE,
                );
            }
            Err(Halt::Stopped) => {
                set_step(
                    &inner,
                    &run_id,
                    index,
                    RunStepState::Failed,
                    steps::STOPPED_BY_PERSON,
                );
                stopped = true;
                halted = true;
            }
            Err(Halt::Failed(reason)) => {
                set_step(&inner, &run_id, index, RunStepState::Failed, &reason);
                first_failure.get_or_insert(reason);
                if definition.if_a_step_fails == OnFail::Stop {
                    halted = true;
                }
            }
        }
    }
    let (state, error) = if stopped {
        (MacroRunState::Failed, STOPPED.to_string())
    } else if let Some(reason) = first_failure {
        (MacroRunState::Failed, reason)
    } else {
        (MacroRunState::Succeeded, String::new())
    };
    finish_run(
        &inner,
        &run_id,
        RunOutcome {
            state,
            exit_code: None,
            output_tail: String::new(),
            error,
            fault: RunFault::Unspecified,
            needs: String::new(),
        },
        None,
    );
    // A check of the button that ran is asked at once, as for any run.
    if inner.watched() {
        inner.ask_checks(Some(&definition.id));
    }
    inner.states.poke.notify_one();
}

/// Whether a stop was asked for and not yet taken: a stop asked between two steps is
/// taken before the next one.
async fn asked_to_stop(stop: &Notify) -> bool {
    tokio::time::timeout(Duration::ZERO, stop.notified())
        .await
        .is_ok()
}

fn set_step(inner: &Inner, run_id: &str, index: usize, state: RunStepState, reason: &str) {
    let mut runs = inner.lock_runs();
    if let Some(step) = runs
        .iter_mut()
        .find(|run| run.run_id == run_id)
        .and_then(|run| run.steps.get_mut(index))
    {
        step.state = state as i32;
        step.reason = reason.to_string();
    }
    inner.publish(&runs);
}

async fn perform(
    inner: &Inner,
    definition: &MacroDefinition,
    run_id: &str,
    step: &Step,
    stop: &Notify,
    trying: bool,
) -> Result<(), Halt> {
    if inner.actions.pretend() {
        return pause(stop, PRETEND_STEP).await;
    }
    match &step.action {
        Action::Wait { seconds } => pause(stop, Duration::from_secs(*seconds)).await,
        Action::Volume { percent } => set_sound(inner, *percent, stop).await,
        Action::Open { command, args } => open_program(command, args, stop).await,
        Action::Url { url } => {
            let mut link = definition.clone();
            link.kind = MacroKind::Url;
            link.url = url.clone();
            let outcome = run_url(inner, &link).await;
            match outcome.state {
                MacroRunState::Succeeded => Ok(()),
                _ => Err(failed(steps::LINK_FAILED)),
            }
        }
        Action::Keys { to: None, .. } if trying => Err(Halt::NotHere),
        Action::Keys { keys, to } => press_keys(inner, step, keys, to.as_ref(), stop).await,
        Action::Script {
            interpreter,
            script,
        } => {
            let mut file = definition.clone();
            file.kind = MacroKind::Script;
            file.interpreter = Some(*interpreter);
            file.script = script.clone();
            file.timeout_secs = steps::SCRIPT_STEP_SECS;
            let outcome = run_script(inner, &file, run_id, stop).await;
            match outcome.state {
                MacroRunState::Succeeded => Ok(()),
                MacroRunState::TimedOut => Err(failed(steps::SCRIPT_TOO_LONG)),
                _ if outcome.error == STOPPED => Err(Halt::Stopped),
                _ => Err(failed(steps::SCRIPT_FAILED)),
            }
        }
    }
}

/// Waits `time`, or less when a stop is asked.
async fn pause(stop: &Notify, time: Duration) -> Result<(), Halt> {
    tokio::select! {
        biased;
        () = stop.notified() => Err(Halt::Stopped),
        () = tokio::time::sleep(time) => Ok(()),
    }
}

/// How many times the sound is read back after a set, and how far apart: some systems change it a
/// moment later (media keys, a slow sound server), so one read may come too early.
const SOUND_READS: usize = 4;
const SOUND_READ_EVERY: Duration = Duration::from_millis(250);

/// Sets the PC's sound to `percent` and reads it back now: one of the reads must say the level.
/// A stop meanwhile ends the step as a stop does.
async fn set_sound(inner: &Inner, percent: u8, stop: &Notify) -> Result<(), Halt> {
    let Some(sound) = inner.states.sound.get() else {
        return Err(failed(steps::SOUND_FAILED));
    };
    let target = f64::from(percent) / 100.0;
    if !sound.set_pc(target).await {
        return Err(failed(steps::SOUND_FAILED));
    }
    for attempt in 0..SOUND_READS {
        if attempt > 0 {
            pause(stop, SOUND_READ_EVERY).await?;
        }
        if let Some(read) = sound.pc_now().await
            && (read - target).abs() <= SOUND_TOLERANCE
        {
            return Ok(());
        }
    }
    Err(failed(steps::SOUND_FAILED))
}

/// Starts a program and leaves it open. It is done once it has started: an end with an
/// error within a second is a failure; an end with zero, or no end, is done. A stop in
/// that second counts; what was started stays open.
async fn open_program(command: &str, args: &[String], stop: &Notify) -> Result<(), Halt> {
    let mut process = Command::new(command);
    process
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    set_environment(&mut process, &BTreeMap::new());
    detach(&mut process);
    let mut child = process.spawn().map_err(|_| failed(steps::OPEN_FAILED))?;
    let ended = tokio::select! {
        biased;
        () = stop.notified() => {
            tokio::spawn(async move { child.wait().await });
            return Err(Halt::Stopped);
        }
        waited = tokio::time::timeout(START_WATCH, child.wait()) => waited,
    };
    match ended {
        Ok(Ok(status)) if status.success() || exit_says_nothing(command, cfg!(windows)) => Ok(()),
        Ok(Ok(_)) | Ok(Err(_)) => Err(failed(steps::OPEN_FAILED)),
        Err(_) => {
            // Still running: done, and waited for in the background so that no zombie stays.
            tokio::spawn(async move {
                let _ = child.wait().await;
            });
            Ok(())
        }
    }
}

/// Starts a program for another program's link (OBS): the way a program button starts it,
/// left open.
pub(crate) async fn open_for_link(command: &str, args: &[String]) -> Result<(), &'static str> {
    open_program(command, args, &Notify::new())
        .await
        .map_err(|_| steps::OPEN_FAILED)
}

/// Presses the keys: on this PC as they are, or in the program they go to, which must be
/// in front. Nothing is pressed into another window: a program that is not in front in
/// time is reported, not pressed into. The program's processes are looked at again for
/// each try, so one that opens while the keys wait is pressed in.
async fn press_keys(
    inner: &Inner,
    step: &Step,
    keys: &[String],
    to: Option<&KeysTo>,
    stop: &Notify,
) -> Result<(), Halt> {
    let Some((modifiers, key)) = chord_from_keys(keys) else {
        return Err(failed(steps::KEYS_FAILED));
    };
    let Some(to) = to else {
        return inner
            .actions
            .press_chord(&modifiers, key)
            .map_err(|_| failed(steps::KEYS_FAILED));
    };
    let name = steps::keys_program_label(step, to);
    let deadline = Instant::now() + IN_FRONT_WAIT;
    loop {
        match try_press_in(inner, to, &modifiers, key).await {
            Ok(()) => return Ok(()),
            Err(Failure::NotOpen | Failure::NotFront | Failure::NotReadable | Failure::Busy)
                if Instant::now() < deadline =>
            {
                pause(stop, IN_FRONT_LOOK).await?;
            }
            Err(Failure::NotOpen | Failure::NotFront | Failure::NotReadable) => {
                return Err(failed(&steps::not_in_front(&name)));
            }
            Err(_) => return Err(failed(steps::KEYS_FAILED)),
        }
    }
}

/// One try: the program's processes are looked at now, and the press is made in its window
/// only when it is proven to be in front (see `program_keys::press`).
async fn try_press_in(
    inner: &Inner,
    to: &KeysTo,
    modifiers: &[deck_protocol::Modifier],
    key: &str,
) -> Result<(), Failure> {
    let desk = inner.actions.desk().ok_or(Failure::NoDesk)?;
    let look: Arc<dyn ProgramLook> = inner.program_look();
    let to_look = to.clone();
    let (pids, processes) = tokio::task::spawn_blocking(move || look.open(&to_look))
        .await
        .ok()
        .flatten()
        .ok_or(Failure::NotReadable)?;
    let target = Target {
        pids,
        processes,
        turns: inner.turns.clone(),
    };
    press(inner.actions.as_ref(), desk, &target, modifiers, key, None)
        .await
        .map(|_| ())
}
