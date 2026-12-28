//! The left side of the info tile page: the tile as it will show, what its value
//! says in words ("One moment" while it is asked for), the sentence of what it
//! shows, and for a script "Try it". The sentences are the page's own words; nothing
//! here reads a value, `info_look` asks for it.

use crate::look::tone::{self, Shade};
use std::time::Duration;

use deck_protocol::InfoValue;
use eframe::egui::{self, Align, Id, Rect, Ui, pos2, vec2};

use super::Way;
use super::info_page::{self, MONTHS, Pick};
use super::parts;
use super::sheet::Step;
use crate::look::colors::{SOFT, TEXT};
use crate::look::fonts;
use deck_host::macros::info::InfoSpec;
use deck_host::macros::info::Shows;

/// The tile on the left: its width and height, and how far below the top it stands.
pub(super) const TILE_WIDTH: f32 = 178.0;
pub(super) const TILE_HEIGHT: f32 = 112.0;
/// The tile stands where the other pages' left-column tiles stand.
pub(super) const TILE_TOP: f32 = super::sheet::HERO_TOP;
/// The sunk face of the tile and its edge, as the phone draws an info tile.
const FACE: egui::Color32 = egui::Color32::from_rgb(0x0E, 0x16, 0x28);
const EDGE: egui::Color32 = egui::Color32::from_rgb(0x2A, 0x37, 0x53);
/// The amber of a value that needs a look, and the red lamp that says so.
const AMBER: egui::Color32 = egui::Color32::from_rgb(0xFF, 0xBE, 0x55);
const LAMP: egui::Color32 = egui::Color32::from_rgb(0xFF, 0x3B, 0x2F);
const ONE_MOMENT: &str = "One moment";
const PRESS_TRY: &str = "Press Try it";
/// What a script not tried yet says on its last page, where there is no "Try it".
const NOT_TRIED: &str = "Not tried yet";
const SENTENCE_SIZE: f32 = 16.0;
pub(super) const SENTENCE_GAP: f32 = 18.0;
/// The picture of a tone, its room before the name, and the meter of the value.
const PICTURE: f32 = 16.0;
const PICTURE_ROOM: f32 = 24.0;
const METER_BELOW: f32 = 30.0;
const METER_HEIGHT: f32 = 4.0;
const METER_TRACK: egui::Color32 = egui::Color32::from_rgb(0x1C, 0x33, 0x45);
const TRY_HEIGHT: f32 = 44.0;
const TRY_WORDS: &str = "Try it";

/// What the tile says in words: its value, its line, and whether it needs a look.
#[derive(Clone, Debug, PartialEq)]
pub struct Words {
    pub value: String,
    pub line: String,
    pub warn: bool,
    /// Not a value yet: "One moment" or "Press Try it" stands in its place, in the soft colour.
    pub soft: bool,
    /// The tone of the value: the picture of the tile in its colour, and its outline.
    pub shade: Option<Shade>,
    /// The meter of the value, from 0 to 1, when it has one.
    pub meter: Option<f32>,
}

/// The words of the tile for the value it shows. None while it is not read yet: then `waiting` gives
/// the words in its place ("Press Try it", "Not tried yet"), and "One moment" when it has none.
pub fn words_of(shown: Option<&InfoValue>, waiting: Option<&'static str>) -> Words {
    match shown {
        Some(value) => Words {
            value: value.value.clone(),
            line: value.line.clone(),
            warn: value.warn,
            soft: false,
            shade: tone::of(value.tone()),
            meter: value.meter.map(|meter| meter as f32),
        },
        None => Words {
            value: waiting.unwrap_or(ONE_MOMENT).to_string(),
            line: String::new(),
            warn: false,
            soft: true,
            shade: None,
            meter: None,
        },
    }
}

