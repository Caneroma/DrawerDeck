//! The Voice tile of Discord as the window draws it, as the devices draw it
//! (`web/public/js/deck/voice-model.js` and `voice-tile.js`): the channel and its server,
//! the time in it, the people in it (a ring round who talks, a mic on who is muted) and the
//! keys of mic, sound and leave, on a sunk tile. The model is pure; `paint` only draws what it
//! says.

use std::sync::Arc;

use deck_protocol::Voice;
use deck_protocol::voice::Person;
use eframe::egui::epaint::{Mesh, Vertex};
use eframe::egui::{
    Align, Align2, Color32, ColorImage, Context, Galley, Id, Painter, Rect, Shape, Stroke,
    StrokeKind, TextureHandle, TextureOptions, pos2, text::LayoutJob, vec2,
};

use super::app_tile::counted;
use super::way::app_pick;
use crate::look::colors::{
    AMBER, BLUE, CONNECTED, CORAL, CYAN_TINT, GREEN, INK, LINE, MARKER, SLATE, SOFT, TEXT, Tint,
    VIOLET,
};
use crate::look::{control, fonts, key};

/// The faces a tile takes: six on the 4 by 2 tile, three on the 2 by 1 one.
const ROOM_TILE: usize = 6;
const ROOM_SMALL: usize = 3;
/// The colours a face takes, by its name: the same name is the same colour on every device.
const FACE_TINTS: [Tint; 7] = [CORAL, CYAN_TINT, VIOLET, AMBER, SLATE, GREEN, BLUE];
/// The channels a tile with no channel offers to join.
const JOIN_KEYS: usize = 2;
/// A sunk tile's ground and thin edge, as the timer at rest and the AI limits.
const GROUND: Color32 = Color32::from_rgb(0x0E, 0x16, 0x28);
const EDGE: Color32 = Color32::from_rgb(0x2A, 0x37, 0x53);
/// The side under the channel's key.
const NAME_SIDE: Color32 = Color32::from_rgb(0x0A, 0x10, 0x1D);
/// The tile's size on a phone, the 4 by 2 and the 2 by 1; a smaller tile is drawn smaller.
const TILE: (f32, f32) = (300.0, 170.0);
const SMALL: (f32, f32) = (174.0, 82.0);
/// Below this share of `TILE` the server's name is too small to read and is left out.
const SERVER_FROM: f32 = 0.75;

/// The state of the person's Discord voice, as the Voice tile reads it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// The PC has not sent a state yet.
    Wait,
    Closed,
    NotConnected,
    Looking,
    Alone,
    InChannel,
}

/// One face of the people in the channel.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Face {
    pub name: String,
    pub initial: char,
    /// The index of the face's colour in `FACE_TINTS`.
    pub colour: usize,
    pub talks: bool,
    pub muted: bool,
    /// The wire id of the person's picture; empty for none, or until it has come.
    pub picture: String,
}

/// What the tile shows now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct View {
    pub status: Status,
    /// The channel's name, else the words of the state.
    pub title: String,
    pub server: String,
    pub time: String,
    pub faces: Vec<Face>,
    /// The people that do not fit; none on the 2 by 1 tile, which has no count.
    pub rest: usize,
    pub muted: bool,
    pub deafened: bool,
    /// The names of the channels offered while in none; none on the 2 by 1 tile.
    pub joins: Vec<String>,
    /// "Mic and sound" is off on the PC: no Mute and no Deafen keys.
    pub mute_off: bool,
    /// "Join and leave channels" is off on the PC: no Leave and no Join keys, and the channel's
    /// name is plain text with no caret.
    pub join_off: bool,
}

/// The status of a state number as the PC sends it (`VoiceState`).
pub fn status_of(state: i32) -> Status {
    match state {
        1 => Status::Closed,
        2 => Status::NotConnected,
        3 => Status::Looking,
        4 => Status::Alone,
        5 => Status::InChannel,
        _ => Status::Wait,
    }
}

/// The colour index of a name: the hash the devices use, so the same name has the same face.
pub fn colour_of(name: &str) -> usize {
    let hash = name.chars().fold(0u32, |hash, ch| {
        hash.wrapping_mul(31).wrapping_add(ch as u32)
    });
    (hash % FACE_TINTS.len() as u32) as usize
}

