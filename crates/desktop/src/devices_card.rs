//! Paired devices card: the phone list, the inline removal confirmations and
//! the short result lines. The app owns the state and applies the returned
//! action; the transitions live on `RemovalState` so they can be tested.

use std::time::Instant;

use eframe::egui::{self, Align, Align2, Key, Layout, RichText, Sense, Stroke, vec2};

use crate::device_model::{self, DeviceRow, POWER_CONTROLS_LABEL, SeenStatus};
use crate::helpers::PairedDevice;
use crate::theme::{self, danger, line, muted, sans_medium, sans_semibold, success, warning, well};
use crate::widgets::{
    Tone, card, count_badge, muted_wrapped, pill_button, section_title, status_dot,
};

const ROW_BUTTON_SIZE: (f32, f32) = (96.0, 34.0);
const ALL_BUTTON_SIZE: (f32, f32) = (120.0, 34.0);
/// "Remove all" is offered once two or more phones are paired.
const REMOVE_ALL_MIN_DEVICES: usize = 2;

#[derive(Default)]
pub struct DevicesState {
    pub devices: Vec<PairedDevice>,
    pub error: Option<String>,
    pub last_loaded: Option<Instant>,
    pub refresh_at: Option<Instant>,
    pub known_ids: Vec<String>,
    pub loaded_once: bool,
}

/// Removal UI state: which confirmation is open and the last results.
#[derive(Default)]
pub struct RemovalState {
    /// Device id whose row currently shows the inline confirmation.
    pub pending: Option<String>,
    /// Whether the header shows the confirmation for removing every phone.
    pub confirm_all: bool,
    /// Full line and time of the last successful removal, for the transient note.
    pub notice: Option<(String, Instant)>,
    /// Error from the last single-phone removal, in the danger colour.
    pub error: Option<String>,
    /// Error from the last remove-all, in the warning colour.
    pub all_error: Option<String>,
}

/// The one confirmation that is open at a time.
#[derive(Debug, PartialEq, Eq)]
pub enum Confirmation<'a> {
    Idle,
    Row(&'a str),
    All,
}

/// What the user asked for during one frame.
#[derive(Debug, PartialEq, Eq)]
pub enum DeviceAction {
    None,
    Ask(String),
    Cancel,
    Remove(String),
    AskAll,
    /// Remove the older copies of phones that are listed more than once.
    RemoveDuplicates,
    CancelAll,
    RemoveAll,
    /// Turn the power controls grant on or off for one device.
    SetPowerControls {
        device_id: String,
        enabled: bool,
    },
}

impl RemovalState {
    pub fn confirmation(&self) -> Confirmation<'_> {
        if self.confirm_all {
            Confirmation::All
        } else if let Some(id) = &self.pending {
            Confirmation::Row(id)
        } else {
            Confirmation::Idle
        }
    }

    /// Opens the confirmation for one row, closing a remove-all confirmation.
    pub fn ask_row(&mut self, device_id: String) {
        self.pending = Some(device_id);
        self.confirm_all = false;
        self.error = None;
    }

    /// Closes a row confirmation. Leaves a remove-all confirmation open.
    pub fn cancel_row(&mut self) {
        self.pending = None;
    }

    /// Opens the remove-all confirmation, closing a row confirmation.
    pub fn ask_all(&mut self) {
        self.pending = None;
        self.confirm_all = true;
        self.all_error = None;
    }

    /// Closes the remove-all confirmation. Leaves a row confirmation open.
    pub fn cancel_all(&mut self) {
        self.confirm_all = false;
    }

    /// A single phone was removed.
    pub fn row_removed(&mut self, name: &str, now: Instant) {
        self.pending = None;
        self.error = None;
        self.notice = Some((removed_notice(name), now));
    }

    /// A single phone could not be removed. The list is left as it was.
    pub fn row_failed(&mut self, message: String) {
        self.pending = None;
        self.notice = None;
        self.error = Some(message);
    }

    /// Every phone was removed.
    pub fn all_removed(&mut self, count: usize, now: Instant) {
        self.confirm_all = false;
        self.all_error = None;
        self.notice = Some((removed_all_notice(count), now));
    }

    /// Removing every phone failed. The list is left as it was.
    pub fn all_failed(&mut self, message: String) {
        self.confirm_all = false;
        self.notice = None;
        self.all_error = Some(message);
    }

    /// Drops an open remove-all confirmation once fewer than two phones remain.
    pub fn fit_to_device_count(&mut self, device_count: usize) {
        if device_count < REMOVE_ALL_MIN_DEVICES {
            self.confirm_all = false;
        }
    }
}

