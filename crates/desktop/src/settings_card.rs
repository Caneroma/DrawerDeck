//! Settings card: the PC name, the window and startup switches, browsers, the
//! colour theme, and the support details.
//!
//! Each switch applies immediately. The start-at-login switch only changes once
//! the sign-in entry has been written, so a failure leaves it where it was and
//! shows the reason inline.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use eframe::egui::{
    self, Align, Align2, CornerRadius, Key, Layout, Pos2, Rect, RichText, Stroke, StrokeKind, pos2,
    vec2,
};

use deck_host::identity::HostIdentity;

use crate::autostart;
use crate::palettes::{self, Palette};
use crate::pc_name;
use crate::settings::{self, DesktopSettings};
use crate::support_details::{self, Details};
use crate::switch::switch_row;
use crate::theme::{self, accent, danger, line, line_strong, muted, warning};
use crate::widgets::{Tone, card, pill_button};

pub const KEEP_RUNNING_LABEL: &str = "Keep running when I close the window";
pub const START_AT_LOGIN_LABEL: &str = "Start Open Deck when I sign in";
pub const BROWSERS_LABEL: &str = "Allow browsers to connect";
pub const BROWSERS_DETAIL: &str = "Lets a phone or another computer open Open Deck in its web browser. Takes effect the next time Open Deck starts.";
pub const DEV_NOTE: &str = "Development mode: simulated usage, sensors and input.";
/// How long "Copied" stays on a Copy button in the support details.
const COPIED_FEEDBACK: Duration = Duration::from_millis(1500);

const THEME_SWATCH_SIZE: f32 = 12.0;
const THEME_SWATCH_GAP: f32 = 4.0;
const THEME_COMBO_WIDTH: f32 = 230.0;
const THEME_LABEL_GAP: f32 = 10.0;
const ROW_SPACE: f32 = 16.0;

/// What the Settings card shows from the running host.
pub struct SettingsView<'a> {
    pub host_name: &'a str,
    pub details: &'a Details,
    pub dev: bool,
}

