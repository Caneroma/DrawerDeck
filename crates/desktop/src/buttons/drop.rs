//! A file dragged onto the window: the layer that says what letting go does, and what it does.
//! A deck file is added as ever; any other file or folder becomes a button. Nothing is lost:
//! while something else is open or not stored, the file is refused with a notice.

use std::f32::consts::PI;
use std::path::PathBuf;

use deck_host::macros::MacroStore;
use eframe::egui::epaint::TextShape;
use eframe::egui::{
    self, Align2, Color32, Context, Id, LayerId, Order, Pos2, Rect, Shape, Stroke, pos2, vec2,
};

use super::actions::Window;
use super::deck::rounded_line;
use super::way::sheet::Find;
use super::way::{Page, Tab};
use super::{ButtonsView, Snapshot};
use crate::look::colors::TEXT;
use crate::look::{bar, fonts, icons};

pub const REFUSED: &str = "Close this first, then drop the file again.";
pub const OPEN_WORDS: &str = "Let go to make a button that opens it";
pub const SEVERAL_WORDS: &str = "Let go to use the first one";
pub const DECK_WORDS: &str = "Let go to add this deck";
const GROUND: Color32 = Color32::from_rgb(0x15, 0x26, 0x4C);
const EDGE: Color32 = Color32::from_rgb(0x74, 0xA8, 0xFF);
const CHIP: Color32 = Color32::from_rgb(0xEE, 0xF2, 0xFA);
const INK: Color32 = Color32::from_rgb(0x0B, 0x11, 0x20);
/// The chip leans 3 degrees.
const LEAN: f32 = -3.0 * PI / 180.0;
const NAME_MOST: f32 = 360.0;

fn is_deck(path: &std::path::Path) -> bool {
    path.extension()
        .is_some_and(|ending| ending.eq_ignore_ascii_case("deck"))
}

/// The files held over the window, or let go on it, that have a place on this PC.
pub(crate) fn held(ctx: &Context) -> Vec<PathBuf> {
    ctx.input(|input| {
        input
            .raw
            .hovered_files
            .iter()
            .filter_map(|file| file.path.clone())
            .filter(|path| !path.as_os_str().is_empty())
            .collect()
    })
}

pub(crate) fn dropped(ctx: &Context) -> Option<PathBuf> {
    ctx.input(|input| {
        input
            .raw
            .dropped_files
            .iter()
            .map(|file| file.path().to_path_buf())
            .find(|path| !path.as_os_str().is_empty())
    })
}

/// What the layer says of `files`.
pub fn layer_words(files: &[PathBuf]) -> &'static str {
    match files {
        [one] if is_deck(one) => DECK_WORDS,
        [_] => OPEN_WORDS,
        _ => SEVERAL_WORDS,
    }
}

impl ButtonsView {
    /// Whether a file let go now would be taken: nothing is in its way, and nothing that is
    /// typed or chosen and not stored would be lost.
    pub(crate) fn takes_file(&self, file: &std::path::Path) -> bool {
        let deck = is_deck(file);
        if self.drop_held
            || self.blocked
            || self.adding.is_some()
            || self.edit.dirty_at.is_some()
            || self.edit.note.is_some()
        {
            return false;
        }
        // The third tab of the sheet asks for a file.
        if let Some(way) = &self.way {
            return !deck && way.page() == &Page::Open && way.tab == Tab::Files;
        }
        match &self.window {
            // "New deck" and its path field are where a deck file is let go.
            Some(Window::DeckPath { .. }) => deck,
            Some(_) => false,
            None => deck || self.new_deck_menu.is_none(),
        }
    }

    /// The notice of a file that was not taken.
    pub(crate) fn refuse_file(&mut self, now: f64) {
        self.refused_file = Some(now);
    }