/// Phone count with the right noun: "1 phone", "2 phones".
pub fn phone_count_text(count: usize) -> String {
    if count == 1 {
        "1 phone".to_string()
    } else {
        format!("{count} phones")
    }
}

/// Confirmation text for one row. The name is already sanitised.
pub fn removal_prompt(name: &str) -> String {
    format!("Remove {name}?")
}

/// Transient line shown after a phone is removed.
pub fn removed_notice(name: &str) -> String {
    format!("Removed {name}")
}

/// Confirmation text for removing every phone.
pub fn removal_all_prompt(count: usize) -> String {
    format!("Remove all {}?", phone_count_text(count))
}

/// Transient line shown after every phone is removed.
pub fn removed_all_notice(count: usize) -> String {
    format!("Removed {}", phone_count_text(count))
}

/// Draws the card and reports the action requested by the user, if any.
pub fn show(
    ui: &mut egui::Ui,
    devices: &DevicesState,
    removal: &RemovalState,
    just_paired: Option<&str>,
    now_ms: u64,
) -> DeviceAction {
    let mut action = DeviceAction::None;
    let confirmation = removal.confirmation();
    let count = devices.devices.len();
    let escape_pressed = matches!(confirmation, Confirmation::All)
        && ui.input(|input| input.key_pressed(Key::Escape));
    card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            section_title(ui, "Phones paired");
            if count > 0 {
                count_badge(ui, count);
            }
            if count >= REMOVE_ALL_MIN_DEVICES && !matches!(confirmation, Confirmation::All) {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let (width, height) = ALL_BUTTON_SIZE;
                    if pill_button(ui, "Remove all", Tone::Quiet, vec2(width, height)).clicked() {
                        action = DeviceAction::AskAll;
                    }
                });
            }
        });
        muted_wrapped(
            ui,
            "Phones that can open this PC. Remove one to stop it connecting.",
        );
        if let Some(name) = just_paired {
            ui.label(
                RichText::new(format!("Paired {name}"))
                    .font(sans_semibold(13.0))
                    .color(success()),
            );
        }
        if matches!(confirmation, Confirmation::All) && count >= REMOVE_ALL_MIN_DEVICES {
            let row = remove_all_confirm(ui, count);
            if row != DeviceAction::None {
                action = row;
            }
        }
        if let Some((line, _)) = &removal.notice {
            ui.label(RichText::new(line).size(13.0).color(success()));
        }
        if let Some(error) = &removal.all_error {
            ui.add(egui::Label::new(RichText::new(error).size(12.5).color(warning())).wrap());
        }
        if let Some(error) = &removal.error {
            ui.add(egui::Label::new(RichText::new(error).size(12.5).color(danger())).wrap());
        }
        if let Some(error) = &devices.error {
            ui.add(
                egui::Label::new(
                    RichText::new(format!("Couldn't read paired devices: {error}"))
                        .size(12.5)
                        .color(danger()),
                )
                .wrap(),
            );
        }
        if let Some(sentence) = device_model::duplicate_sentence(&devices.devices) {
            ui.add_space(8.0);
            if duplicates_banner(ui, &sentence) {
                action = DeviceAction::RemoveDuplicates;
            }
        }
        if devices.devices.is_empty() {
            if devices.error.is_none() {
                muted_wrapped(ui, "No phones paired yet.");
            }
        } else {
            for device in &devices.devices {
                let confirming = matches!(
                    confirmation,
                    Confirmation::Row(id) if id == device.id.as_str()
                );
                let row = device_row(ui, device, now_ms, confirming);
                if row != DeviceAction::None {
                    action = row;
                }
            }
        }
    });
    if escape_pressed && action == DeviceAction::None {
        action = DeviceAction::CancelAll;
    }
    action
}