pub struct SettingsCard {
    data_dir: PathBuf,
    settings: DesktopSettings,
    error: Option<String>,
    /// The PC name being typed. None shows the name that is saved.
    name_draft: Option<String>,
    /// The name this window saved. Until it is set, the name the host started with.
    name_saved: Option<String>,
    /// A line under the PC name field: the save result, or a refusal.
    name_note: Option<(String, bool)>,
    /// The Copy button pressed last, and when, for its feedback.
    copied: Option<(usize, Instant)>,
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
            name_draft: None,
            name_saved: None,
            name_note: None,
            copied: None,
        }
    }

    pub fn keep_running_on_close(&self) -> bool {
        self.settings.keep_running_on_close
    }

    /// The section the window last showed, as stored in `desktop.json`.
    pub fn last_section(&self) -> &str {
        &self.settings.last_section
    }

    /// Saves the section the window now shows, so the next start opens on it.
    pub fn remember_section(&mut self, section_id: &str) {
        if self.settings.last_section != section_id {
            self.settings.last_section = section_id.to_string();
            self.persist();
        }
    }

    pub fn show(&mut self, ui: &mut egui::Ui, view: &SettingsView<'_>) {
        card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            self.name_row(ui, view.host_name);
            hairline(ui);

            let mut keep_running = self.settings.keep_running_on_close;
            if switch_row(
                ui,
                KEEP_RUNNING_LABEL,
                "Closing the window hides Open Deck. Your phones stay connected. Quit Open Deck to stop it.",
                &mut keep_running,
            ) {
                self.set_keep_running(keep_running);
            }
            ui.add_space(ROW_SPACE);
            let mut start_at_login = self.settings.start_at_login;
            if switch_row(
                ui,
                START_AT_LOGIN_LABEL,
                "Open Deck opens minimised when you sign in.",
                &mut start_at_login,
            ) {
                self.set_start_at_login(start_at_login);
            }
            ui.add_space(ROW_SPACE);
            let mut browsers = self.settings.web_enabled;
            if switch_row(ui, BROWSERS_LABEL, BROWSERS_DETAIL, &mut browsers) {
                self.set_web_enabled(browsers);
            }
            hairline(ui);

            self.theme_row(ui);
            hairline(ui);

            if let Some(copy) = support_details::show(ui, view.details, self.copied_row()) {
                self.copy_detail(ui.ctx(), view.details, copy);
            }

            if view.dev {
                ui.add_space(12.0);
                ui.label(RichText::new(DEV_NOTE).size(12.5).color(muted()));
            }
            if let Some(error) = &self.error {
                ui.add_space(12.0);
                ui.add(
                    egui::Label::new(RichText::new(error).size(12.5).color(warning())).wrap(),
                );
            }
        });
    }

    /// The row whose Copy button shows "Copied", while the feedback lasts.
    fn copied_row(&self) -> Option<usize> {
        self.copied
            .filter(|(_, at)| at.elapsed() < COPIED_FEEDBACK)
            .map(|(index, _)| index)
    }

    fn copy_detail(&mut self, ctx: &egui::Context, details: &Details, index: usize) {
        if let Some(row) = details.rows().get(index) {
            ctx.copy_text(row.value.clone());
            self.copied = Some((index, Instant::now()));
        }
    }

    /// The PC name field with Save. Save is the only accent action on the card,
    /// and it is offered only for a name that differs from the saved one.
    fn name_row(&mut self, ui: &mut egui::Ui, host_name: &str) {
        let baseline = self
            .name_saved
            .clone()
            .unwrap_or_else(|| host_name.to_string());
        let mut text = self.name_draft.clone().unwrap_or_else(|| baseline.clone());
        ui.label(
            RichText::new(pc_name::LABEL)
                .size(15.0)
                .color(theme::text()),
        );
        ui.add_space(4.0);
        let mut save = false;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let field_width = (ui.available_width() - 96.0).max(120.0);
            let edit = ui.add_sized(
                vec2(field_width, 40.0),
                egui::TextEdit::singleline(&mut text)
                    .char_limit(pc_name::NAME_CHAR_LIMIT)
                    .hint_text("Open Deck"),
            );
            let enabled = pc_name::can_save(&text, &baseline);
            let tone = if enabled { Tone::Primary } else { Tone::Quiet };
            ui.add_enabled_ui(enabled, |ui| {
                save = pill_button(ui, "Save", tone, vec2(88.0, 40.0)).clicked();
            });
            if edit.changed() {
                self.name_draft = Some(text.clone());
                self.name_note = None;
            }
            if edit.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter)) {
                save = enabled;
            }
        });
        ui.add_space(4.0);
        ui.add(egui::Label::new(RichText::new(pc_name::HELP).size(13.0).color(muted())).wrap());
        if save {
            self.save_name(&text);
        }
        if let Some((note, is_error)) = &self.name_note {
            ui.add_space(6.0);
            let color = if *is_error { danger() } else { accent() };
            ui.add(egui::Label::new(RichText::new(note).size(12.5).color(color)).wrap());
        }
    }

    fn save_name(&mut self, typed: &str) {
        match HostIdentity::set_host_name(&self.data_dir, typed) {
            Ok(identity) => {
                self.name_saved = Some(identity.host_name.clone());
                self.name_draft = None;
                self.name_note = Some((pc_name::SAVED.to_string(), false));
            }
            Err(error) => {
                self.name_note = Some((format!("Couldn't save the PC name. {error}"), true));
            }
        }
    }

    /// Theme label on the left, a dropdown on the right. The dropdown shows the
    /// current theme with its swatches; the list shows every theme. Picking one
    /// applies it at once and saves it.
    fn theme_row(&mut self, ui: &mut egui::Ui) {
        let current = palettes::by_id(&self.settings.theme_id);
        let mut chosen: Option<&'static Palette> = None;
        ui.horizontal(|ui| {
            ui.label(RichText::new("Theme").size(15.0).color(theme::text()));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let combo = egui::ComboBox::from_id_salt("settings_theme")
                    .width(THEME_COMBO_WIDTH)
                    .selected_text("")
                    .show_ui(ui, |ui| {
                        for palette in &palettes::ALL {
                            let selected = palette.id == current.id;
                            if theme_option(ui, palette, selected).clicked() {
                                chosen = Some(palette);
                            }
                        }
                    });
                let rect = combo.response.rect;
                let painter = ui.painter();
                let swatches_left = rect.left() + 10.0;
                let middle = rect.center().y;
                let swatches_width = swatches_width();
                paint_swatches(painter, pos2(swatches_left, middle), current);
                painter.text(
                    pos2(swatches_left + swatches_width + THEME_LABEL_GAP, middle),
                    Align2::LEFT_CENTER,
                    current.name,
                    egui::FontId::new(14.0, egui::FontFamily::Proportional),
                    theme::text(),
                );
            });
        });
        if let Some(palette) = chosen {
            self.set_theme(ui.ctx(), palette.id);
        }
    }

    fn set_theme(&mut self, ctx: &egui::Context, id: &str) {
        if self.settings.theme_id == id {
            return;
        }
        self.settings.theme_id = id.to_string();
        theme::apply_palette(ctx, id);
        self.persist();
    }

    fn set_keep_running(&mut self, value: bool) {
        self.settings.keep_running_on_close = value;
        self.persist();
    }

    /// Whether automatic update checks are wanted (the config file can still turn them off).
    pub fn auto_update_check(&self) -> bool {
        self.settings.auto_update_check
    }

    pub fn set_auto_update_check(&mut self, value: bool) {
        self.settings.auto_update_check = value;
        self.persist();
    }

    fn set_web_enabled(&mut self, value: bool) {
        self.settings.web_enabled = value;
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

/// A quiet divider between the groups of a card.
fn hairline(ui: &mut egui::Ui) {
    ui.add_space(ROW_SPACE);
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(width, 1.0), egui::Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::ZERO, line());
    ui.add_space(ROW_SPACE);
}

