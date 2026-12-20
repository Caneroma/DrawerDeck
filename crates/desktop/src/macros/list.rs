//! The list pane: the Add macro menu, Reload from file, the macros grouped by
//! their group name, row actions and the empty state with the presets.

use eframe::egui::epaint::RectShape;
use eframe::egui::{
    self, Align, CornerRadius, Layout, Rect, RichText, Sense, Shape, Stroke, StrokeKind, UiBuilder,
    vec2,
};

use super::model::{DEFAULT_COLOUR, parse_hex};
use super::presets::{PRESETS, Preset};
use super::script_presets::ScriptPreset;
use crate::palettes::mix;
use crate::theme::{self, danger, highest, line, muted, raised};
use crate::widgets::{Tone, card, mono, pill_button, section_title};
use deck_host::macros::{MacroDefinition, MacroKind};

const ROW_HEIGHT: f32 = 60.0;
const ICON_BUTTON: f32 = 28.0;
const NO_GROUP_HEADING: &str = "Ungrouped";

/// One thing the person asked for in the list this frame.
#[derive(Debug, Clone, PartialEq)]
pub enum ListAction {
    Blank,
    Preset(Preset),
    Script(ScriptPreset),
    Reload,
    Select(String),
    Move { id: String, up: bool },
    Duplicate(String),
    AskDelete(String),
    CancelDelete,
    Delete(String),
}

pub struct ListInputs<'a> {
    pub macros: &'a [MacroDefinition],
    pub selected: Option<&'a str>,
    pub confirm_delete: Option<&'a str>,
    pub script_presets: &'a [ScriptPreset],
    pub note: Option<(&'a str, bool)>,
}

/// Short name of an action kind, as shown in the row and the menu.
pub fn kind_label(kind: MacroKind) -> &'static str {
    match kind {
        MacroKind::Hotkey => "Key combination",
        MacroKind::Url => "Web link",
        MacroKind::Command => "Program",
        MacroKind::Script => "Script",
    }
}

/// Macros in file order, split into runs that share a group name. Macros with
/// no group form the run named `NO_GROUP_HEADING`, wherever they sit.
pub fn grouped(macros: &[MacroDefinition]) -> Vec<(String, Vec<&MacroDefinition>)> {
    let mut groups: Vec<(String, Vec<&MacroDefinition>)> = Vec::new();
    for definition in macros {
        let name = if definition.group.trim().is_empty() {
            NO_GROUP_HEADING.to_string()
        } else {
            definition.group.trim().to_string()
        };
        match groups.iter_mut().find(|(existing, _)| *existing == name) {
            Some((_, members)) => members.push(definition),
            None => groups.push((name, vec![definition])),
        }
    }
    groups
}

pub fn show(ui: &mut egui::Ui, inputs: &ListInputs<'_>) -> Option<ListAction> {
    let mut action = None;
    card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            section_title(ui, "Buttons");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    RichText::new(button_count(inputs.macros.len()))
                        .size(13.0)
                        .color(muted()),
                );
            });
        });
        ui.add_space(12.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
            if let Some(picked) = add_menu(ui, inputs.script_presets) {
                action = Some(picked);
            }
            if pill_button(ui, "Reload from file", Tone::Quiet, vec2(152.0, 40.0)).clicked() {
                action = Some(ListAction::Reload);
            }
        });
        if let Some((text, is_error)) = inputs.note {
            ui.add_space(10.0);
            let color = if is_error { danger() } else { theme::accent() };
            ui.add(egui::Label::new(RichText::new(text).size(13.0).color(color)).wrap());
        }
        ui.add_space(12.0);
        if inputs.macros.is_empty() {
            if let Some(picked) = empty_state(ui, inputs.script_presets) {
                action = Some(picked);
            }
        } else if let Some(picked) = groups(ui, inputs) {
            action = Some(picked);
        }
    });
    action
}

