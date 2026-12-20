//! The key combination field: a Record button that captures the next chord,
//! the chord as chips, a media key dropdown and a Clear button.

use eframe::egui::{self, RichText, vec2};

use super::fields::error_line;
use super::hotkey::{MEDIA_KEY_NAMES, capture};
use crate::theme::{self, accent, muted, raised};
use crate::widgets::{Tone, pill_button};

/// Chord shown as chips in the order the host stores it: modifiers, then the key.
pub fn chord_chips(ui: &mut egui::Ui, chord: &[String]) {
    if chord.is_empty() {
        ui.label(RichText::new("No keys chosen").size(13.0).color(muted()));
        return;
    }
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        for key in chord {
            egui::Frame::NONE
                .fill(raised())
                .corner_radius(egui::CornerRadius::same(8))
                .inner_margin(egui::Margin::symmetric(9, 4))
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(key_label(key))
                            .font(egui::FontId::new(13.0, egui::FontFamily::Monospace))
                            .color(theme::text()),
                    );
                });
        }
    });
}

/// How a host key name reads on screen.
pub fn key_label(name: &str) -> String {
    match name {
        "ctrl" => "Ctrl".to_string(),
        "alt" => "Alt".to_string(),
        "shift" => "Shift".to_string(),
        "meta" => "Meta".to_string(),
        "play_pause" => "Play / Pause".to_string(),
        "next_track" => "Next track".to_string(),
        "prev_track" => "Previous track".to_string(),
        "volume_up" => "Volume up".to_string(),
        "volume_down" => "Volume down".to_string(),
        "mute" => "Mute".to_string(),
        single if single.chars().count() == 1 => single.to_uppercase(),
        other => other.to_string(),
    }
}

/// Record, the media key dropdown and Clear. While recording, the next key
/// press that the host accepts becomes the chord. Escape stops recording.
/// Returns true when the chord changed.
pub fn chord_field(
    ui: &mut egui::Ui,
    chord: &mut Vec<String>,
    recording: &mut bool,
    error: Option<&str>,
) -> bool {
    let mut changed = false;
    if *recording {
        let (escape, captured) = ui.ctx().input(|input| {
            let escape = input.events.iter().any(|event| {
                matches!(
                    event,
                    egui::Event::Key {
                        key: egui::Key::Escape,
                        pressed: true,
                        ..
                    }
                )
            });
            (escape, capture(&input.events))
        });
        if escape {
            *recording = false;
        } else if let Some(keys) = captured {
            *chord = keys;
            *recording = false;
            changed = true;
        }
        ui.ctx().request_repaint();
    }

    chord_chips(ui, chord);
    ui.add_space(8.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
        let (label, tone) = if *recording {
            ("Stop", Tone::Quiet)
        } else {
            ("Record", Tone::Primary)
        };
        if pill_button(ui, label, tone, vec2(104.0, 36.0)).clicked() {
            *recording = !*recording;
        }
        if pill_button(ui, "Clear", Tone::Quiet, vec2(88.0, 36.0)).clicked() {
            chord.clear();
            *recording = false;
            changed = true;
        }
        let picked = media_dropdown(ui, chord);
        changed |= picked;
    });
    if *recording {
        ui.add_space(6.0);
        ui.label(
            RichText::new("Press the keys now. Press Escape to stop.")
                .size(13.0)
                .color(accent()),
        );
    }
    error_line(ui, error);
    changed
}

fn media_dropdown(ui: &mut egui::Ui, chord: &mut Vec<String>) -> bool {
    let mut changed = false;
    let current = chord
        .first()
        .filter(|key| MEDIA_KEY_NAMES.contains(&key.as_str()) && chord.len() == 1)
        .map(|key| key_label(key))
        .unwrap_or_else(|| "Media key".to_string());
    egui::ComboBox::from_id_salt("macro_media_key")
        .width(150.0)
        .selected_text(current)
        .show_ui(ui, |ui| {
            for name in MEDIA_KEY_NAMES {
                if ui.selectable_label(false, key_label(name)).clicked() {
                    *chord = vec![name.to_string()];
                    changed = true;
                }
            }
        });
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modifiers_and_media_keys_read_as_words() {
        assert_eq!(key_label("ctrl"), "Ctrl");
        assert_eq!(key_label("prev_track"), "Previous track");
        assert_eq!(key_label("mute"), "Mute");
    }

    #[test]
    fn single_letters_and_digits_read_in_capitals() {
        assert_eq!(key_label("m"), "M");
        assert_eq!(key_label("f5"), "f5");
        assert_eq!(key_label("1"), "1");
    }

    #[test]
    fn every_media_key_has_a_readable_label_that_is_not_its_host_name() {
        for name in MEDIA_KEY_NAMES {
            assert_ne!(key_label(name), name, "{name} has no label");
        }
    }
}
