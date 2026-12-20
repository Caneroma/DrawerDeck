//! Settings card: keep running when the window closes, and start at sign-in.
//!
//! Each switch applies immediately. The start-at-login switch only changes
//! once the sign-in entry has been written, so a failure leaves it where it
//! was and shows the reason inline.

use std::path::{Path, PathBuf};

use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, CursorIcon, Key, Layout, Pos2, Rect, RichText,
    Sense, Stroke, StrokeKind, pos2, vec2,
};

use deck_host::identity::HostIdentity;

use crate::autostart;
use crate::palettes::{self, Palette, mix};
use crate::pc_name;
use crate::settings::{self, DesktopSettings};
use crate::theme::{self, accent, bg, danger, line_strong, muted, raised, warning};
use crate::widgets::{Tone, card, pill_button, section_title};

pub const KEEP_RUNNING_LABEL: &str = "Keep running when I close the window";
pub const START_AT_LOGIN_LABEL: &str = "Start Open Deck when I sign in";

const SWITCH_WIDTH: f32 = 46.0;
const SWITCH_HEIGHT: f32 = 26.0;
const SWITCH_PADDING: f32 = 3.0;
const SWITCH_ANIMATION_SECS: f32 = 0.14;
const DISABLED_FADE: f32 = 0.55;
const ROW_GAP: f32 = 14.0;
const THEME_SWATCH_SIZE: f32 = 12.0;
const THEME_SWATCH_GAP: f32 = 4.0;
const THEME_COMBO_WIDTH: f32 = 230.0;
const THEME_LABEL_GAP: f32 = 10.0;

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

    /// `host_name` is the name the running host started with.
    pub fn show(&mut self, ui: &mut egui::Ui, host_name: &str) {
        card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            section_title(ui, "Settings");
            ui.add_space(12.0);
            self.name_row(ui, host_name);
            ui.add_space(14.0);

            let mut keep_running = self.settings.keep_running_on_close;
            if switch_row(
                ui,
                KEEP_RUNNING_LABEL,
                "Closing the window hides it and keeps the phone connection. Quit Open Deck stops it.",
                &mut keep_running,
            ) {
                self.set_keep_running(keep_running);
            }

            ui.add_space(14.0);
            let mut start_at_login = self.settings.start_at_login;
            if switch_row(
                ui,
                START_AT_LOGIN_LABEL,
                "Open Deck opens minimised when you sign in.",
                &mut start_at_login,
            ) {
                self.set_start_at_login(start_at_login);
            }

            ui.add_space(14.0);
            self.theme_row(ui);

            if let Some(error) = &self.error {
                ui.add_space(12.0);
                ui.add(
                    egui::Label::new(RichText::new(error).size(12.5).color(warning())).wrap(),
                );
            }
        });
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
                vec2(field_width, 36.0),
                egui::TextEdit::singleline(&mut text)
                    .char_limit(pc_name::NAME_CHAR_LIMIT)
                    .hint_text("Open Deck"),
            );
            let enabled = pc_name::can_save(&text, &baseline);
            let tone = if enabled { Tone::Primary } else { Tone::Quiet };
            ui.add_enabled_ui(enabled, |ui| {
                save = pill_button(ui, "Save", tone, vec2(88.0, 36.0)).clicked();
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
                    egui::Label::new(RichText::new(label).size(15.0).color(theme::text()))
                        .wrap()
                        .sense(Sense::click()),
                );
                ui.add(egui::Label::new(RichText::new(detail).size(13.0).color(muted())).wrap());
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
pub(crate) fn switch(ui: &mut egui::Ui, label: &str, value: &mut bool) -> bool {
    switch_with(ui, label, value, true).1
}

/// The switch, optionally disabled. A disabled switch is drawn faded, takes no
/// clicks and still hovers, so it can say why it is off. Returns the response
/// and whether the value changed this frame.
pub(crate) fn switch_with(
    ui: &mut egui::Ui,
    label: &str,
    value: &mut bool,
    enabled: bool,
) -> (egui::Response, bool) {
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(vec2(SWITCH_WIDTH, SWITCH_HEIGHT), sense);
    let mut changed = false;
    if enabled && response.clicked() {
        *value = !*value;
        changed = true;
    }
    let fade = |colour: Color32| {
        if enabled {
            colour
        } else {
            mix(colour, bg(), DISABLED_FADE)
        }
    };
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
    painter.rect_filled(track, radius, fade(mix(raised(), accent(), progress)));
    painter.rect_stroke(
        track,
        radius,
        Stroke::new(1.0, fade(mix(line_strong(), accent(), progress))),
        StrokeKind::Inside,
    );

    let knob = SWITCH_HEIGHT - 2.0 * SWITCH_PADDING;
    let left = track.left() + SWITCH_PADDING + knob * 0.5;
    let right = track.right() - SWITCH_PADDING - knob * 0.5;
    let knob_x = left + (right - left) * progress;
    painter.circle_filled(
        pos2(knob_x, track.center().y),
        knob * 0.5,
        fade(mix(muted(), bg(), progress)),
    );

    if enabled && response.has_focus() {
        painter.rect_stroke(
            rect.expand(3.0),
            CornerRadius::same((SWITCH_HEIGHT * 0.5 + 3.0).round() as u8),
            Stroke::new(1.5, accent()),
            StrokeKind::Outside,
        );
    }
    let response = if enabled {
        response.on_hover_cursor(CursorIcon::PointingHand)
    } else {
        response
    };
    (response, changed)
}

/// One row of the theme list: the swatches, then the name as a selectable label.
fn theme_option(ui: &mut egui::Ui, palette: &Palette, selected: bool) -> egui::Response {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = THEME_LABEL_GAP;
        let (rect, _) =
            ui.allocate_exact_size(vec2(swatches_width(), THEME_SWATCH_SIZE), Sense::hover());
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
    fn switch_mix_returns_both_ends() {
        assert_eq!(mix(bg(), accent(), 0.0), bg());
        assert_eq!(mix(bg(), accent(), 1.0), accent());
    }

    #[test]
    fn switch_labels_are_the_plain_copy() {
        assert_eq!(KEEP_RUNNING_LABEL, "Keep running when I close the window");
        assert_eq!(START_AT_LOGIN_LABEL, "Start Open Deck when I sign in");
    }
}