/// One row of the theme list: the swatches, then the name as a selectable label.
fn theme_option(ui: &mut egui::Ui, palette: &Palette, selected: bool) -> egui::Response {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = THEME_LABEL_GAP;
        let (rect, _) = ui.allocate_exact_size(
            vec2(swatches_width(), THEME_SWATCH_SIZE),
            egui::Sense::hover(),
        );
        paint_swatches(ui.painter(), rect.left_center(), palette);
        ui.selectable_label(selected, palette.name)
    })
    .inner
}

fn swatches_width() -> f32 {
    THEME_SWATCH_SIZE * 3.0 + THEME_SWATCH_GAP * 2.0
}

/// Accent, surface and text swatches in a row, starting at `left_middle`.
fn paint_swatches(painter: &egui::Painter, left_middle: Pos2, palette: &Palette) {
    let colours = [palette.primary, palette.surface, palette.text];
    for (index, colour) in colours.into_iter().enumerate() {
        let left = left_middle.x + index as f32 * (THEME_SWATCH_SIZE + THEME_SWATCH_GAP);
        let rect = Rect::from_min_size(
            pos2(left, left_middle.y - THEME_SWATCH_SIZE * 0.5),
            vec2(THEME_SWATCH_SIZE, THEME_SWATCH_SIZE),
        );
        let corner = CornerRadius::same(3);
        painter.rect_filled(rect, corner, colour);
        painter.rect_stroke(
            rect,
            corner,
            Stroke::new(1.0, line_strong()),
            StrokeKind::Inside,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn switch_labels_are_the_plain_copy() {
        assert_eq!(KEEP_RUNNING_LABEL, "Keep running when I close the window");
        assert_eq!(START_AT_LOGIN_LABEL, "Start Open Deck when I sign in");
        assert_eq!(BROWSERS_LABEL, "Allow browsers to connect");
        assert!(BROWSERS_DETAIL.ends_with("Takes effect the next time Open Deck starts."));
    }

    #[test]
    fn copy_has_no_jargon_or_exclamations() {
        for text in [
            KEEP_RUNNING_LABEL,
            BROWSERS_LABEL,
            BROWSERS_DETAIL,
            DEV_NOTE,
        ] {
            for word in [
                "TLS",
                "scope",
                "fingerprint",
                "stream",
                "port",
                "bind",
                "!",
                "—",
            ] {
                assert!(!text.contains(word), "{word} in {text}");
            }
        }
    }
}
