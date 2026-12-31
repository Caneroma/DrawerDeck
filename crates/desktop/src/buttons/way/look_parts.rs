//! The parts of the look that the last page of the way and the column of a
//! chosen button share: the name field, the picture row with "All pictures" (or
//! "More" in the column), and the row of colours. Each draws at one of two
//! scales: the page's, or the column's smaller one.

use eframe::egui::text::{LayoutJob, TextFormat};
use eframe::egui::{self, Id, Rect, Sense, Stroke, TextureHandle, Ui, pos2, vec2};

use super::made;
use super::nav;
use super::options;
use super::parts::{CARD_FACE, CARD_HOVER, CARD_SIDE};
use crate::buttons::choices::Choice;
use crate::buttons::deck::{crossed_out, tint_of};
use crate::look::colors::{CORAL, GREEN, INK, SOFT, TEXT, TRAY, Tint};
use crate::look::fonts;
use crate::look::key;
use crate::macros::colour::SWATCHES;
use deck_host::macros::fixed_look::FixedLook;

/// Where the parts are drawn: the last page of the way, or the column beside the deck.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scale {
    Page,
    Column,
}

/// The ids of the parts, so that the page and the column never share one: a name
/// is in both places, and a focus must go to the place that has it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Ids {
    pick: &'static str,
    more: &'static str,
    swatch: &'static str,
}

impl Scale {
    fn ids(self) -> Ids {
        match self {
            Scale::Page => Ids {
                pick: "way-pick",
                more: "way-all-pictures",
                swatch: "way-swatch",
            },
            Scale::Column => Ids {
                pick: "buttons-edit-pick",
                more: "buttons-edit-more-pictures",
                swatch: "buttons-edit-colour",
            },
        }
    }

    /// The face of a picture: 48 x 46 on the page, 42 x 42 in the column.
    fn pick(self) -> egui::Vec2 {
        match self {
            Scale::Page => vec2(48.0, 46.0),
            Scale::Column => vec2(42.0, 42.0),
        }
    }

    /// The gap between picks and between swatches.
    fn gap(self) -> f32 {
        match self {
            Scale::Page => 9.0,
            Scale::Column => 7.0,
        }
    }

    /// The face of a colour: 48 x 40 on the page, 36 x 36 in the column.
    fn swatch(self) -> egui::Vec2 {
        match self {
            Scale::Page => vec2(48.0, 40.0),
            Scale::Column => vec2(36.0, 36.0),
        }
    }

    fn corner(self) -> f32 {
        match self {
            Scale::Page => 12.0,
            Scale::Column => 11.0,
        }
    }
}

/// The side under a face: the lip of a pick, a swatch and a name's field.
pub const LIP: f32 = 3.0;
/// The most letters the name of the made button takes.
/// A stored button's name in the column takes what a button can have
/// (`MAX_LABEL_CHARS`): the column never shortens a name that is there.
pub const NAME_LENGTH: usize = 24;
/// The name field's height.
pub const NAME_HEIGHT: f32 = 48.0;
/// The words of the name: 17px in a line 22px high, 15px in from the left.
const NAME_SIZE: f32 = 17.0;
const NAME_LINE: f32 = 22.0;
const NAME_SIDE: f32 = 15.0;
const LABEL_SIZE: f32 = 15.0;
/// The names of the seven colours as a person reads them, in `SWATCHES` order.
pub const COLOUR_NAMES: [&str; 7] = [
    "Red",
    "Yellow",
    "Green",
    "Light blue",
    "Blue",
    "Purple",
    "Gray",
];

/// The id of the name field of the made button, the page's and the column's alike.
pub fn name_id() -> Id {
    Id::NULL.with("way-name")
}

/// The name field: 48px high, 24 letters at most, its words at 17px. The ring of
/// the keyboard shows while it has the focus, as the search field's does.
/// Returns the response, so that the caller sees typing and leaving, and the
/// field's place. The way's steering is told of the place by its caller.
pub fn name_box(ui: &mut Ui, id: Id, text: &mut String, limit: usize) -> (egui::Response, Rect) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), NAME_HEIGHT), Sense::hover());
    ui.painter().rect_filled(rect, key::corners(13.0), TRAY);
    let inner = rect.shrink2(vec2(NAME_SIDE, (NAME_HEIGHT - NAME_LINE) / 2.0));
    let edit = egui::TextEdit::singleline(text)
        .id(id)
        .char_limit(limit)
        .font(fonts::text(NAME_SIZE))
        .text_color(TEXT)
        .frame(egui::Frame::NONE)
        .margin(egui::Margin::ZERO);
    let response = crate::buttons::edit_parts::place(ui, inner).add_sized(inner.size(), edit);
    if response.has_focus() && key::keyboard_in_use(ui) {
        key::outline(ui.painter(), rect, 13.0);
    }
    (response, rect)
}

/// Tells the way's steering where a part of the page is. It keeps Tab and the
/// arrows for the way while such a part has the focus, so the column, which has
/// no steering of its own, must not register its parts.
fn register(ui: &Ui, scale: Scale, id: Id, rect: Rect) {
    if scale == Scale::Page {
        nav::register(ui.ctx(), id, rect);
    }
}

