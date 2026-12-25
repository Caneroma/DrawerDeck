//! The Devices section: the Add a
//! device card on the left, and "Your devices" on the right with the waiting
//! request on top. The app owns the state and applies what this returns; the
//! transitions of the Remove confirmation live on `RemovalState` so they can be tested.

pub mod connect;
pub mod list;
pub mod request;
pub mod zoom;

use std::time::Instant;

use eframe::egui::{self, RichText};

use crate::helpers::PairedDevice;
use crate::look::colors::{CONNECTED, SOFT, TEXT};
use crate::look::fonts;

#[derive(Default)]
pub struct DevicesState {
    pub devices: Vec<PairedDevice>,
    pub error: Option<String>,
    pub last_loaded: Option<Instant>,
    pub refresh_at: Option<Instant>,
}

/// Removal state: which row asks for its confirmation, and the last results.
#[derive(Default)]
pub struct RemovalState {
    /// Device id whose row currently asks "Remove ...?".
    pub pending: Option<String>,
    /// Full line and time of the last successful removal, for the transient note.
    pub notice: Option<(String, Instant)>,
    /// Error from the last removal, in the danger colour.
    pub error: Option<String>,
}

/// What the user asked for during one frame.
#[derive(Debug, PartialEq, Eq)]
pub enum DeviceAction {
    None,
    Ask(String),
    Cancel,
    Remove(String),
}

impl RemovalState {
    /// Opens the confirmation for one row.
    pub fn ask_row(&mut self, device_id: String) {
        self.pending = Some(device_id);
        self.error = None;
    }

    /// Closes the row's confirmation.
    pub fn cancel_row(&mut self) {
        self.pending = None;
    }

    /// A phone was removed.
    pub fn row_removed(&mut self, name: &str, now: Instant) {
        self.pending = None;
        self.error = None;
        self.notice = Some((removed_notice(name), now));
    }

    /// A phone could not be removed. The list is left as it was.
    pub fn row_failed(&mut self, message: String) {
        self.pending = None;
        self.notice = None;
        self.error = Some(message);
    }
}

/// Transient line shown after a phone is removed.
pub fn removed_notice(name: &str) -> String {
    format!("Removed {name}")
}

/// The question on a row that asks for its removal.
pub fn removal_prompt(name: &str) -> String {
    format!("Remove {name}? It has to be connected again.")
}

/// The heading of "Your devices". The waiting request comes right under it, so
/// that it stays where it is while the notices below change.
pub fn your_devices_heading(ui: &mut egui::Ui) {
    ui.label(
        RichText::new("Your devices")
            .font(fonts::medium(19.0))
            .color(TEXT),
    );
    ui.add_space(8.0);
}

/// The notices under the request: the last removal, and its error.
pub fn your_devices_notices(ui: &mut egui::Ui, removal: &RemovalState) {
    if let Some((line, _)) = &removal.notice {
        ui.label(RichText::new(line).font(fonts::text(13.0)).color(CONNECTED));
        ui.add_space(6.0);
    }
    if let Some(error) = &removal.error {
        ui.add(
            egui::Label::new(
                RichText::new(error)
                    .font(fonts::text(13.0))
                    .color(crate::theme::danger()),
            )
            .wrap(),
        );
        ui.add_space(6.0);
    }
}

/// One row per phone, each with its own question while it asks for its removal.
/// Returns the action of the row pressed, if any.
pub fn device_rows(
    ui: &mut egui::Ui,
    devices: &DevicesState,
    removal: &RemovalState,
    now_ms: u64,
) -> DeviceAction {
    if let Some(error) = &devices.error {
        ui.add(
            egui::Label::new(
                RichText::new(format!("Couldn't read paired devices: {error}"))
                    .font(fonts::text(13.0))
                    .color(crate::theme::danger()),
            )
            .wrap(),
        );
    }
    if devices.devices.is_empty() {
        if devices.error.is_none() {
            ui.label(
                RichText::new("No device yet. Scan the code with your phone.")
                    .font(fonts::text(15.0))
                    .color(SOFT),
            );
        }
        return DeviceAction::None;
    }
    let mut action = DeviceAction::None;
    for device in &devices.devices {
        let confirming = removal.pending.as_deref() == Some(device.id.as_str());
        let row = list::device_row(ui, device, now_ms, confirming);
        if row != DeviceAction::None {
            action = row;
        }
        ui.add_space(10.0);
    }
    action
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at() -> Instant {
        Instant::now()
    }

    #[test]
    fn asking_for_a_row_then_cancelling_returns_to_idle() {
        let mut removal = RemovalState::default();
        removal.ask_row("a".into());
        assert_eq!(removal.pending.as_deref(), Some("a"));
        removal.cancel_row();
        assert_eq!(removal.pending, None);
    }

    #[test]
    fn asking_another_row_moves_the_question() {
        let mut removal = RemovalState::default();
        removal.ask_row("a".into());
        removal.ask_row("b".into());
        assert_eq!(removal.pending.as_deref(), Some("b"));
    }

    #[test]
    fn a_removed_phone_closes_its_question_and_shows_its_name() {
        let mut removal = RemovalState::default();
        removal.ask_row("a".into());
        removal.row_removed("iPad", at());
        assert_eq!(removal.pending, None);
        assert_eq!(
            removal.notice.as_ref().map(|(line, _)| line.as_str()),
            Some("Removed iPad")
        );
    }

    #[test]
    fn a_failed_removal_keeps_its_error_and_drops_the_notice() {
        let mut removal = RemovalState::default();
        removal.row_removed("Pixel 9", at());
        removal.ask_row("a".into());
        removal.row_failed("Couldn't remove iPad: disk full".into());
        assert_eq!(removal.pending, None);
        assert_eq!(removal.notice, None);
        assert_eq!(
            removal.error.as_deref(),
            Some("Couldn't remove iPad: disk full")
        );
    }

    #[test]
    fn the_question_names_the_phone_and_says_it_has_to_connect_again() {
        assert_eq!(
            removal_prompt("iPad"),
            "Remove iPad? It has to be connected again."
        );
        assert_eq!(removed_notice("iPad"), "Removed iPad");
    }
}
