//! Settings card: keep running when the window closes, and start at sign-in.
//!
//! Each switch applies immediately. The start-at-login switch only changes
//! once the sign-in entry has been written, so a failure leaves it where it
//! was and shows the reason inline.

use std::path::{Path, PathBuf};

use eframe::egui::{
    self, Align, Color32, CornerRadius, CursorIcon, Layout, Rect, RichText, Sense, Stroke,
    StrokeKind, pos2, vec2,
};

use crate::autostart;
use crate::settings::{self, DesktopSettings};
use crate::theme::{AMBER, CREAM, INK, LIME, LINE_STRONG, MUTED, RAISED};
use crate::widgets::{card, section_title};

pub const KEEP_RUNNING_LABEL: &str = "Keep running when I close the window";
pub const START_AT_LOGIN_LABEL: &str = "Start Deck Host when I sign in";

const SWITCH_WIDTH: f32 = 46.0;
const SWITCH_HEIGHT: f32 = 26.0;
const SWITCH_PADDING: f32 = 3.0;
const SWITCH_ANIMATION_SECS: f32 = 0.14;
const ROW_GAP: f32 = 14.0;

pub struct SettingsCard {
    data_dir: PathBuf,
    settings: DesktopSettings,
    error: Option<String>,
}

impl SettingsCard {
    /// Load the saved values. Start-at-login follows the real sign-in entry, so
    /// the switch is right even if the entry was removed by hand.
    pub fn load(data_dir: &Path) -> Self {
        let mut settings = settings::load(data_dir);
        if let Ok(enabled) = autostart::is_enabled() {
            settings.start_at_login = enabled;
        }
        Self {
            data_dir: data_dir.to_path_buf(),
            settings,
            error: None,
        }
    }

    pub fn keep_running_on_close(&self) -> bool {
        self.settings.keep_running_on_close
    }

    pub fn show(&mut self, ui: &mut egui::Ui) {
        card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            section_title(ui, "Settings");
            ui.add_space(12.0);

            let mut keep_running = self.settings.keep_running_on_close;
            if switch_row(
                ui,
                KEEP_RUNNING_LABEL,
                "Closing the window hides it and keeps the phone connection. Quit Deck Host stops it.",
                &mut keep_running,
            ) {
                self.set_keep_running(keep_running);
            }

            ui.add_space(14.0);
            let mut start_at_login = self.settings.start_at_login;
            if switch_row(
                ui,
                START_AT_LOGIN_LABEL,
                "Deck Host opens minimised when you sign in.",
                &mut start_at_login,
            ) {
                self.set_start_at_login(start_at_login);
            }

            if let Some(error) = &self.error {
                ui.add_space(12.0);
                ui.add(
                    egui::Label::new(RichText::new(error).size(12.5).color(AMBER)).wrap(),
                );
            }
        });
    }

    fn set_keep_running(&mut self, value: bool) {
        self.settings.keep_running_on_close = value;
        self.persist();
    }

    fn set_start_at_login(&mut self, value: bool) {
        match autostart::set_enabled(value) {
            Ok(()) => {
                self.settings.start_at_login = value;
                self.persist();
            }
            Err(error) => {
                self.error = Some(format!("Couldn't change start at login. {error}"));
            }
        }
    }

    fn persist(&mut self) {
        self.error = settings::save(&self.data_dir, &self.settings).err();
    }
}

/// One label, one detail line and a switch on the right. Returns true when the
/// user flipped the switch; `value` already holds the new state then.
fn switch_row(ui: &mut egui::Ui, label: &str, detail: &str, value: &mut bool) -> bool {
    let mut changed = false;
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = ROW_GAP;
        let column_width = (ui.available_width() - SWITCH_WIDTH - ROW_GAP).max(120.0);
        ui.allocate_ui_with_layout(
            vec2(column_width, 0.0),
            Layout::top_down(Align::LEFT),
            |ui| {
                ui.set_max_width(column_width);
                ui.spacing_mut().item_spacing.y = 3.0;
                let label_response = ui.add(
                    egui::Label::new(RichText::new(label).size(15.0).color(CREAM))
                        .wrap()
                        .sense(Sense::click()),
                );
                ui.add(egui::Label::new(RichText::new(detail).size(13.0).color(MUTED)).wrap());
                if label_response.clicked() {
                    *value = !*value;
                    changed = true;
                }
            },
        );
        ui.vertical(|ui| {
            ui.add_space(2.0);
            if switch(ui, label, value) {
                changed = true;
            }
        });
    });
    changed
}

/// Painted switch: lime track with an ink knob when on, outlined track with a
/// muted knob when off. It presses to 0.97 scale and takes the lime focus ring.
fn switch(ui: &mut egui::Ui, label: &str, value: &mut bool) -> bool {
    let (rect, response) =
        ui.allocate_exact_size(vec2(SWITCH_WIDTH, SWITCH_HEIGHT), Sense::click());
    let mut changed = false;
    if response.clicked() {
        *value = !*value;
        changed = true;
    }
    let state = *value;
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, state, label));

    let progress = ui
        .ctx()
        .animate_bool_with_time(response.id, state, SWITCH_ANIMATION_SECS);
    let scale = if response.is_pointer_button_down_on() {
        0.97
    } else {
        1.0
    };
    let track = Rect::from_center_size(rect.center(), rect.size() * scale);
    let radius = CornerRadius::same((SWITCH_HEIGHT * 0.5).round() as u8);
    let painter = ui.painter();
    painter.rect_filled(track, radius, mix(RAISED, LIME, progress));
    painter.rect_stroke(
        track,
        radius,
        Stroke::new(1.0, mix(LINE_STRONG, LIME, progress)),
        StrokeKind::Inside,
    );

    let knob = SWITCH_HEIGHT - 2.0 * SWITCH_PADDING;
    let left = track.left() + SWITCH_PADDING + knob * 0.5;
    let right = track.right() - SWITCH_PADDING - knob * 0.5;
    let knob_x = left + (right - left) * progress;
    painter.circle_filled(
        pos2(knob_x, track.center().y),
        knob * 0.5,
        mix(MUTED, INK, progress),
    );

    if response.has_focus() {
        painter.rect_stroke(
            rect.expand(3.0),
            CornerRadius::same((SWITCH_HEIGHT * 0.5 + 3.0).round() as u8),
            Stroke::new(1.5, LIME),
            StrokeKind::Outside,
        );
    }
    response.on_hover_cursor(CursorIcon::PointingHand);
    changed
}

/// Straight-line blend between two colours; `t` is clamped to 0..=1.
fn mix(from: Color32, to: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let channel = |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * t).round() as u8;
    Color32::from_rgb(
        channel(from.r(), to.r()),
        channel(from.g(), to.g()),
        channel(from.b(), to.b()),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mix_returns_the_ends_and_a_midpoint() {
        assert_eq!(mix(INK, LIME, 0.0), INK);
        assert_eq!(mix(INK, LIME, 1.0), LIME);
        assert_eq!(
            mix(Color32::BLACK, Color32::WHITE, 0.5),
            Color32::from_rgb(128, 128, 128)
        );
        assert_eq!(mix(INK, LIME, 7.0), LIME);
    }

    #[test]
    fn switch_labels_are_the_plain_copy() {
        assert_eq!(KEEP_RUNNING_LABEL, "Keep running when I close the window");
        assert_eq!(START_AT_LOGIN_LABEL, "Start Deck Host when I sign in");
    }
}
