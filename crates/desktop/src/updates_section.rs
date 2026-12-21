//! The Updates section: the version this is, the check button with when it last
//! ran, and the newest release with its notes and the download step. Every step
//! waits for a click. Nothing here is drawn as an alarm: the not-set-up state is
//! a calm line, and a failure is one plain sentence.

use eframe::egui::{self, RichText, vec2};

use deck_host::update::Version;

use crate::app::DeckApp;
use crate::device_model::now_unix_ms;
use crate::switch::switch_row;
use crate::theme::{body, danger, muted};
use crate::update_model::{
    NOT_CONFIGURED_LINE, Status, UpdateModel, checked_line, notes_preview, progress_fraction,
};
use crate::update_ui::UiAction;
use crate::widgets::{Tone, card, pill_button, section_title, well_text};

const BUTTON_HEIGHT: f32 = 40.0;
const ROW_GAP: f32 = 14.0;
const CARD_GAP: f32 = 16.0;

impl DeckApp {
    /// The Updates section body. Returns nothing; clicks go to `update_action`.
    pub(crate) fn updates_section(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let picked = self.draw_updates(ui);
        if let Some(action) = picked {
            self.update_action(ctx, action);
        }
    }

    fn draw_updates(&self, ui: &mut egui::Ui) -> Option<UiAction> {
        let mut picked = None;
        let model = &self.updates.model;
        let not_configured = model.status == Status::NotConfigured;
        let has_file = self.updates.has_file();

        card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            section_title(ui, "This version");
            ui.add_space(6.0);
            ui.label(
                RichText::new(format!("Open Deck {}", Version::current()))
                    .size(14.0)
                    .color(body()),
            );
            ui.label(
                RichText::new(checked_line(model.last_checked_unix, now_secs()))
                    .size(13.5)
                    .color(muted()),
            );
            ui.add_space(ROW_GAP);

            let checkable = !model.is_busy() && !not_configured;
            ui.add_enabled_ui(checkable, |ui| {
                if pill_button(
                    ui,
                    "Check for updates",
                    Tone::Primary,
                    vec2(200.0, BUTTON_HEIGHT),
                )
                .clicked()
                {
                    picked = Some(UiAction::Check);
                }
            });
            if let Some(line) = model.result_line() {
                ui.add_space(8.0);
                let color = match model.status {
                    Status::Failed(_) => danger(),
                    _ => body(),
                };
                let text = if not_configured {
                    NOT_CONFIGURED_LINE.to_string()
                } else {
                    line
                };
                ui.add(egui::Label::new(RichText::new(text).size(14.0).color(color)).wrap());
            }

            ui.add_space(ROW_GAP);
            let config_allows = self.updates.config_allows();
            let mut auto = self.settings.auto_update_check();
            let detail = if config_allows {
                "Checks GitHub about once a day while Open Deck is open. Nothing is installed without your click."
            } else {
                "Turned off in config.toml on this PC."
            };
            ui.add_enabled_ui(config_allows && !not_configured, |ui| {
                if switch_row(ui, "Check for updates automatically", detail, &mut auto) {
                    picked = Some(UiAction::SetAutoCheck(auto));
                }
            });
        });

        if model.latest.is_some() && !not_configured {
            ui.add_space(CARD_GAP);
            if let Some(action) = self.draw_release(ui, has_file) {
                picked = Some(action);
            }
        }
        picked
    }

    /// The newest release: its version, the first lines of its notes, and the
    /// one button for the step that comes next.
    fn draw_release(&self, ui: &mut egui::Ui, has_file: bool) -> Option<UiAction> {
        let model: &UpdateModel = &self.updates.model;
        let info = model.latest.as_ref()?;
        let mut picked = None;
        card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            section_title(ui, &format!("Version {}", info.version));
            let preview = notes_preview(&info.notes);
            if !preview.is_empty() {
                ui.add_space(8.0);
                well_text(ui, &preview, body());
            }

            if let Status::Downloading(progress) = model.status {
                ui.add_space(ROW_GAP);
                let fraction = progress_fraction(progress);
                let percent = (fraction * 100.0).round() as u32;
                ui.add(
                    egui::ProgressBar::new(fraction)
                        .text(format!("Downloading {percent}%"))
                        .desired_width(ui.available_width().min(420.0)),
                );
            }

            ui.add_space(ROW_GAP);
            let step = match &model.status {
                Status::Available | Status::Failed(_) => Some((
                    UpdateModel::primary_label(&self.updates.install, has_file),
                    220.0,
                    UiAction::Download,
                )),
                Status::ReadyToRestart => Some(("Restart now", 200.0, UiAction::Restart)),
                Status::ReadyToRun if !model.confirm_install => {
                    Some(("Install update", 180.0, UiAction::AskInstall))
                }
                _ => None,
            };
            if let Some((label, width, action)) = step
                && pill_button(ui, label, Tone::Primary, vec2(width, BUTTON_HEIGHT)).clicked()
            {
                picked = Some(action);
            }
            if model.status == Status::ReadyToRun && model.confirm_install {
                ui.add_space(8.0);
                ui.add(
                    egui::Label::new(
                        RichText::new(
                            "Open Deck will close and the installer will open. Continue?",
                        )
                        .size(14.0)
                        .color(body()),
                    )
                    .wrap(),
                );
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    if pill_button(
                        ui,
                        "Run installer",
                        Tone::Primary,
                        vec2(180.0, BUTTON_HEIGHT),
                    )
                    .clicked()
                    {
                        picked = Some(UiAction::RunInstaller);
                    }
                    if pill_button(ui, "Cancel", Tone::Quiet, vec2(120.0, BUTTON_HEIGHT)).clicked()
                    {
                        picked = Some(UiAction::CancelInstall);
                    }
                });
            }
        });
        picked
    }
}

fn now_secs() -> u64 {
    now_unix_ms() / 1000
}
