//! The drawings on the cards of "Microphone" and "Sound": the buttons as they will look, a wheel
//! and a slider. Also the two looks of a mic button beside each other on its last page. Nothing of
//! it is pressed: the card is.

use eframe::egui::{Align2, Color32, Id, Painter, Rect, Sense, Stroke, Ui, WidgetInfo, pos2, vec2};

use super::parts::{self, Card};
use crate::buttons::deck::tint_of;
use crate::look::colors::{INK, LAMP, SOFT, TEXT, TRAY};
use crate::look::fonts;
use crate::look::key::{self, corners};

/// A button as it is drawn here: its name, the word under it, its picture and colour, whether it is
/// lit, and its lamp when it has one.
#[derive(Clone, Copy, Debug)]
pub struct Mini {
    pub name: &'static str,
    pub word: Option<&'static str>,
    pub picture: &'static str,
    pub colour: &'static str,
    pub lit: bool,
    pub lamp: Option<bool>,
}

/// What stands on a card above its words.
#[derive(Clone, Copy, Debug)]
pub enum Art {
    Keys(&'static [Mini]),
    Wheel,
    Slider,
}

/// The height of a card with a drawing, and of the drawing in it.
pub const HEIGHT: f32 = 168.0;
const ART_HEIGHT: f32 = 76.0;
const PAD: f32 = 14.0;
const MINI: f32 = 74.0;
const MINI_HEIGHT: f32 = 70.0;
const LIP: f32 = 4.0;

/// One button drawn in `at`, which is its face; its side stands below.
pub fn key(painter: &Painter, at: Rect, look: &Mini, name: &str) {
    let tint = tint_of(look.colour);
    let radius = at.height() * 0.16;
    let side = if look.lit { tint.lit_side() } else { tint.side };
    let face = if look.lit { tint.bright } else { tint.deep };
    let ink = if look.lit { INK } else { TEXT };
    painter.rect_filled(at.translate(vec2(0.0, LIP)), corners(radius), side);
    painter.rect_filled(at, corners(radius), face);
    let size = at.height() * 0.34;
    let left = at.left() + at.height() * 0.13;
    key::picture(
        painter,
        pos2(left + size / 2.0, at.top() + at.height() * 0.28),
        look.picture,
        size,
        if look.lit { INK } else { tint.bright },
    );
    let words = (at.height() * 0.18).clamp(11.0, 16.0);
    let mut bottom = at.bottom() - at.height() * 0.09;
    if let Some(word) = look.word {
        let font = fonts::text(words - 2.0);
        painter.text(pos2(left, bottom), Align2::LEFT_BOTTOM, word, font, ink);
        bottom -= words;
    }
    // A long name is set smaller, so that it stays on its button.
    let room = at.right() - left - 4.0;
    let wide = painter
        .layout_no_wrap(name.to_owned(), fonts::medium(words), ink)
        .size()
        .x;
    let size = words * (room / wide.max(1.0)).min(1.0);
    painter.text(
        pos2(left, bottom),
        Align2::LEFT_BOTTOM,
        name,
        fonts::medium(size),
        ink,
    );
    if let Some(on) = look.lamp {
        let at = pos2(at.right() - 13.0, at.top() + 13.0);
        painter.circle_filled(at, 6.0, INK);
        if on {
            painter.circle_filled(at, 4.0, LAMP);
        } else {
            painter.circle_stroke(at, 4.0, Stroke::new(2.0, tint.bright));
        }
    }
}

fn art(painter: &Painter, at: Rect, art: &Art) {
    let cyan = tint_of(super::results::CYAN);
    match art {
        Art::Keys(keys) => {
            for (index, look) in keys.iter().enumerate() {
                let left = at.left() + index as f32 * (MINI + 8.0);
                let face = Rect::from_min_size(pos2(left, at.top()), vec2(MINI, MINI_HEIGHT));
                key(painter, face, look, look.name);
            }
        }
        Art::Wheel => {
            let box_at = Rect::from_min_size(at.min, vec2(at.width().min(230.0), ART_HEIGHT));
            painter.rect_filled(box_at, corners(10.0), TRAY);
            let room = box_at.width() - 24.0;
            for dot in 0..24 {
                let x = box_at.left() + 12.0 + room * dot as f32 / 23.0;
                let colour = if dot < 14 { cyan.bright } else { cyan.deep };
                painter.circle_filled(pos2(x, box_at.top() + 14.0), 2.5, colour);
            }
            for bar in 0..22 {
                let x = box_at.left() + 14.0 + (box_at.width() - 28.0) * bar as f32 / 21.0;
                // The middle of the wheel is the nearest, so it is the brightest.
                let near = 1.0 - (bar as f32 - 10.5).abs() / 11.0;
                let shade = 0x30 + (near * 80.0) as u8;
                painter.line_segment(
                    [
                        pos2(x, box_at.top() + 28.0),
                        pos2(x, box_at.bottom() - 10.0),
                    ],
                    Stroke::new(5.0, Color32::from_gray(shade)),
                );
            }
        }
        Art::Slider => {
            let width = at.width().min(220.0);
            let y = at.top() + ART_HEIGHT / 2.0;
            let track = Rect::from_min_size(pos2(at.left(), y - 7.0), vec2(width, 14.0));
            painter.rect_filled(track, corners(7.0), TRAY);
            let filled = Rect::from_min_size(track.min, vec2(width * 0.56, 14.0));
            painter.rect_filled(filled, corners(7.0), cyan.bright);
            let knob = Rect::from_center_size(pos2(filled.right(), y), vec2(32.0, 40.0));
            painter.rect_filled(knob.translate(vec2(0.0, 3.0)), corners(9.0), SOFT);
            painter.rect_filled(knob, corners(9.0), TEXT);
            painter.line_segment(
                [
                    knob.center() - vec2(0.0, 11.0),
                    knob.center() + vec2(0.0, 11.0),
                ],
                Stroke::new(2.5, TRAY),
            );
        }
    }
}

/// A card with a drawing, a title and a line. `now` marks what the stored button does. True when
/// it is pressed.
pub fn card(
    ui: &mut Ui,
    at: Rect,
    id: Id,
    drawing: &Art,
    title: &str,
    line: &str,
    now: bool,
) -> bool {
    let (response, face) = parts::card_face(ui, at, id, Card::Big);
    let Some(face) = face else {
        return false;
    };
    let painter = ui.painter();
    let room = face.width() - 2.0 * PAD;
    let art_at = Rect::from_min_size(face.min + vec2(PAD, PAD), vec2(room, ART_HEIGHT));
    art(painter, art_at, drawing);
    let title_top = art_at.bottom() + 10.0;
    // Beside the title, which is short: the drawing above takes the whole width.
    if now {
        painter.text(
            pos2(face.right() - PAD, title_top + 10.0),
            Align2::RIGHT_CENTER,
            "Now",
            fonts::text(14.0),
            SOFT,
        );
    }
    painter.text(
        pos2(face.left() + PAD, title_top),
        Align2::LEFT_TOP,
        title,
        fonts::medium(17.0),
        TEXT,
    );
    let words = painter.layout(line.to_owned(), fonts::text(14.0), SOFT, room);
    painter.galley(pos2(face.left() + PAD, title_top + 23.0), words, SOFT);
    let name = format!("{title}, {line}");
    response.widget_info(|| WidgetInfo::labeled(eframe::egui::Role::Button, true, name.clone()));
    response.clicked()
}

/// The note under the mic's cards: its two states side by side, and what they mean.
pub fn state_note(ui: &mut Ui, strong: &str, rest: &str) {
    let width = ui.available_width();
    let room = width - 100.0 - 16.0;
    let mut job = eframe::egui::text::LayoutJob::default();
    job.wrap.max_width = room;
    for (words, font, colour) in [
        (strong, fonts::medium(14.0), TEXT),
        (rest, fonts::text(14.0), SOFT),
    ] {
        job.append(
            words,
            0.0,
            eframe::egui::TextFormat {
                font_id: font,
                color: colour,
                ..Default::default()
            },
        );
    }
    let galley = ui.painter().layout_job(job);
    let height = (galley.size().y + 24.0).max(62.0);
    let (at, told) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    let words = format!("{strong}{rest}");
    told.widget_info(|| WidgetInfo::labeled(eframe::egui::Role::Label, true, words.clone()));
    let painter = ui.painter();
    painter.rect_filled(at, corners(14.0), TRAY);
    for (index, (picture, colour)) in [
        ("microphone", super::results::GREEN),
        ("microphone-slash", super::results::CORAL),
    ]
    .into_iter()
    .enumerate()
    {
        let tint = tint_of(colour);
        let left = at.left() + 14.0 + index as f32 * 42.0;
        let square = Rect::from_min_size(pos2(left, at.center().y - 18.0), vec2(36.0, 36.0));
        let (face, ink) = if index == 0 {
            (tint.bright, INK)
        } else {
            (tint.deep, tint.bright)
        };
        painter.rect_filled(square, corners(9.0), face);
        key::picture(painter, square.center(), picture, 20.0, ink);
    }
    let top = at.center().y - galley.size().y / 2.0;
    painter.galley(pos2(at.left() + 108.0, top), galley, TEXT);
}
