//! The faces of the app tiles that are not ordinary keys, as the devices draw them: the
//! scenes side by side, the wheel of a source with its mute key, and a game's picture with
//! its name on a dark fade. Shared by the deck, the New button sheet and the list of games.

use deck_host::apps::{AppSpec, Does};
use deck_protocol::{InfoTone, InfoValue, MacroState, Voice};
use eframe::egui::{
    self, Color32, Mesh, Painter, Rect, Shape, Stroke, StrokeKind, TextureHandle, pos2, vec2,
};

use super::controls::WordStyle;
use super::deck::crossed_out;
use super::voice_face;
use super::way::app_pick::Art;
use crate::look::colors::{CORAL, RUNNING, SLATE, SOFT, TEXT, Tint};
use crate::look::control::{self, Frame};
use crate::look::{fonts, key, one_of, wheel};

/// A game's picture is this much lower than wide, as Steam's own wide picture.
pub const GAME_SHAPE: f32 = 215.0 / 460.0;
/// The Voice tile (4 by 2) is this much lower than wide, with the gaps between its tiles.
pub const VOICE_SHAPE: f32 = 0.5;
const CORNER: f32 = 15.0;
/// The face of a game with no picture yet, and the colour the fade ends in.
const EMPTY: Color32 = Color32::from_rgb(0x0B, 0x11, 0x20);
const FADE_ALPHA: u8 = 235;
const WORDS: Color32 = Color32::from_rgb(0xD3, 0xDB, 0xEC);
const BAR_TRACK: Color32 = Color32::from_rgb(0x1C, 0x33, 0x45);
const BAR: Color32 = Color32::from_rgb(0x52, 0xCD, 0xEB);

/// The room of the mute key beside a wheel.
const MUTE_WIDTH: f32 = 46.0;
const MUTE_GAP: f32 = 10.0;
/// The level a wheel not stored yet is drawn at.
const REST_LEVEL: f64 = 0.6;

/// The tiles that are not ordinary keys.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Scenes,
    Wheel,
    Game,
    Voice,
}

/// Which of them the button of `spec` is now; none: an ordinary key, also while the reading
/// offers to open its program.
pub fn kind_of(spec: &AppSpec, info: Option<&InfoValue>) -> Option<Kind> {
    if info.is_some_and(|info| info.opens) {
        return None;
    }
    match spec.does {
        Does::Scenes => Some(Kind::Scenes),
        Does::Sound => Some(Kind::Wheel),
        Does::Play => Some(Kind::Game),
        Does::Voice => Some(Kind::Voice),
        _ => None,
    }
}

/// How long a running thing has counted: "0:12:41" as a key's time (`full`), else "1:12"
/// under an hour, as a game's line says it.
pub fn counted(ms: u64, full: bool) -> String {
    let seconds = ms / 1000;
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if full || hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

/// One such tile as it is drawn: the button, and the PC's reading of it when it has one.
/// Without a reading it is drawn at rest, as before a button is stored.
pub struct Face<'a> {
    pub kind: Kind,
    pub name: String,
    pub picture: &'static str,
    pub tint: Tint,
    pub spec: &'a AppSpec,
    pub state: Option<&'a MacroState>,
    /// The PC's clock, for a running time.
    pub now: u64,
    pub art: Option<TextureHandle>,
    /// The Discord voice, for the Voice tile; `small` is the 2 by 1 tile.
    pub voice: Option<Voice>,
    pub small: bool,
}