/// The Add macro button with its menu: a blank button, then the presets.
fn add_menu(ui: &mut egui::Ui, script_presets: &[ScriptPreset]) -> Option<ListAction> {
    let button = pill_button(ui, "Add macro", Tone::Primary, vec2(132.0, 40.0));
    let mut picked = None;
    egui::Popup::menu(&button).show(|ui| {
        ui.set_min_width(220.0);
        if ui.button("Blank macro").clicked() {
            picked = Some(ListAction::Blank);
            ui.close();
        }
        ui.separator();
        for preset in PRESETS {
            if ui.button(preset.title).clicked() {
                picked = Some(ListAction::Preset(preset));
                ui.close();
            }
        }
        for preset in script_presets {
            if ui.button(preset.title).clicked() {
                picked = Some(ListAction::Script(*preset));
                ui.close();
            }
        }
    });
    picked
}

fn empty_state(ui: &mut egui::Ui, script_presets: &[ScriptPreset]) -> Option<ListAction> {
    let mut picked = None;
    ui.add(
        egui::Label::new(
            RichText::new("No buttons yet. A button puts an action on every phone and tablet paired with this PC.")
                .size(14.0)
                .color(theme::body()),
        )
        .wrap(),
    );
    ui.add_space(12.0);
    ui.label(
        egui::RichText::new("Start from a preset")
            .size(13.0)
            .color(muted()),
    );
    ui.add_space(6.0);
    for preset in PRESETS {
        if preset_row(ui, preset.icon, preset.title, kind_word(preset.action)) {
            picked = Some(ListAction::Preset(preset));
        }
    }
    for preset in script_presets {
        if preset_row(ui, preset.icon, preset.title, "Script") {
            picked = Some(ListAction::Script(*preset));
        }
    }
    picked
}

fn kind_word(action: super::presets::PresetAction) -> &'static str {
    match action {
        super::presets::PresetAction::Hotkey(_) => "Key combination",
        super::presets::PresetAction::Website => "Web link",
    }
}

/// One clickable preset row for the empty state.
/// "No buttons", "1 button" or "3 buttons" for the header of the list.
pub fn button_count(count: usize) -> String {
    match count {
        0 => "0 buttons".to_string(),
        1 => "1 button".to_string(),
        n => format!("{n} buttons"),
    }
}

fn preset_row(ui: &mut egui::Ui, icon: &str, title: &str, kind: &str) -> bool {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 46.0), Sense::hover());
    let background = ui.painter().add(Shape::Noop);
    let inner = rect.shrink2(vec2(14.0, 6.0));
    let mut row = ui.new_child(
        UiBuilder::new()
            .max_rect(inner)
            .layout(Layout::left_to_right(Align::Center)),
    );
    row.label(mono(icon, 18.0, theme::text()));
    row.add_space(10.0);
    row.label(RichText::new(title).size(14.5).color(theme::text()));
    row.with_layout(Layout::right_to_left(Align::Center), |ui| {
        ui.label(RichText::new(kind).size(12.5).color(muted()));
    });
    // Registered after the labels, so the whole row takes the click.
    let response = ui.interact(
        rect,
        ui.make_persistent_id(("preset", title)),
        Sense::click(),
    );
    let fill = if response.is_pointer_button_down_on() {
        theme::pressed_fill()
    } else if response.hovered() {
        highest()
    } else {
        raised()
    };
    ui.painter().set(
        background,
        RectShape::new(
            rect,
            CornerRadius::same(12),
            fill,
            Stroke::NONE,
            StrokeKind::Inside,
        ),
    );
    if response.has_focus() {
        crate::widgets::focus_ring(ui.painter(), rect, 12);
    }
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}

fn groups(ui: &mut egui::Ui, inputs: &ListInputs<'_>) -> Option<ListAction> {
    let mut action = None;
    let total = inputs.macros.len();
    for (name, members) in grouped(inputs.macros) {
        ui.label(egui::RichText::new(name.as_str()).size(13.0).color(muted()));
        ui.add_space(4.0);
        for definition in members {
            let index = inputs
                .macros
                .iter()
                .position(|candidate| candidate.id == definition.id)
                .unwrap_or(0);
            let picked = row(
                ui,
                definition,
                RowState {
                    selected: inputs.selected == Some(definition.id.as_str()),
                    confirming: inputs.confirm_delete == Some(definition.id.as_str()),
                    can_up: index > 0,
                    can_down: index + 1 < total,
                },
            );
            if picked.is_some() {
                action = picked;
            }
            ui.add_space(4.0);
        }
        ui.add_space(10.0);
    }
    action
}

