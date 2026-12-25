//! Checks state: runs the host health checks off the UI thread, keeps the
//! latest results for the notices, and drives the Linux mouse and keyboard fix.
//!
//! The GUI thread only sends work to background threads and polls
//! `std::sync::mpsc` channels. Results from a run that started before a
//! restart are dropped by comparing generation numbers.

use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use deck_host::health::{
    FixOutcome, HealthCheck, HealthStatus, SystemProbe, apply_linux_input_fix, run_health_checks,
};
use eframe::egui;

use crate::host::HostInfo;
use crate::run::Waker;

const CHECK_INTERVAL: Duration = Duration::from_secs(30);
/// A run that has not reported after this long is abandoned, so a probe thread
/// that died cannot block later runs.
const STALE_RUN_AFTER: Duration = Duration::from_secs(10);
const COPIED_FEEDBACK_DURATION: Duration = Duration::from_millis(1500);

/// State of the Linux mouse and keyboard fix shown on its check row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FixState {
    Idle,
    WaitingForPermission,
    /// The fix finished and DrawerDeck is starting again.
    Restarting,
    /// The input check passes after the restart.
    Succeeded,
    Cancelled,
    Failed(String),
}

pub struct ChecksCard {
    results: Option<Vec<HealthCheck>>,
    generation: u64,
    in_flight: bool,
    in_flight_since: Option<Instant>,
    next_run_at: Option<Instant>,
    results_tx: Sender<(u64, Vec<HealthCheck>)>,
    results_rx: Receiver<(u64, Vec<HealthCheck>)>,
    fix: FixState,
    fix_tx: Sender<Result<FixOutcome, String>>,
    fix_rx: Receiver<Result<FixOutcome, String>>,
    copied_at: Option<Instant>,
}

impl Default for ChecksCard {
    fn default() -> Self {
        Self::new()
    }
}

impl ChecksCard {
    pub fn new() -> Self {
        let (results_tx, results_rx) = channel();
        let (fix_tx, fix_rx) = channel();
        Self {
            results: None,
            generation: 0,
            in_flight: false,
            in_flight_since: None,
            next_run_at: None,
            results_tx,
            results_rx,
            fix: FixState::Idle,
            fix_tx,
            fix_rx,
            copied_at: None,
        }
    }

    /// Ask for a check run as soon as the host is listening.
    pub fn schedule_now(&mut self) {
        self.next_run_at = Some(Instant::now());
    }

    /// Forget results from the previous host. Results are kept only when a Fix
    /// restart is in progress, so the row can show what is happening.
    pub fn on_host_restart(&mut self) {
        self.generation += 1;
        self.in_flight = false;
        self.in_flight_since = None;
        self.next_run_at = None;
        if self.fix == FixState::Restarting {
            return;
        }
        self.results = None;
        self.fix = FixState::Idle;
    }

    /// Applies finished fix and check results and starts due runs. Returns true
    /// when the fix finished and the host must restart the same way Retry does.
    pub fn update(&mut self, waker: &Waker, info: Option<&HostInfo>, now: Instant) -> bool {
        while let Ok(outcome) = self.fix_rx.try_recv() {
            self.fix = fix_state_for_outcome(outcome);
            if self.fix == FixState::Restarting {
                return true;
            }
            self.schedule_now();
        }
        while let Ok((generation, checks)) = self.results_rx.try_recv() {
            if generation != self.generation {
                continue;
            }
            self.in_flight = false;
            self.in_flight_since = None;
            if self.fix == FixState::Restarting {
                self.fix = fix_state_after_restart(&checks);
            }
            self.results = Some(checks);
        }
        if self.in_flight
            && self
                .in_flight_since
                .is_some_and(|at| now.duration_since(at) >= STALE_RUN_AFTER)
        {
            self.generation += 1;
            self.in_flight = false;
        }
        if let Some(info) = info
            && self.next_run_at.is_some_and(|at| now >= at)
        {
            self.run(waker, info, now);
        }
        false
    }

    fn run(&mut self, waker: &Waker, info: &HostInfo, now: Instant) {
        if self.in_flight || self.fix == FixState::WaitingForPermission {
            return;
        }
        self.in_flight = true;
        self.in_flight_since = Some(now);
        self.next_run_at = Some(now + CHECK_INTERVAL);
        let generation = self.generation;
        let tx = self.results_tx.clone();
        let waker = waker.clone();
        let probe = SystemProbe::new(info.bind);
        let (port, dev) = (info.port, info.dev);
        let spawned = std::thread::Builder::new()
            .name("deck-health-checks".to_string())
            .spawn(move || {
                let checks = run_health_checks(&probe, port, dev);
                let _ = tx.send((generation, checks));
                waker.wake();
            });
        if spawned.is_err() {
            self.in_flight = false;
            self.in_flight_since = None;
        }
    }

