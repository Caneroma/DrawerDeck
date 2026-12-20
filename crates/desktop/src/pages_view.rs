//! The Pages section: one row per phone page, with a switch and move buttons.
//! Edits stay in a `PagesModel` until Save writes them through the host's
//! `LayoutStore`, which publishes them to every phone watching this PC.

use std::time::Instant;

use eframe::egui::{
    self, Align, Align2, CornerRadius, Layout, Rect, RichText, Sense, UiBuilder, pos2, vec2,
};

use deck_host::layout::LayoutStore;
use deck_protocol::PageConfig;

use crate::macros::list::{Glyph, icon_button};
use crate::pages_layout::{
    INTRO, LAST_PAGE_TOOLTIP, LEAVE_REFUSED, SAVED, move_allowed, page_symbol, save_error_text,
    saved_note_visible, switch_allowed,
};
use crate::pages_model::{PagesModel, page_info};
use crate::settings_card::switch_with;
use crate::theme::{self, accent, danger, mono_medium, muted, raised, well};
use crate::widgets::{Tone, card, muted_wrapped, pill_button, section_title, status_text};

const ROW_RADIUS: u8 = 12;
const ROW_HEIGHT: f32 = 60.0;
const ROW_PAD_X: f32 = 12.0;
const ROW_PAD_Y: f32 = 8.0;
const TILE_SIZE: f32 = 36.0;
const CONTROL_GAP: f32 = 8.0;
/// The switch, then the two move buttons, with their gaps.
const CONTROLS_WIDTH: f32 = 46.0 + 2.0 * 28.0 + 2.0 * CONTROL_GAP;

/// A line under the buttons. Successes fade after three seconds; errors stay
/// until the next change replaces them.
struct Note {
    text: &'static str,
    is_error: bool,
    at: Instant,
}

impl Note {
    fn ok(text: &'static str) -> Self {
        Self {
            text,
            is_error: false,
            at: Instant::now(),
        }
    }

    fn error(text: &'static str) -> Self {
        Self {
            text,
            is_error: true,
            at: Instant::now(),
        }
    }

    fn visible(&self, now: Instant) -> bool {
        self.is_error || saved_note_visible(now.saturating_duration_since(self.at))
    }
}

/// One thing the person asked for in a row this frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RowAction {
    Toggle(usize),
    Up(usize),
    Down(usize),
}

#[derive(Default)]
pub struct PagesView {
    /// Created on the first frame the section is shown, from the store.
    model: Option<PagesModel>,
    note: Option<Note>,
}

impl PagesView {
    /// False, with a line saying so, while the page list has changes that are
    /// not saved. Used before the window leaves the section.
    pub fn can_leave(&mut self) -> bool {
        let dirty = self.model.as_ref().is_some_and(PagesModel::is_dirty);
        if dirty {
            self.note = Some(Note::error(LEAVE_REFUSED));
        }
        !dirty
    }

    pub fn show(&mut self, ui: &mut egui::Ui, store: &LayoutStore) {
        let now = Instant::now();
        let note_line = self
            .note
            .as_ref()
            .filter(|note| note.visible(now))
            .map(|note| (note.text, note.is_error));
        let model = self
            .model
            .get_or_insert_with(|| PagesModel::from_store(store));
        if !model.is_dirty() {
            *model = PagesModel::from_store(store);
        }
        let dirty = model.is_dirty();

        let mut action = None;
        let mut save = false;
        let mut revert = false;
        card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            section_title(ui, "Pages");
            ui.add_space(6.0);
            muted_wrapped(ui, INTRO);
            ui.add_space(14.0);
            action = rows(ui, model);
            ui.add_space(14.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                save = ui
                    .add_enabled_ui(dirty, |ui| {
                        pill_button(ui, "Save", Tone::Primary, vec2(112.0, 40.0)).clicked()
                    })
                    .inner;
                revert = ui
                    .add_enabled_ui(dirty, |ui| {
                        pill_button(ui, "Revert", Tone::Quiet, vec2(112.0, 40.0)).clicked()
                    })
                    .inner;
            });
            if let Some((text, is_error)) = note_line {
                ui.add_space(8.0);
                let color = if is_error { danger() } else { accent() };
                status_text(ui, text, color);
            }
        });

        if let Some(action) = action {
            self.note = None;
            let result = match action {
                RowAction::Toggle(index) => model.toggle(index).err(),
                RowAction::Up(index) => {
                    model.move_up(index);
                    None
                }
                RowAction::Down(index) => {
                    model.move_down(index);
                    None
                }
            };
            if let Some(message) = result {
                self.note = Some(Note::error(message));
            }
        }
        if revert {
            model.revert();
            self.note = None;
        }
        if save {
            self.note = Some(match model.apply(store) {
                Ok(_) => Note::ok(SAVED),
                Err(error) => Note::error(save_error_text(&error)),
            });
        }
    }
}