#[derive(Clone, Copy)]
struct RowState {
    selected: bool,
    confirming: bool,
    can_up: bool,
    can_down: bool,
}

fn row(ui: &mut egui::Ui, definition: &MacroDefinition, state: RowState) -> Option<ListAction> {
    let mut action = None;
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(width, ROW_HEIGHT), Sense::hover());
    let background = ui.painter().add(Shape::Noop);

    let inner = rect.shrink2(vec2(12.0, 6.0));
    let actions_width = if state.confirming {
        190.0
    } else {
        3.0 * ICON_BUTTON + 2.0 * 4.0 + 8.0
    };
    let text_rect = Rect::from_min_max(inner.min, inner.max - vec2(actions_width, 0.0));
    let action_rect =
        Rect::from_min_max(inner.max - vec2(actions_width, inner.height()), inner.max);

    let mut content = ui.new_child(
        UiBuilder::new()
            .max_rect(text_rect)
            .layout(Layout::left_to_right(Align::Center)),
    );
    if !state.confirming {
        content_row(&mut content, definition);
    } else {
        content.add(
            egui::Label::new(
                RichText::new(format!("Delete {}?", definition.label))
                    .size(14.0)
                    .color(theme::text()),
            )
            .truncate(),
        );
    }

    // Registered after the text so the whole row answers a click, not only the
    // gaps between labels. The buttons below are registered later still.
    let body = ui.interact(
        rect,
        ui.make_persistent_id(("macro_row", &definition.id)),
        Sense::click(),
    );
    if body.clicked() && !state.confirming {
        action = Some(ListAction::Select(definition.id.clone()));
    }

    let mut buttons = ui.new_child(
        UiBuilder::new()
            .max_rect(action_rect)
            .layout(Layout::right_to_left(Align::Center)),
    );
    if let Some(picked) = row_buttons(&mut buttons, definition, state) {
        action = Some(picked);
    }

    let fill = if state.confirming {
        theme::danger_wash()
    } else if state.selected {
        raised()
    } else if body.hovered() {
        highest()
    } else {
        theme::surface()
    };
    let stroke = if state.selected && !state.confirming {
        Stroke::new(1.0, line())
    } else {
        Stroke::NONE
    };
    ui.painter().set(
        background,
        RectShape::new(
            rect,
            CornerRadius::same(12),
            fill,
            stroke,
            StrokeKind::Inside,
        ),
    );
    if body.has_focus() {
        crate::widgets::focus_ring(ui.painter(), rect, 12);
    }
    action
}

fn content_row(ui: &mut egui::Ui, definition: &MacroDefinition) {
    let colour = parse_hex(&definition.color)
        .or_else(|| parse_hex(DEFAULT_COLOUR))
        .map_or(muted(), |[r, g, b]| egui::Color32::from_rgb(r, g, b));
    let (dot, _) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover());
    ui.painter().circle_filled(dot.center(), 5.0, colour);
    ui.add_space(8.0);
    let symbol = if definition.icon.is_empty() {
        "•".to_string()
    } else {
        definition.icon.clone()
    };
    ui.add_sized(
        vec2(30.0, 30.0),
        egui::Label::new(mono(&symbol, 18.0, colour)),
    );
    ui.add_space(6.0);
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 1.0;
        ui.add(
            egui::Label::new(
                RichText::new(&definition.label)
                    .size(14.5)
                    .color(theme::text()),
            )
            .truncate(),
        );
        ui.add(
            egui::Label::new(
                RichText::new(kind_label(definition.kind))
                    .size(12.0)
                    .color(muted()),
            )
            .truncate(),
        );
    });
}