    /// What a file let go on the window does.
    pub(crate) fn take_dropped_file(&mut self, ctx: &Context, store: &MacroStore, snap: &Snapshot) {
        let Some(path) = dropped(ctx) else {
            return;
        };
        if !self.takes_file(&path) {
            self.refuse_file(ctx.input(|input| input.time));
            ctx.request_repaint();
            return;
        }
        if is_deck(&path) {
            self.window = None;
            self.new_deck_menu = None;
            self.deck_file_chosen(ctx, &path);
            return;
        }
        if self.way.is_none() {
            // The way opens with the third tab behind the button the file makes, for Back.
            self.commit_naming(store, snap);
            self.open_way(ctx, "");
            if let Some(way) = self.way.as_mut() {
                way.tab = Tab::Files;
                way.forward(Page::Open);
            }
        }
        self.way_file_chosen(ctx, store, snap, Find::File, path);
    }

    /// Over everything in `area`, the content of the window: the layer while a file is held
    /// over it, and the notice of one that was refused.
    pub(crate) fn drop_layer(&mut self, ctx: &Context, area: Rect) {
        let files = held(ctx);
        if let Some(first) = files.first()
            && self.takes_file(first)
        {
            paint_layer(ctx, area, &files);
        }
        let Some(at) = self.refused_file else {
            return;
        };
        if !bar::showing(at, ctx.input(|input| input.time)) {
            self.refused_file = None;
            return;
        }
        let width = (area.width() - 48.0).min(460.0);
        egui::Area::new(Id::NULL.with("drop-refused"))
            .order(Order::Tooltip)
            .pivot(Align2::CENTER_BOTTOM)
            .fixed_pos(pos2(area.center().x, area.bottom() - 24.0))
            .show(ctx, |ui| {
                bar::notice(ui, REFUSED, at, width);
            });
    }
}

fn paint_layer(ctx: &Context, area: Rect, files: &[PathBuf]) {
    let painter = ctx.layer_painter(LayerId::new(Order::Tooltip, Id::NULL.with("drop-layer")));
    let sheet = area.shrink2(vec2(16.0, 14.0));
    painter.rect_filled(sheet, 22.0, GROUND);
    let mut edge = rounded_line(sheet.shrink(2.0), 20.0);
    edge.push(edge[0]);
    painter.add(Shape::line(edge, Stroke::new(4.0, EDGE)));
    let name = files[0]
        .file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
    let name = crate::look::key::cut_galley(&painter, &name, fonts::medium(17.0), INK, NAME_MOST);
    let size = vec2(16.0 + 20.0 + 12.0 + name.size().x + 20.0, 50.0);
    let middle = sheet.center() - vec2(0.0, 26.0);
    let turn = egui::emath::Rot2::from_angle(LEAN);
    let turned = |at: Pos2| middle + turn * (at - middle);
    let chip = Rect::from_center_size(middle, size);
    let corners = rounded_line(chip, 14.0).into_iter().map(turned).collect();
    painter.add(Shape::convex_polygon(corners, CHIP, Stroke::NONE));
    if let Some(glyph) = icons::glyph("file-code") {
        let picture = painter.layout_no_wrap(glyph.to_string(), fonts::icon(20.0), INK);
        let at = turned(pos2(chip.left() + 26.0, middle.y));
        painter.add(
            TextShape::new(at - picture.size() / 2.0, picture, INK)
                .with_angle_and_anchor(LEAN, Align2::CENTER_CENTER),
        );
    }
    let at = turned(pos2(chip.left() + 48.0 + name.size().x / 2.0, middle.y));
    painter.add(
        TextShape::new(at - name.size() / 2.0, name, INK)
            .with_angle_and_anchor(LEAN, Align2::CENTER_CENTER),
    );
    painter.text(
        pos2(middle.x, chip.bottom() + 36.0),
        Align2::CENTER_CENTER,
        layer_words(files),
        fonts::medium(22.0),
        TEXT,
    );
}

#[cfg(test)]
#[path = "drop_tests.rs"]
mod tests;