    fn start_fix(&mut self, waker: &Waker) {
        if !can_start_fix(&self.fix) {
            return;
        }
        self.fix = FixState::WaitingForPermission;
        // A check run that is still in flight predates the fix and is dropped.
        self.generation += 1;
        self.in_flight = false;
        self.in_flight_since = None;
        let tx = self.fix_tx.clone();
        let waker = waker.clone();
        let spawned = std::thread::Builder::new()
            .name("deck-input-fix".to_string())
            .spawn(move || {
                let outcome = match tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                {
                    Ok(runtime) => runtime.block_on(apply_linux_input_fix()),
                    Err(error) => Err(format!("Couldn't start the permission request: {error}")),
                };
                let _ = tx.send(outcome);
                waker.wake();
            });
        if spawned.is_err() {
            self.fix = FixState::Failed("Couldn't start the permission request.".to_string());
        }
    }

    /// The latest results, or None before the first run has finished.
    pub fn results(&self) -> Option<&[HealthCheck]> {
        self.results.as_deref()
    }

    /// Where the permission step stands.
    pub fn fix(&self) -> &FixState {
        &self.fix
    }

    /// Starts the permission step, as the Allow and Try again buttons ask.
    pub fn allow_permission(&mut self, waker: &Waker) {
        self.start_fix(waker);
    }

    /// Copies a command and starts its "Copied" feedback.
    pub fn copy_command(&mut self, ctx: &egui::Context, command: &str) {
        ctx.copy_text(command.to_string());
        self.copied_at = Some(Instant::now());
    }

    /// True for a moment after a command was copied.
    pub fn copied(&self, now: Instant) -> bool {
        copy_feedback_active(self.copied_at, now)
    }
}

/// True when the input check passes, which is what the fix is for.
pub fn input_ready(checks: &[HealthCheck]) -> bool {
    checks
        .iter()
        .any(|check| check.id == "input" && check.status == HealthStatus::Ok)
}

pub fn can_start_fix(state: &FixState) -> bool {
    matches!(
        state,
        FixState::Idle | FixState::Cancelled | FixState::Failed(_)
    )
}

pub fn fix_state_for_outcome(outcome: Result<FixOutcome, String>) -> FixState {
    match outcome {
        Ok(FixOutcome::Done) => FixState::Restarting,
        Ok(FixOutcome::Cancelled) => FixState::Cancelled,
        Err(message) => FixState::Failed(message),
    }
}

/// After the restart: Succeeded when the input check passes. Otherwise the permission is
/// still missing, and the window asks for it again (Idle), since nothing failed to ask.
pub fn fix_state_after_restart(checks: &[HealthCheck]) -> FixState {
    if input_ready(checks) {
        FixState::Succeeded
    } else {
        FixState::Idle
    }
}

pub fn copy_feedback_active(copied_at: Option<Instant>, now: Instant) -> bool {
    copied_at.is_some_and(|at| now.duration_since(at) < COPIED_FEEDBACK_DURATION)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(id: &'static str, status: HealthStatus, detail: &str) -> HealthCheck {
        HealthCheck {
            id,
            status,
            title: id.to_string(),
            detail: detail.to_string(),
            fix: None,
        }
    }

    #[test]
    fn fix_can_start_only_from_idle_cancelled_or_failed() {
        assert!(can_start_fix(&FixState::Idle));
        assert!(can_start_fix(&FixState::Cancelled));
        assert!(can_start_fix(&FixState::Failed("x".to_string())));
        assert!(!can_start_fix(&FixState::WaitingForPermission));
        assert!(!can_start_fix(&FixState::Restarting));
        assert!(!can_start_fix(&FixState::Succeeded));
    }

    #[test]
    fn fix_outcomes_map_to_states() {
        assert_eq!(
            fix_state_for_outcome(Ok(FixOutcome::Done)),
            FixState::Restarting
        );
        assert_eq!(
            fix_state_for_outcome(Ok(FixOutcome::Cancelled)),
            FixState::Cancelled
        );
        assert_eq!(
            fix_state_for_outcome(Err("boom".to_string())),
            FixState::Failed("boom".to_string())
        );
    }

    #[test]
    fn restart_after_fix_succeeds_only_when_input_passes() {
        let ready = [check("input", HealthStatus::Ok, "")];
        let blocked = [check("input", HealthStatus::Action, "")];
        assert_eq!(fix_state_after_restart(&ready), FixState::Succeeded);
        assert_eq!(fix_state_after_restart(&blocked), FixState::Idle);
        assert!(input_ready(&ready));
        assert!(!input_ready(&[]));
    }

    #[test]
    fn copied_feedback_lasts_one_and_a_half_seconds() {
        let start = Instant::now();
        assert!(!copy_feedback_active(None, start));
        assert!(copy_feedback_active(
            Some(start),
            start + Duration::from_millis(1000)
        ));
        assert!(!copy_feedback_active(
            Some(start),
            start + Duration::from_millis(1500)
        ));
    }
}