fn rows(ui: &mut egui::Ui, model: &PagesModel) -> Option<RowAction> {
    let pages = model.rows();
    let enabled_count = model.enabled_count();
    let mut action = None;
    for (index, page) in pages.iter().enumerate() {
        let (can_up, can_down) = move_allowed(index, pages.len());
        let switch_ok = switch_allowed(page.enabled, enabled_count);
        if let Some(picked) = row(ui, index, page, switch_ok, can_up, can_down) {
            action = Some(picked);
        }
        ui.add_space(6.0);
    }
    action
}

fn row(
    ui: &mut egui::Ui,
    index: usize,
    page: &PageConfig,
    switch_ok: bool,
    can_up: bool,
    can_down: bool,
) -> Option<RowAction> {
    let info = page_info(&page.id)?;
    let mut action = None;
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(width, ROW_HEIGHT), Sense::hover());
    ui.painter()
        .rect_filled(rect, CornerRadius::same(ROW_RADIUS), well());

    let inner = rect.shrink2(vec2(ROW_PAD_X, ROW_PAD_Y));
    let tile_rect = Rect::from_min_size(inner.min, vec2(TILE_SIZE, inner.height()));
    let controls_rect =
        Rect::from_min_max(pos2(inner.right() - CONTROLS_WIDTH, inner.top()), inner.max);
    let text_rect = Rect::from_min_max(
        pos2(tile_rect.right() + CONTROL_GAP, inner.top()),
        pos2(controls_rect.left() - CONTROL_GAP, inner.bottom()),
    );

    tile(ui, tile_rect, page_symbol(info.id), page.enabled);

    let mut text = ui.new_child(
        UiBuilder::new()
            .max_rect(text_rect)
            .layout(Layout::top_down(Align::LEFT)),
    );
    text.spacing_mut().item_spacing.y = 1.0;
    let name_color = if page.enabled { theme::text() } else { muted() };
    text.add(egui::Label::new(RichText::new(info.title).size(15.0).color(name_color)).truncate());
    text.add(
        egui::Label::new(RichText::new(info.description).size(13.0).color(muted())).truncate(),
    );

    let mut controls = ui.new_child(
        UiBuilder::new()
            .max_rect(controls_rect)
            .layout(Layout::left_to_right(Align::Center)),
    );
    controls.spacing_mut().item_spacing.x = CONTROL_GAP;
    let mut on = page.enabled;
    let label = format!("Show {}", info.title);
    let (response, changed) = switch_with(&mut controls, &label, &mut on, switch_ok);
    if !switch_ok {
        response.on_hover_text(LAST_PAGE_TOOLTIP);
    } else if changed {
        action = Some(RowAction::Toggle(index));
    }
    if icon_button(&mut controls, Glyph::Up, can_up, "Move up").clicked() {
        action = Some(RowAction::Up(index));
    }
    if icon_button(&mut controls, Glyph::Down, can_down, "Move down").clicked() {
        action = Some(RowAction::Down(index));
    }
    action
}

/// The row's symbol on a raised tile, drawn in the window's monospace face.
fn tile(ui: &mut egui::Ui, rect: Rect, symbol: &str, on: bool) {
    let color = if on { theme::text() } else { muted() };
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(10), raised());
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        symbol,
        mono_medium(18.0),
        color,
    );
}