/// What the picture row did this frame.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct PictureRow {
    /// The picture pressed, from the library.
    pub picked: Option<&'static str>,
    /// "All pictures" (or "More") was pressed.
    pub all: bool,
}

/// What the picture row shows: the picture the button has, the one it started
/// with, its kind, its colour, how many pictures, and the words of the button
/// after them ("All pictures" on the page, "More" in the column).
pub struct Pictures<'a> {
    pub now: &'a str,
    pub first: &'a str,
    pub choice: Choice,
    pub colour: &'a str,
    pub count: usize,
    pub more: &'a str,
}

/// The picture row: the one the button has lit in its colour, then the ones that
/// fit its kind, `count` in all. `first` is the picture the button started with.
pub fn picture_row(ui: &mut Ui, spec: &Pictures, scale: Scale) -> PictureRow {
    let now = spec.now;
    let row = made::picture_row(now, spec.first, spec.choice, spec.count);
    let tint = tint_of(spec.colour);
    let mut out = PictureRow::default();
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(scale.gap(), scale.gap());
        for name in &row {
            if pick(ui, name, *name == now, tint, scale) {
                out.picked = Some(name);
            }
        }
        out.all = all_pictures(ui, spec.more, scale);
    });
    out
}

/// One picture of the row: a face with its side under it. The one it has is lit
/// in the button's colour. Returns true when it is pressed.
fn pick(ui: &mut Ui, name: &str, on: bool, tint: Tint, scale: Scale) -> bool {
    let id = Id::NULL.with((scale.ids().pick, name));
    let size = scale.pick();
    let (area, _) = ui.allocate_exact_size(size, Sense::hover());
    let response = ui.interact(area, id, Sense::click());
    register(ui, scale, id, area);
    let face = Rect::from_min_size(area.min, size);
    let painter = ui.painter();
    let (fill, side, ink) = if on {
        (tint.bright, tint.deep, INK)
    } else if response.hovered() {
        (CARD_HOVER, CARD_SIDE, TEXT)
    } else {
        (CARD_FACE, CARD_SIDE, TEXT)
    };
    painter.rect_filled(
        face.translate(vec2(0.0, LIP)),
        key::corners(scale.corner()),
        side,
    );
    painter.rect_filled(face, key::corners(scale.corner()), fill);
    if response.has_focus() {
        key::outline(painter, face, scale.corner());
    }
    key::picture(painter, face.center(), name, 26.0, ink);
    let words = name.replace('-', " ");
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, words.clone()));
    response.clicked()
}

/// "All pictures" (or "More"): a face with its words, as wide as they are.
fn all_pictures(ui: &mut Ui, words: &str, scale: Scale) -> bool {
    let id = Id::NULL.with(scale.ids().more);
    let size = scale.pick();
    let width = ui
        .painter()
        .layout_no_wrap(words.to_owned(), fonts::medium(LABEL_SIZE), TEXT)
        .size()
        .x
        + 28.0;
    let (area, _) = ui.allocate_exact_size(vec2(width, size.y), Sense::hover());
    let response = ui.interact(area, id, Sense::click());
    register(ui, scale, id, area);
    let face = Rect::from_min_size(area.min, vec2(width, size.y));
    let painter = ui.painter();
    painter.rect_filled(
        face.translate(vec2(0.0, LIP)),
        key::corners(scale.corner()),
        CARD_SIDE,
    );
    let fill = if response.hovered() {
        CARD_HOVER
    } else {
        CARD_FACE
    };
    painter.rect_filled(face, key::corners(scale.corner()), fill);
    if response.has_focus() {
        key::outline(painter, face, scale.corner());
    }
    painter.text(
        face.center(),
        egui::Align2::CENTER_CENTER,
        words,
        fonts::medium(LABEL_SIZE),
        TEXT,
    );
    response.clicked()
}

/// The seven colours as swatches; the one `colour` names is outlined. Returns the
/// index of the swatch pressed.
pub fn colour_row(ui: &mut Ui, colour: &str, scale: Scale) -> Option<usize> {
    let now = made::colour_name(colour);
    let mut picked = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(scale.gap(), scale.gap());
        for (index, hex) in SWATCHES.iter().enumerate() {
            let on = made::colour_name(hex) == now;
            if swatch(ui, index, on, scale) {
                picked = Some(index);
            }
        }
    });
    picked
}

/// One swatch in its bright colour, with its deep side. Returns true when pressed.
fn swatch(ui: &mut Ui, index: usize, on: bool, scale: Scale) -> bool {
    let id = Id::NULL.with((scale.ids().swatch, index));
    let tint = tint_of(SWATCHES[index]);
    let size = scale.swatch();
    let (area, _) = ui.allocate_exact_size(size, Sense::hover());
    let response = ui.interact(area, id, Sense::click());
    register(ui, scale, id, area);
    let face = Rect::from_min_size(area.min, size);
    let painter = ui.painter();
    painter.rect_filled(
        face.translate(vec2(0.0, LIP)),
        key::corners(scale.corner()),
        tint.deep,
    );
    painter.rect_filled(face, key::corners(scale.corner()), tint.bright);
    if on {
        painter.rect_stroke(
            face.expand(3.0),
            key::corners(scale.corner() + 3.0),
            egui::Stroke::new(3.0, TEXT),
            egui::StrokeKind::Outside,
        );
    }
    if response.has_focus() {
        key::outline(painter, face, scale.corner());
    }
    let words = COLOUR_NAMES[index];
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, words));
    response.clicked()
}