/// The inline confirmation that replaces the header action.
fn remove_all_confirm(ui: &mut egui::Ui, count: usize) -> DeviceAction {
    let mut action = DeviceAction::None;
    let (width, height) = ALL_BUTTON_SIZE;
    ui.horizontal(|ui| {
        ui.add(
            egui::Label::new(
                RichText::new(removal_all_prompt(count))
                    .size(14.0)
                    .color(theme::text()),
            )
            .truncate(),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if pill_button(ui, "Remove all", Tone::Danger, vec2(width, height)).clicked() {
                action = DeviceAction::RemoveAll;
            }
            if pill_button(ui, "Cancel", Tone::Quiet, vec2(ROW_BUTTON_SIZE.0, height)).clicked() {
                action = DeviceAction::CancelAll;
            }
        });
    });
    action
}

/// The calm note about older copies. Returns true when its button is pressed.
fn duplicates_banner(ui: &mut egui::Ui, sentence: &str) -> bool {
    let mut pressed = false;
    egui::Frame::NONE
        .fill(well())
        .stroke(Stroke::new(1.0, line()))
        .corner_radius(egui::CornerRadius::same(12))
        .inner_margin(egui::Margin::same(12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.add(
                egui::Label::new(RichText::new(sentence).size(13.5).color(theme::text())).wrap(),
            );
            ui.add_space(8.0);
            if pill_button(ui, "Remove them", Tone::Quiet, vec2(140.0, 36.0)).clicked() {
                pressed = true;
            }
        });
    pressed
}

/// A round badge with the phone's first letter.
fn initial_badge(ui: &mut egui::Ui, initial: char) {
    let side = 30.0;
    let (rect, _) = ui.allocate_exact_size(vec2(side, side), Sense::hover());
    let painter = ui.painter();
    painter.circle_filled(rect.center(), side * 0.5, theme::raised());
    painter.circle_stroke(rect.center(), side * 0.5 - 0.5, Stroke::new(1.0, line()));
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        initial.to_string(),
        theme::display(14.0),
        theme::text(),
    );
}

/// The status under a phone's name: a dot and "seen just now", or "last seen ...".
fn status_line(ui: &mut egui::Ui, status: &SeenStatus) {
    let Some(text) = device_model::status_line(status) else {
        return;
    };
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        if *status == SeenStatus::Online {
            status_dot(ui, success(), 3.0);
            ui.label(RichText::new(text).size(12.5).color(success()));
        } else {
            ui.label(RichText::new(text).size(12.5).color(muted()));
        }
    });
}

