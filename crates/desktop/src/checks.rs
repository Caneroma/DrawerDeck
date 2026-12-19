//! Checks card: runs the host health checks off the UI thread, shows the
//! results worst first, and drives the Linux mouse and keyboard fix.
//!
//! The GUI thread only sends work to background threads and polls
//! `std::sync::mpsc` channels. Results from a run that started before a
//! restart are dropped by comparing generation numbers.

use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use deck_host::health::{
    FixOutcome, HealthCheck, HealthFix, HealthStatus, SystemProbe, apply_linux_input_fix,
    run_health_checks,
};
use eframe::egui::{self, Align, Color32, Layout, RichText};

use crate::host::HostInfo;
use crate::theme::{self, body, danger, muted, sans_medium, success, warning};
use crate::widgets::{
    Tone, card, micro_label, muted_wrapped, pill_button, remaining_column, section_title,
    status_dot, status_text, well_text_selectable,
};

const CHECK_INTERVAL: Duration = Duration::from_secs(30);
/// A run that has not reported after this long is abandoned, so a probe thread
/// that died cannot block later runs.
const STALE_RUN_AFTER: Duration = Duration::from_secs(10);
const COPIED_FEEDBACK_DURATION: Duration = Duration::from_millis(1500);

const READY_TO_PAIR: &str = "Ready to pair";
const WAITING_TEXT: &str = "Waiting for permission";
const RESTARTING_TEXT: &str = "Restarting Open Deck Host";
const INPUT_READY_TEXT: &str = "Mouse and keyboard control is ready.";
const CANCELLED_TEXT: &str = "Cancelled. Nothing was changed.";
const NOT_READY_TEXT: &str =
    "The check still needs attention. Log out and back in, then check again.";

/// State of the Linux mouse and keyboard fix shown on its check row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FixState {
    Idle,
    WaitingForPermission,
    /// The fix finished and Open Deck Host is starting again.
    Restarting,
    /// The input check passes after the restart.
    Succeeded,
    Cancelled,
    Failed(String),
}

/// What a row asked for during one frame.
#[derive(Debug, Default, PartialEq, Eq)]
enum RowAction {
    #[default]
    None,
    StartFix,
    CopyCommand(String),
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

    /// Draws the card. Nothing is drawn until the first results arrive.
    pub fn show(&mut self, ui: &mut egui::Ui, can_act: bool) {
        let Some(checks) = self.results.clone() else {
            return;
        };
        let copied = copy_feedback_active(self.copied_at, Instant::now());
        let fix = self.fix.clone();
        let mut action = RowAction::None;

        card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            if all_ok(&checks) {
                ready_line(ui, &fix);
                return;
            }
            ui.horizontal(|ui| {
                section_title(ui, "Checks");
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    micro_label(
                        ui,
                        summary_label(&checks),
                        status_color(worst_status(&checks)),
                    );
                });
            });
            for check in ordered_by_severity(&checks) {
                ui.add_space(10.0);
                ui.separator();
                ui.add_space(10.0);
                let row = check_row(ui, &check, &fix, can_act, copied);
                if row != RowAction::None {
                    action = row;
                }
            }
        });

        match action {
            RowAction::None => {}
            RowAction::StartFix => self.start_fix(ui.ctx()),
            RowAction::CopyCommand(command) => {
                ui.ctx().copy_text(command);
                self.copied_at = Some(Instant::now());
            }
        }
    }
}

fn ready_line(ui: &mut egui::Ui, fix: &FixState) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        status_dot(ui, success(), 4.0);
        ui.label(RichText::new(READY_TO_PAIR).size(15.0).color(theme::text()));
    });
    if *fix == FixState::Succeeded {
        ui.add_space(4.0);
        muted_wrapped(ui, INPUT_READY_TEXT);
    }
}

fn check_row(
    ui: &mut egui::Ui,
    check: &HealthCheck,
    fix: &FixState,
    can_act: bool,
    copied: bool,
) -> RowAction {
    let mut action = RowAction::None;
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 12.0;
        ui.vertical(|ui| {
            ui.add_space(6.0);
            status_dot(ui, status_color(check.status), 4.0);
        });
        remaining_column(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            ui.label(
                RichText::new(&check.title)
                    .font(sans_medium(15.0))
                    .color(theme::text()),
            );
            ui.add(
                egui::Label::new(
                    RichText::new(row_detail(&check.detail))
                        .size(13.0)
                        .color(muted()),
                )
                .wrap(),
            );
            match &check.fix {
                Some(HealthFix::CopyCommand(command)) => {
                    ui.add_space(4.0);
                    well_text_selectable(ui, command, body());
                    ui.add_space(4.0);
                    let label = if copied { "Copied" } else { "Copy command" };
                    if pill_button(ui, label, Tone::Quiet, egui::vec2(160.0, 38.0)).clicked() {
                        action = RowAction::CopyCommand(command.clone());
                    }
                }
                Some(HealthFix::EnableLinuxInput) => {
                    ui.add_space(4.0);
                    action = fix_controls(ui, fix, can_act);
                }
                None => {}
            }
        });
    });
    action
}