/// The note of a button whose picture and colour the PC shows: a small face of each side,
/// green as it is and coral crossed (none where there is no crossed one), and the words
/// that say there is nothing to choose, the first part of them brighter.
pub fn fixed_note(ui: &mut Ui, look: FixedLook, words: &str) {
    let (crossed, slashed) = crossed_out(look.icon, true);
    let mut faces = vec![(look.icon, false, GREEN.bright, INK)];
    if slashed || crossed != look.icon {
        faces.push((crossed, slashed, CORAL.deep, CORAL.bright));
    }
    options::wish_frame(ui, |ui| {
        let pictures = faces.len() as f32 * (NOTE_PICTURE + NOTE_BETWEEN) - NOTE_BETWEEN;
        let width = ui.available_width();
        // As wide as the boxes of "If you want".
        ui.set_min_width(width);
        let mut job = LayoutJob::default();
        job.wrap.max_width = width - pictures - NOTE_GAP;
        let cut = words.find(',').map_or(0, |at| at + 1);
        for (part, font, color) in [
            (&words[..cut], fonts::medium(NOTE_TEXT), TEXT),
            (&words[cut..], fonts::text(NOTE_TEXT), SOFT),
        ] {
            let format = TextFormat {
                font_id: font,
                color,
                line_height: Some(NOTE_LINE),
                ..TextFormat::default()
            };
            job.append(part, 0.0, format);
        }
        let galley = ui.painter().layout_job(job);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            let size = vec2(pictures, galley.size().y.max(NOTE_PICTURE));
            let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
            let painter = ui.painter();
            let mut left = rect.left();
            for (name, cut, fill, colour) in faces {
                let face = Rect::from_min_size(
                    pos2(left, rect.center().y - NOTE_PICTURE / 2.0),
                    vec2(NOTE_PICTURE, NOTE_PICTURE),
                );
                painter.rect_filled(face, key::corners(11.0), fill);
                key::picture(painter, face.center(), name, 20.0, colour);
                if cut {
                    let half = 10.0;
                    painter.line_segment(
                        [
                            face.center() + vec2(-half, half),
                            face.center() + vec2(half, -half),
                        ],
                        Stroke::new(2.0, colour),
                    );
                }
                left += NOTE_PICTURE + NOTE_BETWEEN;
            }
            ui.add_space(NOTE_GAP);
            ui.add(egui::Label::new(galley));
        });
    });
}

/// The note about a button's logo: its picture, the words (`bold`, then `rest`) and, under them,
/// a button. True when that is pressed.
pub fn logo_note(
    ui: &mut Ui,
    scale: Scale,
    picture: Option<&TextureHandle>,
    (bold, rest): (&str, &str),
    button: Option<&str>,
) -> bool {
    let mut pressed = false;
    options::wish_frame(ui, |ui| {
        ui.set_min_width(ui.available_width());
        let left = picture.map_or(0.0, |_| LOGO_PICTURE + NOTE_GAP);
        let mut job = LayoutJob::default();
        job.wrap.max_width = ui.available_width() - left;
        for (part, font, color) in [
            (bold, fonts::medium(NOTE_TEXT), TEXT),
            (rest, fonts::text(NOTE_TEXT), SOFT),
        ] {
            let format = TextFormat {
                font_id: font,
                color,
                line_height: Some(NOTE_LINE),
                ..TextFormat::default()
            };
            job.append(part, 0.0, format);
        }
        let galley = ui.painter().layout_job(job);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            if let Some(picture) = picture {
                let size = vec2(LOGO_PICTURE, galley.size().y.max(LOGO_PICTURE));
                let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
                let at = Rect::from_center_size(rect.center(), vec2(LOGO_PICTURE, LOGO_PICTURE));
                let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
                ui.painter()
                    .image(picture.id(), at, whole, egui::Color32::WHITE);
                ui.add_space(NOTE_GAP);
            }
            ui.vertical(|ui| {
                ui.add(egui::Label::new(galley));
                if let Some(words) = button {
                    ui.add_space(8.0);
                    let id = Id::NULL.with((scale.ids().pick, "logo", words));
                    let hit = key::button(ui, &key::Button::new(id, words));
                    register(ui, scale, id, hit.response.rect);
                    pressed = hit.acted;
                }
            });
        });
    });
    pressed
}

const LOGO_PICTURE: f32 = 32.0;
const NOTE_PICTURE: f32 = 38.0;
const NOTE_BETWEEN: f32 = 6.0;
const NOTE_GAP: f32 = 14.0;
const NOTE_TEXT: f32 = 15.0;
const NOTE_LINE: f32 = 21.0;