/// The sentence of the tile, in pieces: `true` for the bold ones, which are what it shows.
pub fn said(pick: &Pick) -> Vec<(bool, String)> {
    let strong = |words: &str| (true, words.to_string());
    let plain = |words: &str| (false, words.to_string());
    let warn_over = |words: &str, unit: &str| {
        vec![
            plain(" It warns you when it is over "),
            strong(&format!("{}{unit}", words.trim())),
            plain("."),
        ]
    };
    match pick.shows {
        Some(Shows::Disk) => {
            let mut pieces = vec![
                plain("It shows "),
                strong("how full your disk is"),
                plain("."),
            ];
            if pick.warn_on {
                pieces.extend(warn_over(&pick.warn, "%"));
            }
            pieces
        }
        Some(Shows::Limit) => {
            let provider = info_page::PROVIDER_WORDS[pick.provider];
            let mut pieces = vec![
                plain("It shows "),
                strong(&format!("how much of your {provider} limit is used")),
                plain("."),
            ];
            if pick.warn_on {
                pieces.extend(warn_over(&pick.warn, "%"));
            }
            pieces
        }
        Some(Shows::Meeting) => vec![plain("It shows "), strong("your next meeting"), plain(".")],
        Some(Shows::Reviews) => vec![
            plain("It shows "),
            strong("how many reviews wait for you"),
            plain("."),
        ],
        Some(Shows::Build) => vec![
            plain("It shows "),
            strong("whether your builds passed or failed"),
            plain("."),
        ],
        // The window has no page for the newer kinds yet: nothing is said of them here.
        Some(
            Shows::Pulls
            | Shows::Release
            | Shows::Workflow
            | Shows::Inbox
            | Shows::Today
            | Shows::Chats
            | Shows::NewestChat
            | Shows::Alert
            | Shows::Internet,
        ) => Vec::new(),
        Some(Shows::Days) => {
            let date = match (pick.month, pick.day.trim().parse::<u32>()) {
                (Some(month), Ok(day)) => format!("{day} {}", MONTHS[(month - 1) as usize]),
                _ => "a date you choose".to_string(),
            };
            vec![
                plain("It shows "),
                strong(&format!("the days until {date}")),
                plain("."),
            ]
        }
        Some(Shows::City) => {
            let place = pick
                .city
                .as_ref()
                .map_or("a city you choose".to_string(), |(name, _)| name.clone());
            vec![
                plain("It shows "),
                strong(&format!("the time in {place}")),
                plain("."),
            ]
        }
        Some(Shows::Script) => {
            let every = match info_page::EVERY_SECS[pick.every] {
                10 => "every 10 seconds",
                60 => "every minute",
                _ => "every 5 minutes",
            };
            let mut pieces = vec![
                plain("It shows "),
                strong("the last line of your script"),
                plain(&format!(", {every}.")),
            ];
            if pick.warn_on {
                pieces.push(plain(" It warns you when its first number is over "));
                pieces.push(strong(pick.warn.trim()));
                pieces.push(plain("."));
            }
            pieces
        }
        None => vec![plain("Choose what the tile shows.")],
    }
}

/// Paints the page's left side in `hero` and returns the step of a press ("Try it").
pub fn paint(ui: &mut Ui, hero: Rect, way: &mut Way) -> Step {
    let now = ui.input(|input| input.time);
    let want = info_page::spec(&way.info, &way.script).ok();
    way.info_look.tick(now, want.clone());
    // The window is asked for a frame when the next look is due, so that a value renews with nobody
    // touching anything.
    if let Some(delay) = way.info_look.next_look(now) {
        ui.ctx()
            .request_repaint_after(Duration::from_secs_f64(delay));
    }
    let tile = Rect::from_min_size(
        pos2(hero.center().x - TILE_WIDTH / 2.0, hero.top() + TILE_TOP),
        vec2(TILE_WIDTH, TILE_HEIGHT),
    );
    // Nothing is asked before a card is chosen: the value's place stays empty. A script says "Press Try it"
    // until it is tried, and "One moment" while the try runs.
    let waiting = if way.info.shows.is_none() {
        Some("")
    } else {
        (way.info.shows == Some(Shows::Script) && way.info_look.waiting_for_try())
            .then_some(PRESS_TRY)
    };
    draw_tile(
        ui,
        hero,
        &way.info.default_name(),
        way.info.shows,
        way.info_look.shown(),
        waiting,
    );
    let mut step = Step::Stay;
    let height = draw_sentence(ui, hero, tile.bottom() + SENTENCE_GAP, &said(&way.info));
    let sentence_top = tile.bottom() + SENTENCE_GAP;
    if way.info.shows == Some(Shows::Script) && want.is_some() {
        let at = Rect::from_min_size(
            pos2(hero.center().x - 80.0, sentence_top + height + 16.0),
            vec2(160.0, TRY_HEIGHT),
        );
        if parts::button(
            ui,
            at,
            Id::NULL.with(("way-info-try", "try")),
            TRY_WORDS,
            Some("play"),
        ) {
            way.info_look.try_now();
            step = Step::Stay;
        }
    }
    step
}