fn fix_controls(ui: &mut egui::Ui, fix: &FixState, can_act: bool) -> RowAction {
    let mut action = RowAction::None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 12.0;
        if can_act
            && can_start_fix(fix)
            && pill_button(ui, "Fix", Tone::Primary, egui::vec2(104.0, 40.0)).clicked()
        {
            action = RowAction::StartFix;
        }
        if let Some((text, color)) = fix_status_text(fix) {
            status_text(ui, &text, color);
        }
    });
    action
}

/// Severity rank used for ordering: higher is worse.
pub fn severity_rank(status: HealthStatus) -> u8 {
    match status {
        HealthStatus::Ok => 0,
        HealthStatus::Warn => 1,
        HealthStatus::Action => 2,
    }
}

/// Copies of `checks` with the worst status first. Equal severities keep
/// their original order.
pub fn ordered_by_severity(checks: &[HealthCheck]) -> Vec<HealthCheck> {
    let mut ordered = checks.to_vec();
    ordered.sort_by_key(|check| std::cmp::Reverse(severity_rank(check.status)));
    ordered
}

pub fn worst_status(checks: &[HealthCheck]) -> HealthStatus {
    checks
        .iter()
        .map(|check| check.status)
        .max_by_key(|status| severity_rank(*status))
        .unwrap_or(HealthStatus::Ok)
}

pub fn all_ok(checks: &[HealthCheck]) -> bool {
    checks.iter().all(|check| check.status == HealthStatus::Ok)
}

pub fn summary_label(checks: &[HealthCheck]) -> &'static str {
    match worst_status(checks) {
        HealthStatus::Action => "NEEDS ACTION",
        HealthStatus::Warn => "NEEDS ATTENTION",
        HealthStatus::Ok => "READY",
    }
}

pub fn status_color(status: HealthStatus) -> Color32 {
    match status {
        HealthStatus::Ok => success(),
        HealthStatus::Warn => warning(),
        HealthStatus::Action => danger(),
    }
}

/// Detail text on one row, with runs of whitespace (including line breaks)
/// collapsed to single spaces.
pub fn row_detail(detail: &str) -> String {
    detail.split_whitespace().collect::<Vec<_>>().join(" ")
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
    fn rows_are_ordered_worst_first_and_keep_equal_severities_in_order() {
        let checks = vec![
            check("network", HealthStatus::Ok, ""),
            check("input", HealthStatus::Action, ""),
            check("firewall", HealthStatus::Warn, ""),
            check("extra", HealthStatus::Warn, ""),
        ];
        let ids: Vec<&str> = ordered_by_severity(&checks)
            .iter()
            .map(|check| check.id)
            .collect();
        assert_eq!(ids, ["input", "firewall", "extra", "network"]);
    }

    #[test]
    fn worst_status_and_summary_follow_the_worst_row() {
        let ok = [check("a", HealthStatus::Ok, "")];
        let warn = [
            check("a", HealthStatus::Ok, ""),
            check("b", HealthStatus::Warn, ""),
        ];
        let action = [
            check("a", HealthStatus::Warn, ""),
            check("b", HealthStatus::Action, ""),
        ];
        assert!(all_ok(&ok));
        assert!(!all_ok(&warn));
        assert_eq!(worst_status(&ok), HealthStatus::Ok);
        assert_eq!(worst_status(&warn), HealthStatus::Warn);
        assert_eq!(worst_status(&action), HealthStatus::Action);
        assert_eq!(summary_label(&warn), "NEEDS ATTENTION");
        assert_eq!(summary_label(&action), "NEEDS ACTION");
        assert_eq!(summary_label(&ok), "READY");
    }

    #[test]
    fn status_colours_map_to_the_semantic_palette() {
        assert_eq!(status_color(HealthStatus::Ok), success());
        assert_eq!(status_color(HealthStatus::Warn), warning());
        assert_eq!(status_color(HealthStatus::Action), danger());
    }

    #[test]
    fn row_detail_collapses_whitespace_and_line_breaks() {
        assert_eq!(
            row_detail("  Run this command\n once   in a terminal.  "),
            "Run this command once in a terminal."
        );
        assert_eq!(row_detail(""), "");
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
            Some(("Restarting Open Deck Host".to_string(), muted()))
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