/// The letter of a face: the first letter or digit of the name, so "~Mira" gives M; without one,
/// the first character; for an empty name, "?".
fn initial_of(name: &str) -> char {
    let letter = name
        .chars()
        .find(|ch| ch.is_alphanumeric())
        .or_else(|| name.trim().chars().next());
    letter.map_or('?', |ch| ch.to_uppercase().next().unwrap_or(ch))
}

fn face_of(person: &Person) -> Face {
    Face {
        name: person.name.clone(),
        initial: initial_of(&person.name),
        colour: colour_of(&person.name),
        talks: person.talks,
        muted: person.muted,
        picture: person.picture.clone(),
    }
}

/// What the Voice tile shows for the PC's `voice`, at the PC's clock `now` (milliseconds).
/// `small` is the 2 by 1 tile.
pub fn view_of(voice: &Voice, small: bool, now: u64) -> View {
    let status = status_of(voice.state);
    let in_channel = status == Status::InChannel;
    let people: &[Person] = if in_channel { &voice.people } else { &[] };
    let room = if small { ROOM_SMALL } else { ROOM_TILE };
    let title = match status {
        Status::InChannel => voice.channel.clone(),
        Status::Alone => "Not in a voice channel".to_string(),
        Status::Closed => "Discord is closed".to_string(),
        Status::NotConnected => "Connect Discord on the PC".to_string(),
        Status::Looking => "Looking for Discord".to_string(),
        Status::Wait => String::new(),
    };
    View {
        status,
        title,
        server: if in_channel && !small {
            voice.server.clone()
        } else {
            String::new()
        },
        time: if in_channel && voice.since_ms > 0 {
            counted(now.saturating_sub(voice.since_ms), false)
        } else {
            String::new()
        },
        faces: people.iter().take(room).map(face_of).collect(),
        rest: if small {
            0
        } else {
            people.len().saturating_sub(room)
        },
        muted: voice.muted,
        deafened: voice.deafened,
        mute_off: voice.mute_off,
        join_off: voice.join_off,
        joins: if status == Status::Alone && !small && !voice.join_off {
            voice
                .channels
                .iter()
                .filter(|channel| !channel.here)
                .take(JOIN_KEYS)
                .map(|channel| channel.name.clone())
                .collect()
        } else {
            Vec::new()
        },
    }
}

/// The texture of a person's picture: decoded once and kept in the window's memory. None when the
/// picture is not kept by the link (yet), and then the letter stands.
fn picture(ctx: &Context, wire: &str) -> Option<TextureHandle> {
    if wire.is_empty() {
        return None;
    }
    let id = Id::unique(("voice-picture", wire));
    if let Some(texture) = ctx.data(|data| data.get_temp::<TextureHandle>(id)) {
        return Some(texture);
    }
    let png = app_pick::picture_now(wire)?;
    let image = image::load_from_memory_with_format(&png, image::ImageFormat::Png)
        .ok()?
        .to_rgba8();
    let size = [image.width() as usize, image.height() as usize];
    let colour = ColorImage::from_rgba_unmultiplied(size, image.as_raw());
    let texture = ctx.load_texture(
        format!("voice-picture-{wire}"),
        colour,
        TextureOptions::LINEAR,
    );
    ctx.data_mut(|data| data.insert_temp(id, texture.clone()));
    Some(texture)
}

/// Paints the tile in `rect`, sunk, with its outline while chosen.
pub fn paint(painter: &Painter, rect: Rect, view: &View, small: bool, chosen: bool) {
    painter.rect_filled(rect, key::corners(control::RADIUS), GROUND);
    painter.rect_stroke(
        rect,
        key::corners(control::RADIUS),
        Stroke::new(1.5, EDGE),
        StrokeKind::Inside,
    );
    let (wide, high) = if small { SMALL } else { TILE };
    let k = (rect.width() / wide).min(rect.height() / high).min(1.0);
    let tile = Draw { painter, k };
    match (view.status, small) {
        (Status::InChannel, false) => tile.channel(rect, view),
        (Status::InChannel, true) => tile.channel_small(rect, view),
        (Status::Alone, false) => tile.alone(rect, view),
        (Status::Closed, true) => tile.raised(
            rect.with_max_y(rect.bottom() - 4.0 * k),
            control::RADIUS,
            BLUE,
            false,
            &[("Open Discord", 14.0, true)],
        ),
        (_, true) => tile.words(rect, view),
        (_, false) => tile.flat(rect, view),
    }
    if chosen {
        control::outline(painter, rect);
    }
}