/// The sentence under the tile, centred in `hero` from `top`: the bold pieces in medium.
/// Returns its height.
fn draw_sentence(ui: &mut Ui, hero: Rect, top: f32, pieces: &[(bool, String)]) -> f32 {
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = hero.width() - 24.0;
    job.halign = Align::Center;
    for (strong, words) in pieces {
        let font = if *strong {
            fonts::medium(SENTENCE_SIZE)
        } else {
            fonts::text(SENTENCE_SIZE)
        };
        job.append(
            words,
            0.0,
            egui::TextFormat {
                font_id: font,
                color: if *strong { TEXT } else { SOFT },
                ..Default::default()
            },
        );
    }
    let galley = ui.painter().layout_job(job);
    let height = galley.size().y;
    // A centred galley is anchored at its centre: the lines are centred on the column's middle.
    let at = pos2(hero.center().x, top);
    ui.painter().galley(at, galley, SOFT);
    height
}

/// A sentence under the tile of a page that is not a tile of its own: the same place and words.
pub fn draw_sentence_pieces(ui: &mut Ui, hero: Rect, pieces: &[(bool, String)]) {
    let top = hero.top() + TILE_TOP + TILE_HEIGHT + SENTENCE_GAP;
    draw_sentence(ui, hero, top, pieces);
}

/// The left side of a made info tile on its name page: the tile as it will show, and what it shows.
pub fn draw_made(ui: &mut Ui, hero: Rect, name: &str, spec: &InfoSpec, shown: Option<&InfoValue>) {
    let waiting = (spec.shows == Shows::Script && shown.is_none()).then_some(NOT_TRIED);
    draw_tile(ui, hero, name, Some(spec.shows), shown, waiting);
    let top = hero.top() + TILE_TOP + TILE_HEIGHT + SENTENCE_GAP;
    draw_sentence(ui, hero, top, &said(&Pick::of_spec(spec)));
}

/// The tile of `name` as it stands in `hero`, with the value shown; while none is, `waiting` gives its words.
pub fn draw_tile(
    ui: &mut Ui,
    hero: Rect,
    name: &str,
    kind: Option<Shows>,
    shown: Option<&InfoValue>,
    waiting: Option<&'static str>,
) {
    let tile = Rect::from_min_size(
        pos2(hero.center().x - TILE_WIDTH / 2.0, hero.top() + TILE_TOP),
        vec2(TILE_WIDTH, TILE_HEIGHT),
    );
    // A tile with a tone has the picture of its kind, in the tone's colour.
    let picture = kind.map_or("", |kind| info_page::ready(kind).picture);
    paint_tile(ui, tile, name, picture, &words_of(shown, waiting));
}

/// `words` as they fit in `width` in `font` on one line: the rest is cut and "…" says so.
fn cut_to(painter: &egui::Painter, words: &str, font: &egui::FontId, width: f32) -> String {
    let fits = |text: &str| {
        painter
            .layout_no_wrap(text.to_owned(), font.clone(), TEXT)
            .size()
            .x
            <= width
    };
    if fits(words) {
        return words.to_string();
    }
    let mut kept: Vec<char> = words.chars().collect();
    while !kept.is_empty() {
        kept.pop();
        let trial: String = kept.iter().collect::<String>().trim_end().to_string() + "…";
        if fits(&trial) {
            return trial;
        }
    }
    "…".to_string()
}