fn device_row(
    ui: &mut egui::Ui,
    device: &PairedDevice,
    now_ms: u64,
    confirming: bool,
) -> DeviceAction {
    let mut action = DeviceAction::None;
    let (width, height) = ROW_BUTTON_SIZE;
    let row: DeviceRow = device_model::device_row(device, now_ms);
    ui.horizontal(|ui| {
        initial_badge(ui, row.initial);
        if confirming {
            ui.add(
                egui::Label::new(
                    RichText::new(removal_prompt(&device.name))
                        .size(14.0)
                        .color(theme::text()),
                )
                .truncate(),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if pill_button(ui, "Remove", Tone::Danger, vec2(width, height)).clicked() {
                    action = DeviceAction::Remove(device.id.clone());
                }
                if pill_button(ui, "Cancel", Tone::Quiet, vec2(width, height)).clicked() {
                    action = DeviceAction::Cancel;
                }
            });
        } else {
            ui.vertical(|ui| {
                ui.add(
                    egui::Label::new(
                        RichText::new(&row.name)
                            .font(sans_medium(14.0))
                            .color(theme::text()),
                    )
                    .truncate(),
                );
                status_line(ui, &row.status);
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if pill_button(ui, "Remove", Tone::Quiet, vec2(width, height)).clicked() {
                    action = DeviceAction::Ask(device.id.clone());
                }
                let mut enabled = row.power_controls;
                if crate::switch::switch(ui, POWER_CONTROLS_LABEL, &mut enabled) {
                    action = DeviceAction::SetPowerControls {
                        device_id: device.id.clone(),
                        enabled,
                    };
                }
                ui.label(
                    RichText::new(POWER_CONTROLS_LABEL)
                        .size(13.0)
                        .color(theme::body()),
                );
            });
        }
    });
    action
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at() -> Instant {
        Instant::now()
    }

    #[test]
    fn confirmation_and_notice_copy_uses_the_device_name() {
        assert_eq!(removal_prompt("Pixel 9"), "Remove Pixel 9?");
        assert_eq!(removed_notice("Pixel 9"), "Removed Pixel 9");
    }

    #[test]
    fn phone_count_text_pluralises() {
        assert_eq!(phone_count_text(0), "0 phones");
        assert_eq!(phone_count_text(1), "1 phone");
        assert_eq!(phone_count_text(2), "2 phones");
        assert_eq!(phone_count_text(40), "40 phones");
    }

    #[test]
    fn remove_all_copy_pluralises() {
        assert_eq!(removal_all_prompt(3), "Remove all 3 phones?");
        assert_eq!(removal_all_prompt(1), "Remove all 1 phone?");
        assert_eq!(removed_all_notice(3), "Removed 3 phones");
        assert_eq!(removed_all_notice(1), "Removed 1 phone");
    }

    #[test]
    fn idle_opens_a_row_confirmation() {
        let mut state = RemovalState::default();
        assert_eq!(state.confirmation(), Confirmation::Idle);
        state.ask_row("a".into());
        assert_eq!(state.confirmation(), Confirmation::Row("a"));
    }

    #[test]
    fn asking_another_row_moves_the_confirmation() {
        let mut state = RemovalState::default();
        state.ask_row("a".into());
        state.ask_row("b".into());
        assert_eq!(state.confirmation(), Confirmation::Row("b"));
    }

    #[test]
    fn cancelling_a_row_returns_to_idle() {
        let mut state = RemovalState::default();
        state.ask_row("a".into());
        state.cancel_row();
        assert_eq!(state.confirmation(), Confirmation::Idle);
    }

    #[test]
    fn cancelling_a_row_leaves_remove_all_open() {
        let mut state = RemovalState::default();
        state.ask_all();
        state.cancel_row();
        assert_eq!(state.confirmation(), Confirmation::All);
    }

    #[test]
    fn idle_opens_the_remove_all_confirmation() {
        let mut state = RemovalState::default();
        state.ask_all();
        assert_eq!(state.confirmation(), Confirmation::All);
    }

    #[test]
    fn opening_remove_all_cancels_a_pending_row_confirmation() {
        let mut state = RemovalState::default();
        state.ask_row("a".into());
        state.ask_all();
        assert_eq!(state.confirmation(), Confirmation::All);
        assert_eq!(state.pending, None);
    }

    #[test]
    fn opening_a_row_cancels_a_pending_remove_all_confirmation() {
        let mut state = RemovalState::default();
        state.ask_all();
        state.ask_row("a".into());
        assert_eq!(state.confirmation(), Confirmation::Row("a"));
        assert!(!state.confirm_all);
    }

    #[test]
    fn cancelling_remove_all_returns_to_idle() {
        let mut state = RemovalState::default();
        state.ask_all();
        state.cancel_all();
        assert_eq!(state.confirmation(), Confirmation::Idle);
    }

    #[test]
    fn cancelling_remove_all_leaves_a_row_confirmation_open() {
        let mut state = RemovalState::default();
        state.ask_row("a".into());
        state.cancel_all();
        assert_eq!(state.confirmation(), Confirmation::Row("a"));
    }

    #[test]
    fn asking_remove_all_twice_stays_on_remove_all() {
        let mut state = RemovalState::default();
        state.ask_all();
        state.ask_all();
        assert_eq!(state.confirmation(), Confirmation::All);
    }

    #[test]
    fn opening_a_confirmation_clears_the_matching_error_only() {
        let mut state = RemovalState {
            error: Some("row failed".into()),
            all_error: Some("all failed".into()),
            ..RemovalState::default()
        };
        state.ask_all();
        assert_eq!(state.error.as_deref(), Some("row failed"));
        assert_eq!(state.all_error, None);

        state.ask_row("a".into());
        assert_eq!(state.error, None);
    }

    #[test]
    fn row_removed_closes_the_row_and_shows_the_name() {
        let mut state = RemovalState::default();
        state.ask_row("a".into());
        state.row_removed("Pixel 9", at());
        assert_eq!(state.confirmation(), Confirmation::Idle);
        assert_eq!(
            state.notice.as_ref().map(|(line, _)| line.as_str()),
            Some("Removed Pixel 9")
        );
        assert_eq!(state.error, None);
    }

    #[test]
    fn row_failed_keeps_the_error_and_drops_the_notice() {
        let mut state = RemovalState {
            notice: Some(("Removed Old".into(), at())),
            ..RemovalState::default()
        };
        state.ask_row("a".into());
        state.row_failed("Couldn't remove Pixel 9: disk full".into());
        assert_eq!(state.confirmation(), Confirmation::Idle);
        assert!(state.notice.is_none());
        assert_eq!(
            state.error.as_deref(),
            Some("Couldn't remove Pixel 9: disk full")
        );
    }

    #[test]
    fn all_removed_closes_remove_all_and_shows_the_count() {
        let mut state = RemovalState::default();
        state.ask_all();
        state.all_removed(2, at());
        assert_eq!(state.confirmation(), Confirmation::Idle);
        assert_eq!(
            state.notice.as_ref().map(|(line, _)| line.as_str()),
            Some("Removed 2 phones")
        );
        assert_eq!(state.all_error, None);
    }

    #[test]
    fn all_removed_with_one_phone_uses_the_singular() {
        let mut state = RemovalState::default();
        state.all_removed(1, at());
        assert_eq!(
            state.notice.as_ref().map(|(line, _)| line.as_str()),
            Some("Removed 1 phone")
        );
    }

    #[test]
    fn all_failed_closes_remove_all_and_keeps_the_error() {
        let mut state = RemovalState {
            notice: Some(("Removed Old".into(), at())),
            ..RemovalState::default()
        };
        state.ask_all();
        state.all_failed("Couldn't remove the phones: disk full".into());
        assert_eq!(state.confirmation(), Confirmation::Idle);
        assert!(state.notice.is_none());
        assert_eq!(
            state.all_error.as_deref(),
            Some("Couldn't remove the phones: disk full")
        );
        assert_eq!(state.error, None);
    }

    #[test]
    fn remove_all_confirmation_closes_when_fewer_than_two_phones_remain() {
        let mut state = RemovalState::default();
        state.ask_all();
        state.fit_to_device_count(1);
        assert_eq!(state.confirmation(), Confirmation::Idle);

        state.ask_all();
        state.fit_to_device_count(0);
        assert_eq!(state.confirmation(), Confirmation::Idle);
    }

    #[test]
    fn remove_all_confirmation_stays_open_with_two_or_more_phones() {
        let mut state = RemovalState::default();
        state.ask_all();
        state.fit_to_device_count(2);
        assert_eq!(state.confirmation(), Confirmation::All);
    }

    #[test]
    fn fitting_the_device_count_never_touches_a_row_confirmation() {
        let mut state = RemovalState::default();
        state.ask_row("a".into());
        state.fit_to_device_count(0);
        assert_eq!(state.confirmation(), Confirmation::Row("a"));
    }
}