impl<'a> Face<'a> {
    /// The face of `spec`, with the game's picture from `art` once it is there.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        kind: Kind,
        name: &str,
        picture: &'static str,
        tint: Tint,
        spec: &'a AppSpec,
        state: Option<&'a MacroState>,
        now: u64,
        art: &Art,
    ) -> Self {
        let art = (kind == Kind::Game)
            .then(|| art.get(&spec.target))
            .flatten();
        Self {
            kind,
            name: name.to_string(),
            picture,
            tint,
            spec,
            state,
            now,
            art,
            voice: None,
            small: false,
        }
    }

    /// The Voice tile's voice and size; the other tiles take none.
    pub fn with_voice(mut self, voice: Option<Voice>, small: bool) -> Self {
        self.voice = voice;
        self.small = small;
        self
    }

    fn info(&self) -> Option<&InfoValue> {
        self.state.and_then(|state| state.info.as_ref())
    }

    /// The words under a game's name, with the time while it plays.
    pub fn game_word(&self) -> String {
        let Some(info) = self.info() else {
            return String::new();
        };
        let word = if info.value.is_empty() {
            &info.line
        } else {
            &info.value
        };
        if info.lit && info.started_ms > 0 {
            let time = counted(self.now.saturating_sub(info.started_ms), false);
            return format!("{word} {time}");
        }
        word.clone()
    }

    /// Paints the tile in `rect`, with its outline while chosen; returns what a screen reader
    /// says of it.
    pub fn paint(&self, painter: &Painter, rect: Rect, chosen: bool) -> String {
        match self.kind {
            Kind::Scenes => self.scenes(painter, rect, chosen),
            Kind::Wheel => self.wheel(painter, rect, chosen),
            Kind::Game => self.game(painter, rect, chosen),
            Kind::Voice => self.voice(painter, rect, chosen),
        }
    }

    fn voice(&self, painter: &Painter, rect: Rect, chosen: bool) -> String {
        let view = voice_face::view_of(
            self.voice.as_ref().unwrap_or(&Voice::default()),
            self.small,
            self.now,
        );
        voice_face::paint(painter, rect, &view, self.small, chosen);
        format!("Voice, {}", view.title)
    }

    fn scenes(&self, painter: &Painter, rect: Rect, chosen: bool) -> String {
        let dim = self.info().is_some_and(|info| info.dimmed);
        let lit = self.state.and_then(|state| state.chosen);
        let pieces: Vec<one_of::Piece> = self
            .spec
            .targets
            .iter()
            .enumerate()
            .map(|(index, scene)| one_of::Piece {
                name: scene,
                word: "",
                picture: self.picture,
                chosen: lit == Some(index as u32 + 1),
                gone: dim,
            })
            .collect();
        // The row of keys has its own lips under it.
        let body = Rect::from_min_max(rect.min, rect.max - vec2(0.0, 6.0));
        one_of::paint(painter, body, self.tint, &pieces);
        if chosen {
            control::outline(painter, rect);
        }
        let on = lit
            .and_then(|at| self.spec.targets.get(at as usize - 1))
            .map(|scene| format!(", {scene} on"))
            .unwrap_or_default();
        format!("Scenes {}{on}", self.spec.targets.join(", "))
    }

    fn wheel(&self, painter: &Painter, rect: Rect, chosen: bool) -> String {
        let info = self.info();
        let level = self.state.and_then(|state| state.value);
        let dim = info.is_some_and(|info| info.dimmed) || (info.is_some() && level.is_none());
        let muted = !dim && info.is_some_and(|info| !info.lit);
        let number = level
            .filter(|_| !dim && !muted)
            .map(|level| format!("{}%", (level * 100.0).round()));
        let word = if muted {
            Some("Muted")
        } else if dim {
            info.map(|info| info.line.as_str())
                .filter(|line| !line.is_empty())
        } else {
            None
        };
        let said = [Some(self.name.as_str()), number.as_deref(), word]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(", ");
        control::paint(
            painter,
            rect,
            &Frame {
                name: &self.name,
                picture: self.picture,
                tint: self.tint,
                number,
                word,
                word_style: WordStyle::Soft,
                dimmed: dim,
            },
        );
        let body = control::body(rect);
        let side = MUTE_WIDTH.min(body.width() / 3.0);
        let mute = Rect::from_min_size(body.min, vec2(side, body.height()));
        painter.rect_filled(mute, key::corners(12.0), SLATE.deep);
        let (picture, colour) = match (dim, muted) {
            (true, _) => (self.picture, SOFT),
            (false, true) => (crossed_out(self.picture, true).0, CORAL.bright),
            (false, false) => (self.picture, TEXT),
        };
        key::picture(painter, mute.center(), picture, 20.0, colour);
        let rest = Rect::from_min_max(pos2(mute.right() + MUTE_GAP, body.top()), body.max);
        let at = level.unwrap_or(if info.is_none() { REST_LEVEL } else { 0.0 });
        wheel::paint(painter, rest, at, false, dim || muted);
        if chosen {
            control::outline(painter, rect);
        }
        said
    }

    fn game(&self, painter: &Painter, rect: Rect, chosen: bool) -> String {
        let info = self.info();
        let word = self.game_word();
        paint_game(
            painter,
            rect,
            &Game {
                art: self.art.as_ref(),
                name: &self.name,
                word: &word,
                lit: info.is_some_and(|info| info.lit),
                starting: info.is_some_and(|info| info.tone() == InfoTone::Running),
                dim: info.is_some_and(|info| info.dimmed),
                update: info.and_then(|info| info.meter).map(|meter| meter as f32),
            },
        );
        if chosen {
            key::outline(painter, rect, CORNER);
        }
        if word.is_empty() {
            self.name.clone()
        } else {
            format!("{}, {word}", self.name)
        }
    }
}