fn row_buttons(
    ui: &mut egui::Ui,
    definition: &MacroDefinition,
    state: RowState,
) -> Option<ListAction> {
    if state.confirming {
        let mut picked = None;
        if pill_button(ui, "Cancel", Tone::Quiet, vec2(76.0, 32.0)).clicked() {
            picked = Some(ListAction::CancelDelete);
        }
        ui.add_space(6.0);
        if pill_button(ui, "Delete", Tone::Danger, vec2(80.0, 32.0)).clicked() {
            picked = Some(ListAction::Delete(definition.id.clone()));
        }
        return picked;
    }
    let mut picked = None;
    let more = icon_button(ui, Glyph::More, true, "More actions");
    egui::Popup::menu(&more).show(|ui| {
        ui.set_min_width(160.0);
        if ui.button("Duplicate").clicked() {
            picked = Some(ListAction::Duplicate(definition.id.clone()));
            ui.close();
        }
        if ui.button("Delete").clicked() {
            picked = Some(ListAction::AskDelete(definition.id.clone()));
            ui.close();
        }
    });
    let down = icon_button(ui, Glyph::Down, state.can_down, "Move down");
    if down.clicked() {
        picked = Some(ListAction::Move {
            id: definition.id.clone(),
            up: false,
        });
    }
    let up = icon_button(ui, Glyph::Up, state.can_up, "Move up");
    if up.clicked() {
        picked = Some(ListAction::Move {
            id: definition.id.clone(),
            up: true,
        });
    }
    picked
}

#[derive(Clone, Copy)]
pub(crate) enum Glyph {
    Up,
    Down,
    More,
}

/// A 28 px square button with a painted glyph. Disabled buttons are drawn faint
/// and take no clicks.
pub(crate) fn icon_button(
    ui: &mut egui::Ui,
    glyph: Glyph,
    enabled: bool,
    hover: &str,
) -> egui::Response {
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(vec2(ICON_BUTTON, ICON_BUTTON), sense);
    let painter = ui.painter();
    if enabled && response.hovered() {
        painter.rect_filled(rect, CornerRadius::same(8), highest());
    }
    let color = if enabled {
        theme::text()
    } else {
        mix(theme::surface(), theme::text(), 0.3)
    };
    let c = rect.center();
    let stroke = Stroke::new(1.6, color);
    match glyph {
        Glyph::Up => {
            painter.line_segment([c + vec2(-5.0, 2.0), c + vec2(0.0, -3.0)], stroke);
            painter.line_segment([c + vec2(0.0, -3.0), c + vec2(5.0, 2.0)], stroke);
        }
        Glyph::Down => {
            painter.line_segment([c + vec2(-5.0, -2.0), c + vec2(0.0, 3.0)], stroke);
            painter.line_segment([c + vec2(0.0, 3.0), c + vec2(5.0, -2.0)], stroke);
        }
        Glyph::More => {
            for dx in [-5.0, 0.0, 5.0] {
                painter.circle_filled(c + vec2(dx, 0.0), 1.8, color);
            }
        }
    }
    if response.has_focus() {
        crate::widgets::focus_ring(ui.painter(), rect, 8);
    }
    response.on_hover_text(hover)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_header_counts_buttons_in_words() {
        assert_eq!(button_count(0), "0 buttons");
        assert_eq!(button_count(1), "1 button");
        assert_eq!(button_count(7), "7 buttons");
    }
    use deck_host::macros::registry::MacroDefinition as Definition;

    fn definition(id: &str, group: &str) -> Definition {
        let form = super::super::model::MacroForm {
            label: id.to_string(),
            group: group.to_string(),
            kind: MacroKind::Hotkey,
            chord: vec!["m".to_string()],
            ..Default::default()
        };
        form.to_definition(&[])
    }

    #[test]
    fn grouping_keeps_file_order_and_first_appearance_of_each_group() {
        let macros = vec![
            definition("a", "Media"),
            definition("b", ""),
            definition("c", "Media"),
            definition("d", "Apps"),
        ];
        let groups = grouped(&macros);
        let names: Vec<&str> = groups.iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(names, ["Media", NO_GROUP_HEADING, "Apps"]);
        let media: Vec<&str> = groups[0].1.iter().map(|d| d.id.as_str()).collect();
        assert_eq!(media, ["a", "c"]);
    }

    #[test]
    fn grouping_an_empty_list_gives_no_groups() {
        assert!(grouped(&[]).is_empty());
    }

    #[test]
    fn every_kind_has_a_short_label() {
        for kind in [
            MacroKind::Hotkey,
            MacroKind::Url,
            MacroKind::Command,
            MacroKind::Script,
        ] {
            assert!(!kind_label(kind).is_empty());
            assert!(kind_label(kind).chars().count() <= 16);
        }
    }

    #[test]
    fn the_macro_kind_in_a_row_matches_the_host_name() {
        let definition = definition("x", "");
        assert_eq!(kind_label(definition.kind), "Key combination");
    }
}
