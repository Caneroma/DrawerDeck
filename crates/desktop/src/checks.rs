//! Checks state: runs the host health checks off the UI thread, keeps the
//! latest results for the Checks banner, and drives the Linux mouse and keyboard fix.
//!
//! The GUI thread only sends work to background threads and polls
//! `std::sync::mpsc` channels. Results from a run that started before a
//! restart are dropped by comparing generation numbers.

use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use deck_host::health::{
    FixOutcome, HealthCheck, HealthStatus, SystemProbe, apply_linux_input_fix, run_health_checks,
};
use eframe::egui::{self, Color32};

use crate::checks_banner::{BannerAction, NETWORK_HEADLINE, problems, show as show_banner};
use crate::host::HostInfo;
use crate::theme::{danger, muted, success};

const CHECK_INTERVAL: Duration = Duration::from_secs(30);
/// A run that has not reported after this long is abandoned, so a probe thread
/// that died cannot block later runs.
const STALE_RUN_AFTER: Duration = Duration::from_secs(10);
const COPIED_FEEDBACK_DURATION: Duration = Duration::from_millis(1500);

const WAITING_TEXT: &str = "Waiting for permission";
const RESTARTING_TEXT: &str = "Restarting Open Deck";
const INPUT_READY_TEXT: &str = "Mouse and keyboard control is ready.";
const CANCELLED_TEXT: &str = "Cancelled. Nothing was changed.";
const NOT_READY_TEXT: &str =
    "The check still needs attention. Log out and back in, then check again.";

/// State of the Linux mouse and keyboard fix shown on its check row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FixState {
    Idle,
    WaitingForPermission,
    /// The fix finished and Open Deck is starting again.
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

    /// Applies finished fix and check results, starts due runs and schedules
    /// the next repaint. Returns true when the fix finished and the host must
    /// restart the same way Retry does.
    pub fn update(&mut self, ctx: &egui::Context, info: Option<&HostInfo>, now: Instant) -> bool {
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
            self.run(ctx, info, now);
        }
        if let Some(at) = self.next_run_at
            && info.is_some()
        {
            ctx.request_repaint_after(at.saturating_duration_since(now));
        }
        false
    }

    fn run(&mut self, ctx: &egui::Context, info: &HostInfo, now: Instant) {
        if self.in_flight || self.fix == FixState::WaitingForPermission {
            return;
        }
        self.in_flight = true;
        self.in_flight_since = Some(now);
        self.next_run_at = Some(now + CHECK_INTERVAL);
        let generation = self.generation;
        let tx = self.results_tx.clone();
        let ctx = ctx.clone();
        let probe = SystemProbe::new(info.bind);
        let (port, dev) = (info.port, info.dev);
        let spawned = std::thread::Builder::new()
            .name("deck-health-checks".to_string())
            .spawn(move || {
                let checks = run_health_checks(&probe, port, dev);
                let _ = tx.send((generation, checks));
                ctx.request_repaint();
            });
        if spawned.is_err() {
            self.in_flight = false;
            self.in_flight_since = None;
        }
    }

    fn start_fix(&mut self, ctx: &egui::Context) {
        if !can_start_fix(&self.fix) {
            return;
        }
        self.fix = FixState::WaitingForPermission;
        // A check run that is still in flight predates the fix and is dropped.
        self.generation += 1;
        self.in_flight = false;
        self.in_flight_since = None;
        let tx = self.fix_tx.clone();
        let ctx = ctx.clone();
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
                ctx.request_repaint();
            });
        if spawned.is_err() {
            self.fix = FixState::Failed("Couldn't start the permission request.".to_string());
        }
    }

    /// True when a finished check run has a problem that needs action.
    /// `show_network` as in `show`: a network problem that is not shown does not count.
    pub fn needs_attention(&self, show_network: bool) -> bool {
        self.results.as_ref().is_some_and(|checks| {
            checks.iter().any(|check| {
                check.status != HealthStatus::Ok && (show_network || check.id != "network")
            })
        })
    }

    /// Draws the Checks banner when something needs action. Nothing is drawn
    /// while every check passes or before the first run finishes.
    /// `show_network` is false unless the host has no LAN address and is not in
    /// dev mode: the network problem is then not a real problem for the user.
    pub fn show(&mut self, ui: &mut egui::Ui, loopback: bool, show_network: bool) {
        let Some(checks) = self.results.as_ref() else {
            return;
        };
        let found: Vec<_> = problems(checks, loopback)
            .into_iter()
            .filter(|problem| show_network || problem.headline != NETWORK_HEADLINE)
            .collect();
        if found.is_empty() {
            return;
        }
        let copied = copy_feedback_active(self.copied_at, Instant::now());
        let fix_text = fix_status_text(&self.fix);
        match show_banner(ui, &found, fix_text, copied) {
            None => {}
            Some(BannerAction::StartFix) => self.start_fix(ui.ctx()),
            Some(BannerAction::CopyCommand(command)) => {
                ui.ctx().copy_text(command);
                self.copied_at = Some(Instant::now());
            }
        }
    }
}

/// Detail text on one row, with runs of whitespace (including line breaks)
/// collapsed to single spaces.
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

pub fn fix_state_after_restart(checks: &[HealthCheck]) -> FixState {
    if input_ready(checks) {
        FixState::Succeeded
    } else {
        FixState::Failed(NOT_READY_TEXT.to_string())
    }
}

/// Text and colour for the fix status line, or `None` when there is nothing to say.
pub fn fix_status_text(state: &FixState) -> Option<(String, Color32)> {
    match state {
        FixState::Idle => None,
        FixState::WaitingForPermission => Some((WAITING_TEXT.to_string(), muted())),
        FixState::Restarting => Some((RESTARTING_TEXT.to_string(), muted())),
        FixState::Succeeded => Some((INPUT_READY_TEXT.to_string(), success())),
        FixState::Cancelled => Some((CANCELLED_TEXT.to_string(), muted())),
        FixState::Failed(message) => Some((message.clone(), danger())),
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
        assert_eq!(
            fix_state_after_restart(&blocked),
            FixState::Failed(NOT_READY_TEXT.to_string())
        );
        assert!(input_ready(&ready));
        assert!(!input_ready(&[]));
    }

    #[test]
    fn fix_status_lines_use_the_agreed_copy() {
        assert_eq!(fix_status_text(&FixState::Idle), None);
        assert_eq!(
            fix_status_text(&FixState::WaitingForPermission),
            Some(("Waiting for permission".to_string(), muted()))
        );
        assert_eq!(
            fix_status_text(&FixState::Restarting),
            Some(("Restarting Open Deck".to_string(), muted()))
        );
        assert_eq!(
            fix_status_text(&FixState::Succeeded),
            Some((
                "Mouse and keyboard control is ready.".to_string(),
                success()
            ))
        );
        assert_eq!(
            fix_status_text(&FixState::Cancelled),
            Some(("Cancelled. Nothing was changed.".to_string(), muted()))
        );
        assert_eq!(
            fix_status_text(&FixState::Failed("Nope.".to_string())),
            Some(("Nope.".to_string(), danger()))
        );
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