/// The tile as it stands on the page: its name, its value and line, and the lamp when it needs a look.
fn paint_tile(ui: &mut Ui, at: Rect, name: &str, picture: &'static str, words: &Words) {
    let painter = ui.painter().clone();
    painter.rect_filled(at, crate::look::key::corners(14.0), FACE);
    painter.rect_stroke(
        at,
        crate::look::key::corners(14.0),
        egui::Stroke::new(1.5, EDGE),
        egui::StrokeKind::Inside,
    );
    // The picture of a tone stands before the name, in its colour; WAITS and FAILED are outlined.
    let picture_room = match words.shade {
        Some(_) if !picture.is_empty() => PICTURE_ROOM,
        _ => 0.0,
    };
    if let Some(shade) = words.shade {
        if !picture.is_empty() {
            crate::look::key::picture(
                &painter,
                at.left_top() + vec2(14.0 + PICTURE / 2.0, 14.0 + PICTURE / 2.0),
                picture,
                PICTURE,
                shade.colour,
            );
        }
        if shade.outline {
            painter.rect_stroke(
                at,
                crate::look::key::corners(14.0),
                egui::Stroke::new(2.0, shade.colour),
                egui::StrokeKind::Inside,
            );
        }
    }
    // A name too long for the tile is cut with "…", never drawn under the lamp.
    let name_font = fonts::medium(14.0);
    let name = cut_to(&painter, name, &name_font, TILE_WIDTH - 44.0 - picture_room);
    painter.text(
        at.left_top() + vec2(14.0 + picture_room, 14.0),
        egui::Align2::LEFT_TOP,
        name,
        name_font,
        TEXT,
    );
    if let Some(meter) = words.meter {
        let track = Rect::from_min_size(
            at.left_bottom() + vec2(14.0, -METER_BELOW),
            vec2(TILE_WIDTH - 28.0, METER_HEIGHT),
        );
        painter.rect_filled(
            track,
            crate::look::key::corners(METER_HEIGHT / 2.0),
            METER_TRACK,
        );
        let fill = Rect::from_min_size(
            track.min,
            vec2(track.width() * meter.clamp(0.0, 1.0), METER_HEIGHT),
        );
        let colour = words.shade.map_or(TEXT, |shade| shade.colour);
        painter.rect_filled(fill, crate::look::key::corners(METER_HEIGHT / 2.0), colour);
    }
    if words.warn {
        painter.circle_filled(at.right_top() + vec2(-18.0, 20.0), 6.0, LAMP);
    }
    let value_colour = if words.warn { AMBER } else { TEXT };
    // A value too long for the tile is cut with "…", as the name is.
    if words.soft {
        let soft_font = fonts::text(16.0);
        let value = cut_to(&painter, &words.value, &soft_font, TILE_WIDTH - 28.0);
        painter.text(
            at.left_center() + vec2(14.0, 4.0),
            egui::Align2::LEFT_CENTER,
            value,
            soft_font,
            SOFT,
        );
    } else {
        let value_font = fonts::medium(30.0);
        let value = cut_to(&painter, &words.value, &value_font, TILE_WIDTH - 28.0);
        painter.text(
            at.left_center() + vec2(14.0, 0.0),
            egui::Align2::LEFT_CENTER,
            value,
            value_font,
            value_colour,
        );
        let line_font = fonts::text(13.0);
        let line = cut_to(&painter, &words.line, &line_font, TILE_WIDTH - 28.0);
        painter.text(
            at.left_bottom() + vec2(14.0, -16.0),
            egui::Align2::LEFT_BOTTOM,
            line,
            line_font,
            SOFT,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::buttons::way::info_page::Pick;

    fn picked(shows: Shows) -> Pick {
        let mut pick = Pick::default();
        pick.choose(Some(shows));
        pick
    }

    fn text_of(pieces: &[(bool, String)]) -> String {
        pieces.iter().map(|(_, words)| words.as_str()).collect()
    }

    fn bold_of(pieces: &[(bool, String)]) -> Vec<&str> {
        pieces
            .iter()
            .filter(|(strong, _)| *strong)
            .map(|(_, words)| words.as_str())
            .collect()
    }

    #[test]
    fn a_disk_says_how_full_it_is_and_when_it_warns() {
        let disk = picked(Shows::Disk);
        let pieces = said(&disk);
        assert_eq!(
            text_of(&pieces),
            "It shows how full your disk is. It warns you when it is over 90%."
        );
        assert_eq!(bold_of(&pieces), ["how full your disk is", "90%"]);
        let mut quiet = picked(Shows::Disk);
        quiet.warn_on = false;
        assert_eq!(text_of(&said(&quiet)), "It shows how full your disk is.");
    }

    #[test]
    fn a_script_says_its_last_line_and_how_often_it_runs() {
        let mut script = picked(Shows::Script);
        assert_eq!(
            text_of(&said(&script)),
            "It shows the last line of your script, every minute."
        );
        script.every = 0;
        assert_eq!(
            text_of(&said(&script)),
            "It shows the last line of your script, every 10 seconds."
        );
        script.every = 2;
        assert_eq!(
            text_of(&said(&script)),
            "It shows the last line of your script, every 5 minutes."
        );
    }

    #[test]
    fn days_say_the_date_they_count_to_and_a_city_its_time() {
        let mut days = picked(Shows::Days);
        days.day = "8".into();
        days.month = Some(1);
        assert_eq!(text_of(&said(&days)), "It shows the days until 8 January.");
        let mut city = picked(Shows::City);
        city.city = Some(("Tokyo".into(), "Asia/Tokyo".into()));
        assert_eq!(text_of(&said(&city)), "It shows the time in Tokyo.");
        assert_eq!(
            text_of(&said(&picked(Shows::City))),
            "It shows the time in a city you choose."
        );
    }

    #[test]
    fn a_limit_names_its_provider_and_its_warning() {
        let mut limit = picked(Shows::Limit);
        limit.provider = 1;
        limit.warn_on = true;
        assert_eq!(
            text_of(&said(&limit)),
            "It shows how much of your OpenCode Go limit is used. It warns you when it is over 90%."
        );
    }

    #[test]
    fn the_words_while_a_value_is_asked_for_are_one_moment() {
        let asking = words_of(None, None);
        assert_eq!(asking.value, "One moment");
        assert!(asking.soft);
        assert!(!asking.warn);
    }

    /// A script that has not run says "Press Try it", not "One moment": nothing runs by itself.
    #[test]
    fn a_script_that_has_not_run_says_press_try_it() {
        let waiting = words_of(None, Some(PRESS_TRY));
        assert_eq!(waiting.value, "Press Try it");
        assert!(waiting.soft);
    }

    /// A value with a tone is drawn in its colour, outlined when it waits, with its meter.
    #[test]
    fn a_tone_colours_the_tile_and_a_waiting_one_is_outlined() {
        let value = InfoValue {
            value: "3".into(),
            meter: Some(0.25),
            tone: deck_protocol::InfoTone::Waits as i32,
            ..Default::default()
        };
        let words = words_of(Some(&value), None);
        assert_eq!(
            words.shade,
            Some(crate::look::tone::Shade {
                colour: crate::look::colors::AMBER.bright,
                outline: true
            })
        );
        assert_eq!(words.meter, Some(0.25));
        let plain = words_of(Some(&InfoValue::default()), None);
        assert_eq!(
            plain.shade, None,
            "a value without a tone keeps its own look"
        );
    }

    #[test]
    fn a_value_that_needs_a_look_says_so() {
        let value = InfoValue {
            value: "94%".into(),
            line: "Almost full".into(),
            meter: Some(0.94),
            warn: true,
            at_ms: 1,
            kind: deck_protocol::InfoKind::Ok as i32,
            zone: String::new(),
            ..Default::default()
        };
        let words = words_of(Some(&value), None);
        assert_eq!(words.value, "94%");
        assert_eq!(words.line, "Almost full");
        assert!(words.warn);
        assert!(!words.soft);
    }

    #[test]
    fn a_disk_list_does_not_change_the_sentence() {
        let mut disk = picked(Shows::Disk);
        disk.disk = Some("/data".into());
        assert_eq!(text_of(&said(&disk)), text_of(&said(&picked(Shows::Disk))));
    }
}