/// The painter and the share of the phone's size everything is drawn at.
struct Draw<'a> {
    painter: &'a Painter,
    k: f32,
}

impl Draw<'_> {
    /// One line of words, ending in dots where `room` is too narrow.
    fn line(&self, text: &str, size: f32, medium: bool, colour: Color32, room: f32) -> Arc<Galley> {
        let size = size * self.k;
        let font = if medium {
            fonts::medium(size)
        } else {
            fonts::text(size)
        };
        let mut job = LayoutJob::simple_singleline(text.to_owned(), font, colour);
        job.wrap = eframe::egui::text::TextWrapping::truncate_at_width(room.max(0.0));
        self.painter.layout_job(job)
    }

    /// Words centred in `room`, on two lines where one is too short.
    fn wrapped(&self, room: f32, text: &str, size: f32, colour: Color32) -> Arc<Galley> {
        let font = fonts::medium(size * self.k);
        let mut job = LayoutJob::simple(text.to_owned(), font, colour, room);
        job.halign = Align::Center;
        job.wrap.max_rows = 2;
        self.painter.layout_job(job)
    }

    /// Paints `galley` in the middle of `at` and returns the room it takes.
    fn centred(&self, at: Rect, galley: Arc<Galley>) -> Rect {
        let size = galley.size();
        let top = pos2(at.center().x, at.center().y - size.y / 2.0);
        self.painter.galley(top, galley, SOFT);
        Rect::from_center_size(at.center(), size)
    }

    fn mid(&self, galley: Arc<Galley>, left: f32, centre_y: f32, colour: Color32) {
        let at = pos2(left, centre_y - galley.size().y / 2.0);
        self.painter.galley(at, galley, colour);
    }

    /// A raised key on its side, with its lines of words one under the other. `lit` is the
    /// bright face with dark words, else the deep face with light ones.
    fn raised(&self, cap: Rect, radius: f32, tint: Tint, lit: bool, lines: &[(&str, f32, bool)]) {
        let (face, ink) = if lit {
            (tint.bright, INK)
        } else {
            (tint.deep, TEXT)
        };
        let side = cap.translate(vec2(0.0, 4.0 * self.k));
        self.painter
            .rect_filled(side, key::corners(radius), tint.side);
        key::paint_face(
            self.painter,
            cap,
            radius,
            face,
            Some(if lit { 30.0 } else { 14.0 }),
        );
        let galleys: Vec<_> = lines
            .iter()
            .map(|&(text, size, medium)| {
                self.line(text, size, medium, ink, cap.width() - 8.0 * self.k)
            })
            .collect();
        let mut y = cap.center().y - galleys.iter().map(|g| g.size().y).sum::<f32>() / 2.0;
        for galley in galleys {
            let size = galley.size();
            self.painter
                .galley(pos2(cap.center().x - size.x / 2.0, y), galley, ink);
            y += size.y;
        }
    }

    /// The channel's key: the sunk tiles' raised name, with its caret.
    fn name_key(&self, cap: Rect, radius: f32) {
        let k = self.k;
        self.painter.rect_filled(
            cap.translate(vec2(0.0, 3.0 * k)),
            key::corners(radius),
            NAME_SIDE,
        );
        key::paint_face(self.painter, cap, radius, LINE, Some(8.0));
    }

    fn caret(&self, centre_x: f32, centre_y: f32, size: f32) {
        let at = pos2(centre_x, centre_y);
        key::picture(self.painter, at, "caret-down", size * self.k, SOFT);
    }

    /// The top row of the 4 by 2 tile: the channel's key and the time. What does not fit
    /// gives way: the server, then the time, and the name ends in dots. Returns its bottom.
    fn head(&self, inner: Rect, view: &View) -> f32 {
        let k = self.k;
        let (pad, gap, caret) = (12.0 * k, 10.0 * k, 14.0 * k);
        let plain = view.join_off;
        let extra = 2.0 * pad + if plain { 0.0 } else { gap + caret };
        let natural =
            |text: &str, size, medium| self.line(text, size, medium, TEXT, f32::INFINITY).size().x;
        let name_w = natural(&view.title, 15.0, true);
        let server_w = natural(&view.server, 12.0, false);
        let time = self.line(&view.time, 13.0, false, SOFT, inner.width());
        let time_w = if view.time.is_empty() {
            0.0
        } else {
            time.size().x + 8.0 * k
        };
        let server = !view.server.is_empty()
            && k >= SERVER_FROM
            && server_w.max(name_w) + extra + time_w <= inner.width();
        let show_time = time_w > 0.0 && name_w + extra + time_w <= inner.width();
        let room = inner.width() - if show_time { time_w } else { 0.0 } - extra;
        let widest = if server { name_w.max(server_w) } else { name_w };
        let cap = Rect::from_min_size(
            inner.min,
            vec2(
                widest.min(room) + extra,
                if server { 40.0 } else { 32.0 } * k,
            ),
        );
        if !plain {
            self.name_key(cap, 12.0 * k);
        }
        let name = self.line(&view.title, 15.0, true, TEXT, room);
        let left = cap.left() + pad;
        if server {
            let small = self.line(&view.server, 12.0, false, SOFT, room);
            let top = cap.center().y - (name.size().y + small.size().y) / 2.0;
            let next = top + name.size().y;
            self.painter.galley(pos2(left, top), name, TEXT);
            self.painter.galley(pos2(left, next), small, SOFT);
        } else {
            self.mid(name, left, cap.center().y, TEXT);
        }
        if !plain {
            self.caret(cap.right() - pad - caret / 2.0, cap.center().y, 14.0);
        }
        if show_time {
            let left = inner.right() - time.size().x;
            self.mid(time, left, cap.center().y, SOFT);
        }
        cap.bottom() + 3.0 * k
    }

    fn inner(&self, rect: Rect) -> Rect {
        rect.shrink2(vec2(12.0, 10.0) * self.k)
    }

    /// The row of equal keys at the bottom of the 4 by 2 tile.
    fn keys(&self, inner: Rect, count: usize) -> impl Iterator<Item = Rect> + use<> {
        let k = self.k;
        let gap = 8.0 * k;
        let width = (inner.width() - gap * (count as f32 - 1.0)) / count as f32;
        let (left, bottom) = (inner.left(), inner.bottom() - 4.0 * k);
        (0..count).map(move |at| {
            Rect::from_min_size(
                pos2(left + at as f32 * (width + gap), bottom - 46.0 * k),
                vec2(width, 46.0 * k),
            )
        })
    }

    fn channel(&self, rect: Rect, view: &View) {
        let k = self.k;
        let inner = self.inner(rect);
        let head = self.head(inner, view);
        let count = usize::from(!view.mute_off) * 2 + usize::from(!view.join_off);
        let cells: Vec<Rect> = self.keys(inner, count).collect();
        let radius = 12.0 * k;
        let (mic, sound) = (
            if view.muted { "Muted" } else { "Mic on" },
            if view.deafened {
                "Deafened"
            } else {
                "Sound on"
            },
        );
        let two = |label, word| [(label, 14.0, true), (word, 13.0, false)];
        let tint = |off: bool| if off { CORAL } else { GREEN };
        let mut cells = cells.iter().copied();
        if !view.mute_off
            && let (Some(mic_cell), Some(sound_cell)) = (cells.next(), cells.next())
        {
            self.raised(
                mic_cell,
                radius,
                tint(view.muted),
                !view.muted,
                &two("Mute", mic),
            );
            self.raised(
                sound_cell,
                radius,
                tint(view.deafened),
                !view.deafened,
                &two("Deafen", sound),
            );
        }
        if let Some(leave) = cells.next().filter(|_| !view.join_off) {
            self.raised(leave, radius, CORAL, false, &[("Leave", 15.0, true)]);
        }
        // With no key the faces stand in the middle of the free height.
        let keys_top = self.keys(inner, count).next().map(|cell| cell.top());
        let space = keys_top.unwrap_or(inner.bottom()) - head;
        let size = (38.0 * k).min(space - 9.0 * k);
        let gap = 8.0 * k;
        let fit = ((inner.width() + gap) / (size + gap)).floor() as usize;
        let people = view.faces.len() + view.rest;
        let shown = if people > view.faces.len().min(fit) {
            view.faces.len().min(fit.saturating_sub(1))
        } else {
            people
        };
        // As on the devices, the faces stand by the keys: spare height stays above them.
        let centre_y = match keys_top {
            Some(top) => (top - 11.0 * k - size / 2.0).max(head + space / 2.0),
            None => head + space / 2.0,
        };
        let mut at = pos2(inner.left() + size / 2.0, centre_y);
        for face in &view.faces[..shown] {
            self.face(at, size / 2.0, face);
            at.x += size + gap;
        }
        if people > shown {
            self.painter.circle_filled(at, size / 2.0, MARKER);
            self.painter.text(
                at,
                Align2::CENTER_CENTER,
                format!("+{}", people - shown),
                fonts::medium(14.0 * k),
                TEXT,
            );
        }
    }

    /// One face, `radius` round: the ring with its dark gap while it talks, the small crossed
    /// mic while muted.
    fn face(&self, at: eframe::egui::Pos2, radius: f32, face: &Face) {
        let part = radius / 19.0;
        if face.talks {
            self.painter
                .circle_filled(at, radius + 4.5 * part.max(0.7), CONNECTED);
            self.painter
                .circle_filled(at, radius + 2.0 * part.max(0.7), GROUND);
        }
        self.painter
            .circle_filled(at, radius, FACE_TINTS[face.colour].bright);
        match picture(self.painter.ctx(), &face.picture) {
            Some(texture) => self.picture(at, radius, &texture),
            None => {
                self.painter.text(
                    at,
                    Align2::CENTER_CENTER,
                    face.initial.to_string(),
                    fonts::medium(radius * 0.8),
                    INK,
                );
            }
        }
        if face.muted {
            let badge = at + vec2(radius, radius) * 0.72;
            self.painter.circle_filled(badge, radius * 0.47, INK);
            key::picture(
                self.painter,
                badge,
                "microphone-slash",
                radius * 0.63,
                CORAL.bright,
            );
        }
    }

    /// The picture inside the round face: a fan of triangles, so its edge stays round.
    fn picture(&self, at: eframe::egui::Pos2, radius: f32, texture: &TextureHandle) {
        const STEPS: u32 = 32;
        let mut mesh = Mesh::with_texture(texture.id());
        let uv = |point: eframe::egui::Pos2| {
            pos2(
                0.5 + (point.x - at.x) / (2.0 * radius),
                0.5 + (point.y - at.y) / (2.0 * radius),
            )
        };
        mesh.vertices.push(Vertex {
            pos: at,
            uv: pos2(0.5, 0.5),
            color: Color32::WHITE,
        });
        for step in 0..=STEPS {
            let angle = step as f32 / STEPS as f32 * std::f32::consts::TAU;
            let point = at + vec2(angle.cos(), angle.sin()) * radius;
            mesh.vertices.push(Vertex {
                pos: point,
                uv: uv(point),
                color: Color32::WHITE,
            });
        }
        for step in 1..=STEPS {
            mesh.add_triangle(0, step, step + 1);
        }
        self.painter.add(Shape::mesh(mesh));
    }

    /// In a channel, 2 by 1: the channel's key over the faces and the time, the Mute key at
    /// the right over the whole height.
    fn channel_small(&self, rect: Rect, view: &View) {
        let k = self.k;
        let inner = rect.shrink2(vec2(6.0, 5.0) * k);
        let mic_w = (rect.width() * 0.3).clamp(44.0 * k, 64.0 * k);
        let mic = Rect::from_min_max(
            pos2(inner.right() - mic_w, inner.top()),
            pos2(inner.right(), inner.bottom() - 4.0 * k),
        );
        let column = if view.mute_off {
            inner
        } else {
            let word = if view.muted { "Muted" } else { "Mic on" };
            self.raised(
                mic,
                12.0 * k,
                if view.muted { CORAL } else { GREEN },
                !view.muted,
                &[("Mute", 14.0, true), (word, 13.0, false)],
            );
            inner.with_max_x(mic.left() - 6.0 * k)
        };

        let plain = view.join_off;
        let (pad, gap, caret) = (6.0 * k, 4.0 * k, 12.0 * k);
        let extra = 2.0 * pad + if plain { 0.0 } else { gap + caret };
        let name = self.line(&view.title, 14.0, true, TEXT, column.width() - extra);
        let cap = Rect::from_min_size(column.min, vec2(name.size().x + extra, 22.0 * k));
        if plain {
            self.mid(name, cap.left() + pad, cap.center().y, TEXT);
        } else {
            self.name_key(cap, 8.0 * k);
            self.mid(name, cap.left() + pad, cap.center().y, TEXT);
            self.caret(cap.right() - pad - caret / 2.0, cap.center().y, 12.0);
        }

        let size = 22.0 * k;
        let step = size - 5.0 * k;
        let centre_y = column.bottom() - 4.0 * k - size / 2.0;
        let left = column.left() + 4.0 * k + size / 2.0;
        // Each face lies over the one before it, as on the devices.
        for (at, face) in view.faces.iter().enumerate() {
            self.face(pos2(left + at as f32 * step, centre_y), size / 2.0, face);
        }
        let faces_end = match view.faces.len() {
            0 => column.left(),
            count => left + (count - 1) as f32 * step + size / 2.0,
        };
        let time = self.line(&view.time, 12.0, false, SOFT, column.width());
        let time_left = column.right() - time.size().x;
        if !view.time.is_empty() && time_left >= faces_end + 4.0 * k {
            self.mid(time, time_left, centre_y, SOFT);
        }
    }

    /// In no channel, 4 by 2: the words as the channel's key, the channels to join below.
    fn alone(&self, rect: Rect, view: &View) {
        let k = self.k;
        let inner = self.inner(rect);
        self.head(inner, view);
        let cells = self.keys(inner, JOIN_KEYS);
        for (cell, channel) in cells.zip(&view.joins) {
            let words = format!("Join {channel}");
            self.raised(cell, 12.0 * k, BLUE, false, &[(&words, 15.0, true)]);
        }
    }

    /// Nothing to show, 4 by 2: the sentence in the middle, and Open Discord while it is closed.
    fn flat(&self, rect: Rect, view: &View) {
        let k = self.k;
        let inner = self.inner(rect);
        let words = self.wrapped(inner.width(), &view.title, 16.0, SOFT);
        if view.status != Status::Closed {
            self.centred(inner, words);
            return;
        }
        let words = self.centred(inner.translate(vec2(0.0, -34.0 * k)), words);
        let cap = Rect::from_min_size(
            pos2(
                inner.center().x - inner.width() * 0.31,
                words.bottom() + 12.0 * k,
            ),
            vec2(inner.width() * 0.62, 52.0 * k),
        );
        self.raised(cap, 12.0 * k, BLUE, false, &[("Open Discord", 15.0, true)]);
    }

    /// Nothing to show, 2 by 1: the words take the whole tile; in no channel they are a key.
    fn words(&self, rect: Rect, view: &View) {
        let k = self.k;
        let inner = rect.shrink2(vec2(10.0, 6.0) * k);
        let alone = view.status == Status::Alone;
        let colour = if alone { TEXT } else { SOFT };
        let words = self.wrapped(inner.width() - 8.0 * k, &view.title, 14.0, colour);
        if alone {
            let room = Rect::from_center_size(inner.center(), words.size() + vec2(12.0, 8.0) * k);
            self.name_key(room, 8.0 * k);
        }
        self.centred(inner, words);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use deck_protocol::VoiceState;
    use eframe::egui::{Context, FontDefinitions, RawInput, Shape};

    fn person(name: &str, talks: bool, muted: bool) -> Person {
        Person {
            name: name.to_string(),
            talks,
            muted,
            me: false,
            picture: String::new(),
            ..Default::default()
        }
    }

    fn voice(state: VoiceState, people: Vec<Person>) -> Voice {
        Voice {
            people_hidden: false,
            mute_off: false,
            join_off: false,
            state: state as i32,
            channel: "Gaming".to_string(),
            server: "Night Owls".to_string(),
            since_ms: 1_000,
            people,
            muted: false,
            deafened: false,
            channels: Vec::new(),
            sound: None,
        }
    }

    #[test]
    fn each_state_number_is_its_status_and_the_unknown_one_waits() {
        assert_eq!(status_of(VoiceState::Closed as i32), Status::Closed);
        assert_eq!(
            status_of(VoiceState::NotConnected as i32),
            Status::NotConnected
        );
        assert_eq!(status_of(VoiceState::Looking as i32), Status::Looking);
        assert_eq!(status_of(VoiceState::Alone as i32), Status::Alone);
        assert_eq!(status_of(VoiceState::InChannel as i32), Status::InChannel);
        assert_eq!(status_of(0), Status::Wait);
    }

    #[test]
    fn a_channel_shows_its_name_server_and_time_and_the_people_that_fit() {
        let people: Vec<Person> = (0..8)
            .map(|i| person(&format!("P{i}"), false, false))
            .collect();
        let view = view_of(&voice(VoiceState::InChannel, people), false, 61_000);
        assert_eq!(view.title, "Gaming");
        assert_eq!(view.server, "Night Owls");
        assert_eq!(view.time, "1:00");
        assert_eq!(view.faces.len(), ROOM_TILE);
        assert_eq!(view.rest, 2);
        assert_eq!(view.status, Status::InChannel);
        assert!(view.joins.is_empty());
    }

    #[test]
    fn the_small_tile_has_three_faces_and_no_count_or_server() {
        let people: Vec<Person> = (0..5)
            .map(|i| person(&format!("P{i}"), false, false))
            .collect();
        let view = view_of(&voice(VoiceState::InChannel, people), true, 2_000);
        assert_eq!(view.faces.len(), ROOM_SMALL);
        assert_eq!(view.rest, 0);
        assert_eq!(view.server, "");
    }

    #[test]
    fn a_closed_or_unknown_discord_has_the_words_of_the_state() {
        let closed = view_of(&voice(VoiceState::Closed, Vec::new()), false, 0);
        assert_eq!(closed.title, "Discord is closed");
        let not = view_of(&voice(VoiceState::NotConnected, Vec::new()), false, 0);
        assert_eq!(not.title, "Connect Discord on the PC");
        let looking = view_of(&voice(VoiceState::Looking, Vec::new()), false, 0);
        assert_eq!(looking.title, "Looking for Discord");
        let waiting = view_of(&voice(VoiceState::Unspecified, Vec::new()), false, 0);
        assert!(waiting.title.is_empty() && waiting.time.is_empty());
    }

    #[test]
    fn in_no_channel_the_last_two_others_are_offered_on_the_big_tile_only() {
        let mut v = voice(VoiceState::Alone, Vec::new());
        v.channels = ["Here", "Work", "Lounge", "Music"]
            .map(|name| deck_protocol::voice::VoiceChannel {
                name: name.to_string(),
                here: name == "Here",
                ..Default::default()
            })
            .to_vec();
        let view = view_of(&v, false, 0);
        assert_eq!(view.title, "Not in a voice channel");
        assert_eq!(view.joins, ["Work", "Lounge"]);
        assert!(view_of(&v, true, 0).joins.is_empty());
    }

    #[test]
    fn a_name_has_the_same_colour_every_time_and_an_initial_of_its_first_letter() {
        assert_eq!(colour_of("Sam"), colour_of("Sam"));
        assert!(colour_of("Sam") < FACE_TINTS.len());
        assert_eq!(face_of(&person("alex", false, false)).initial, 'A');
        assert_eq!(face_of(&person("", false, false)).initial, '?');
    }

    #[test]
    fn the_letter_skips_signs_in_front_of_the_name() {
        assert_eq!(initial_of("~Mira"), 'M');
        assert_eq!(initial_of("[AFK] Jo"), 'A');
        assert_eq!(initial_of("7 seas"), '7');
        assert_eq!(initial_of("**"), '*');
    }

    #[test]
    fn a_muted_person_and_a_muted_mic_are_shown_in_the_view() {
        let mut v = voice(VoiceState::InChannel, vec![person("Mia", false, true)]);
        v.muted = true;
        let view = view_of(&v, false, 2_000);
        assert!(view.faces[0].muted);
        assert!(view.muted && !view.deafened);
    }

    #[test]
    fn the_keys_are_named_as_in_discord_with_their_state_words() {
        let mut v = voice(VoiceState::InChannel, vec![person("Mia", false, false)]);
        let (_, words) = drawn(&view_of(&v, false, 2_000), false, TILE);
        for word in ["Mute", "Mic on", "Deafen", "Sound on", "Leave"] {
            assert!(words.iter().any(|w| w == word), "{word}: {words:?}");
        }
        v.muted = true;
        v.deafened = true;
        let (_, words) = drawn(&view_of(&v, false, 2_000), false, TILE);
        for word in ["Muted", "Deafened"] {
            assert!(words.iter().any(|w| w == word), "{word}: {words:?}");
        }
    }

    /// Every shape the tile of `view` draws at `size`: what reaches out of it, and its words.
    fn drawn(view: &View, small: bool, size: (f32, f32)) -> (Vec<Rect>, Vec<String>) {
        let ctx = Context::default();
        let mut fonts = FontDefinitions::default();
        crate::look::fonts::add_to(&mut fonts);
        ctx.set_fonts(fonts);
        let rect = Rect::from_min_size(pos2(50.0, 50.0), vec2(size.0, size.1));
        let mut output = ctx.run_ui(RawInput::default(), |ui| {
            paint(ui.painter(), rect, view, small, false);
        });
        output.textures_delta.clear();
        let mut out = Vec::new();
        let mut words = Vec::new();
        for clipped in &output.shapes {
            let bounds = clipped.shape.visual_bounding_rect();
            if bounds.is_positive() && !rect.expand(0.5).contains_rect(bounds) {
                out.push(bounds);
            }
            if let Shape::Text(text) = &clipped.shape {
                words.push(text.galley.text().to_string());
            }
        }
        (out, words)
    }

    #[test]
    fn a_key_switched_off_on_the_pc_is_not_drawn_and_a_channel_name_with_joins_off_is_plain() {
        let mut in_channel = voice(VoiceState::InChannel, vec![person("Sam", false, false)]);
        in_channel.mute_off = true;
        let view = view_of(&in_channel, false, 2_000);
        assert!(view.mute_off && !view.join_off);
        let (_, words) = drawn(&view, false, TILE);
        assert!(
            !words.iter().any(|w| w == "Mute" || w == "Deafen"),
            "{words:?}"
        );
        assert!(words.iter().any(|w| w == "Leave"), "{words:?}");

        in_channel.join_off = true;
        let view = view_of(&in_channel, false, 2_000);
        let (_, words) = drawn(&view, false, TILE);
        assert!(!words.iter().any(|w| w == "Leave"), "{words:?}");
        assert!(
            !words.iter().any(|w| w == "Mute" || w == "Deafen"),
            "{words:?}"
        );

        let mut small_no_mic = voice(VoiceState::InChannel, vec![person("Sam", false, false)]);
        small_no_mic.mute_off = true;
        let view = view_of(&small_no_mic, true, 2_000);
        let (out, words) = drawn(&view, true, SMALL);
        assert!(!words.iter().any(|w| w == "Mute"), "{words:?}");
        assert!(out.is_empty(), "nothing outside the tile: {out:?}");
    }

    #[test]
    fn nothing_is_drawn_outside_the_tile_in_any_state_at_its_smallest() {
        let long = "A very long name of a channel that never ends";
        let mut full = voice(
            VoiceState::InChannel,
            (0..9)
                .map(|i| person(&format!("P{i}"), true, true))
                .collect(),
        );
        full.channel = long.to_string();
        full.server = long.to_string();
        full.muted = true;
        let mut alone = voice(VoiceState::Alone, Vec::new());
        alone.channels = vec![
            deck_protocol::voice::VoiceChannel {
                name: long.to_string(),
                ..Default::default()
            };
            2
        ];
        let states = [
            full,
            alone,
            voice(VoiceState::Closed, Vec::new()),
            voice(VoiceState::NotConnected, Vec::new()),
            voice(VoiceState::Looking, Vec::new()),
        ];
        // The window's deck at 1000x640, the New button preview, and smaller still.
        for (small, size) in [
            (false, (348.0, 166.0)),
            (false, (228.0, 114.0)),
            (false, (200.0, 100.0)),
            (true, (168.0, 75.0)),
            (true, (130.0, 62.0)),
        ] {
            for state in &states {
                let view = view_of(state, small, 90_000_000);
                let (out, _) = drawn(&view, small, size);
                assert!(out.is_empty(), "{:?} {size:?}: {out:?}", view.status);
            }
        }
    }

    #[test]
    fn a_long_server_gives_way_before_the_time_and_the_faces_after_the_third() {
        let people = (0..8).map(|i| person(&format!("P{i}"), false, false));
        let mut v = voice(VoiceState::InChannel, people.collect());
        v.server = "A server with a very long name that cannot fit".to_string();
        let view = view_of(&v, false, 61_000);
        let (_, words) = drawn(&view, false, (348.0, 166.0));
        assert!(!words.contains(&v.server) && words.contains(&"1:00".to_string()));
        assert!(words.contains(&"+2".to_string()), "{words:?}");
        // A narrower tile holds one face less and counts it.
        let (_, narrow) = drawn(&view, false, (300.0, 170.0));
        assert!(narrow.contains(&"+3".to_string()), "{narrow:?}");
    }
}