/// What a game tile says and how it stands.
#[derive(Default)]
pub struct Game<'a> {
    pub art: Option<&'a TextureHandle>,
    pub name: &'a str,
    /// The line under the name: "Play", "Playing 1:12", "Not installed".
    pub word: &'a str,
    /// Running, or chosen on the list: a ring and the lamp.
    pub lit: bool,
    pub starting: bool,
    pub dim: bool,
    /// How far an update has come, 0 to 1: a thin line at the foot.
    pub update: Option<f32>,
}

/// Where a picture of `shape` (height for a width of 1) is cut so that it fills `rect`.
pub fn cover(rect: Rect, shape: f32) -> Rect {
    let room = rect.height() / rect.width();
    let (wide, high) = if room > shape {
        (shape / room, 1.0)
    } else {
        (1.0, room / shape)
    };
    Rect::from_center_size(pos2(0.5, 0.5), vec2(wide, high))
}

/// Paints a game tile in `rect`: the picture fills it (its middle where the tile is not wide).
pub fn paint_game(painter: &Painter, rect: Rect, game: &Game) {
    let corners = key::corners(CORNER);
    painter.rect_filled(rect, corners, EMPTY);
    if let Some(art) = game.art {
        let tint = if game.dim {
            Color32::from_gray(90)
        } else {
            Color32::WHITE
        };
        painter.add(
            egui::epaint::RectShape::filled(rect, corners, tint)
                .with_texture(art.id(), cover(rect, GAME_SHAPE)),
        );
    }
    let inside = painter.with_clip_rect(rect.intersect(painter.clip_rect()));
    let room = (rect.width() - 20.0).max(0.0);
    let line = |text: &str, font, colour| {
        let mut job = egui::text::LayoutJob::simple_singleline(text.to_owned(), font, colour);
        job.wrap = egui::text::TextWrapping::truncate_at_width(room);
        painter.layout_job(job)
    };
    let name_colour = if game.dim { SOFT } else { Color32::WHITE };
    let name = line(game.name, fonts::medium(14.0), name_colour);
    let word_colour = match (game.dim, game.starting) {
        (true, _) => SOFT,
        (false, true) => RUNNING,
        (false, false) => WORDS,
    };
    let word = (!game.word.is_empty()).then(|| line(game.word, fonts::text(12.0), word_colour));
    let words = name.size().y + word.as_ref().map_or(0.0, |word| word.size().y);
    // The fade: clear at its top, dark from just above the middle of the words on.
    let top = (rect.bottom() - words - 30.0).max(rect.top());
    let dark = rect.bottom() - words - 8.0;
    let ink = Color32::from_rgba_unmultiplied(EMPTY.r(), EMPTY.g(), EMPTY.b(), FADE_ALPHA);
    let mut mesh = Mesh::default();
    mesh.colored_vertex(pos2(rect.left(), top), Color32::TRANSPARENT);
    mesh.colored_vertex(pos2(rect.right(), top), Color32::TRANSPARENT);
    mesh.colored_vertex(pos2(rect.left(), dark.max(top)), ink);
    mesh.colored_vertex(pos2(rect.right(), dark.max(top)), ink);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 2, 3);
    inside.add(Shape::mesh(mesh));
    let mut low = corners;
    (low.nw, low.ne) = (0, 0);
    inside.rect_filled(
        Rect::from_min_max(pos2(rect.left(), dark.max(top)), rect.max),
        low,
        ink,
    );
    let mut at = pos2(rect.left() + 10.0, rect.bottom() - words - 7.0);
    let high = name.size().y;
    inside.galley(at, name, name_colour);
    at.y += high;
    if let Some(word) = word {
        inside.galley(at, word, word_colour);
    }
    if let Some(done) = game.update {
        let track = Rect::from_min_max(
            pos2(rect.left() + CORNER / 2.0, rect.bottom() - 4.0),
            pos2(rect.right() - CORNER / 2.0, rect.bottom()),
        );
        inside.rect_filled(track, key::corners(2.0), BAR_TRACK);
        let mut fill = track;
        fill.set_width(track.width() * done.clamp(0.0, 1.0));
        inside.rect_filled(fill, key::corners(2.0), BAR);
    }
    if game.lit {
        let ring = crate::look::colors::SLATE.bright;
        painter.rect_stroke(rect, corners, Stroke::new(3.0, ring), StrokeKind::Inside);
        let lamp = Rect::from_min_size(
            pos2(rect.right() - 9.0 - 15.0, rect.top() + 9.0),
            vec2(15.0, 15.0),
        );
        key::paint_lamp(painter, lamp, key::Lamp::On, 0.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use deck_host::apps::AppName;

    fn spec(does: Does) -> AppSpec {
        AppSpec::new(does.app(), does, "1").expect("a spec")
    }

    #[test]
    fn scenes_a_wheel_and_a_game_are_their_own_tiles_and_the_opener_is_a_key() {
        assert_eq!(kind_of(&spec(Does::Scenes), None), Some(Kind::Scenes));
        assert_eq!(kind_of(&spec(Does::Sound), None), Some(Kind::Wheel));
        assert_eq!(kind_of(&spec(Does::Play), None), Some(Kind::Game));
        assert_eq!(kind_of(&spec(Does::Record), None), None);
        let closed = InfoValue {
            opens: true,
            ..InfoValue::default()
        };
        assert_eq!(kind_of(&spec(Does::Scenes), Some(&closed)), None);
        assert_eq!(spec(Does::Play).app, AppName::Steam);
    }

    #[test]
    fn a_running_time_counts_as_the_devices_write_it() {
        assert_eq!(counted(761_000, true), "0:12:41");
        assert_eq!(counted(72_000, false), "1:12");
        assert_eq!(counted(3_723_000, false), "1:02:03");
    }

    #[test]
    fn a_picture_is_cut_at_its_middle_to_fill_a_tile() {
        let square = Rect::from_min_size(pos2(0.0, 0.0), vec2(100.0, 100.0));
        let cut = cover(square, GAME_SHAPE);
        assert!((cut.width() - GAME_SHAPE).abs() < 1e-4);
        assert_eq!(cut.height(), 1.0);
        assert_eq!(cut.center(), pos2(0.5, 0.5));
    }
}
