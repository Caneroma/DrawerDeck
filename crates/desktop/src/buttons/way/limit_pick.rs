//! "AI limits": one page for the whole answer. Which program's, and how much of it: all its limits
//! (the tile two wide) or one number (the info tile, with the window where the program has
//! several). The tile stands at the left as it will look, and "Add to my deck" adds it.

use eframe::egui::{self, Align2, Color32, Id, Rect, Role, Sense, Ui, WidgetInfo, pos2, vec2};

use super::change::Change;
use super::info_hero;
use super::info_page::{self, PROVIDER_WORDS, period_word, periods_of};
use super::last;
use super::parts::{self, Card, scrolled};
use super::results::{self, PROVIDERS};
use super::sheet::Step;
use super::{Made, Way};
use crate::buttons::choices::Choice;
use crate::look::colors::{SOFT, TEXT, TRAY};
use crate::look::fonts;
use crate::look::key;
use crate::look::media;
use crate::macros::model::MacroForm;
use deck_host::macros::info::{Period, Shows};

pub const TITLE: &str = "AI limits";
const WHICH: &str = "Which one?";
const HOW_MUCH: &str = "How much of it?";
const DONE_WORDS: &str = "Done";
/// The two sizes: their title and line.
const SIZES: [(&str, &str); 2] = [
    ("All its limits", "Two tiles wide"),
    ("One number", "One tile. 5 hours or the week"),
];
const TITLE_GAP: f32 = 16.0;
const HEADING_HEIGHT: f32 = 20.0;
const HEADING_BELOW: f32 = 8.0;
const GROUP_GAP: f32 = 18.0;
const SWITCH_HEIGHT: f32 = 44.0;
const CARD_HEIGHT: f32 = 172.0;
const CARD_GAP: f32 = 14.0;
const PAD: f32 = 16.0;
const PREVIEW_HEIGHT: f32 = 92.0;

/// What the page has chosen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pick {
    /// The place of the program in `PROVIDERS`.
    pub provider: usize,
    /// One number (a tile of one) instead of all the limits (two wide).
    pub one: bool,
    /// The window of the one number.
    pub period: Period,
}

impl Default for Pick {
    fn default() -> Self {
        Self {
            provider: 0,
            one: false,
            period: Period::FiveHours,
        }
    }
}

impl Pick {
    /// The answers of a stored limits tile, or of a stored info tile of a limit.
    pub fn of_form(form: &MacroForm) -> Self {
        let spec = form.info.as_ref().filter(|spec| spec.shows == Shows::Limit);
        let id = spec.map_or(form.limits.as_deref(), |spec| spec.provider.as_deref());
        Self {
            provider: PROVIDERS
                .iter()
                .position(|(known, ..)| Some(*known) == id)
                .unwrap_or(0),
            one: spec.is_some(),
            period: spec
                .and_then(|spec| spec.period)
                .unwrap_or(Period::FiveHours),
        }
    }

    /// Another program is chosen; a window it does not report goes to 5 hours.
    pub fn set_provider(&mut self, index: usize) {
        self.provider = index;
        if !periods_of(PROVIDERS[index].0).contains(&self.period) {
            self.period = Period::FiveHours;
        }
    }

    /// The answers as the info tile page holds them.
    fn info(&self) -> info_page::Pick {
        info_page::Pick {
            shows: Some(Shows::Limit),
            provider: self.provider,
            period: self.period,
            ..info_page::Pick::default()
        }
    }

    /// The button these answers make.
    pub fn made(&self) -> (Choice, MacroForm) {
        if self.one {
            let form = info_page::form(&self.info(), "").expect("a limit needs no more answers");
            (Choice::Info, form)
        } else {
            (
                Choice::Limits,
                results::limits_form(PROVIDERS[self.provider].0),
            )
        }
    }
}

/// Which of the two sizes the stored button is: 0 all its limits, 1 one number.
pub fn now_of(change: &Change) -> Option<usize> {
    match change.choice {
        Choice::Limits => Some(0),
        Choice::Info => change
            .form
            .info
            .as_ref()
            .filter(|spec| spec.shows == Shows::Limit)
            .map(|_| 1),
        _ => None,
    }
}

/// The left side: the tile as it will look, and what it shows.
pub fn paint_hero(ui: &mut Ui, hero: Rect, way: &mut Way) {
    let name = PROVIDER_WORDS[way.limits.provider];
    let tile = Rect::from_min_size(
        pos2(
            hero.center().x - info_hero::TILE_WIDTH / 2.0,
            hero.top() + info_hero::TILE_TOP,
        ),
        vec2(info_hero::TILE_WIDTH, info_hero::TILE_HEIGHT),
    );
    // A tile that is added flies from here.
    ui.ctx()
        .data_mut(|data| data.insert_temp(crate::buttons::flight::hero_id(), tile));
    if way.limits.one {
        let pick = way.limits.info();
        let now = ui.input(|input| input.time);
        way.info_look.tick(now, info_page::spec(&pick, "").ok());
        if let Some(delay) = way.info_look.next_look(now) {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_secs_f64(delay));
        }
        info_hero::draw_tile(
            ui,
            hero,
            &pick.default_name(),
            Some(Shows::Limit),
            way.info_look.shown(),
            None,
        );
        info_hero::draw_sentence_pieces(ui, hero, &info_hero::said(&pick));
        return;
    }
    way.info_look.tick(0.0, None);
    let id = PROVIDERS[way.limits.provider].0;
    media::paint_limits(ui.painter(), tile, name, media::periods(Some(id)));
    let said = [
        (false, "It shows ".to_string()),
        (true, format!("how much of {name} is used")),
        (false, ", and when it starts again.".to_string()),
    ];
    info_hero::draw_sentence_pieces(ui, hero, &said);
}

/// Shows the page in `ask`, with its button in `foot`. A new tile is added at once; a change is
/// stored at once.
pub fn show(ui: &mut Ui, ask: Rect, foot: Rect, way: &mut Way) -> Step {
    let title = parts::title(ui, ask, TITLE);
    let body = Rect::from_min_max(
        pos2(ask.left(), ask.top() + title + TITLE_GAP),
        pos2(ask.right(), foot.top() - 8.0 - parts::ROOM),
    );
    let now = way.change.as_ref().and_then(now_of);
    scrolled(ui, body, |ui| {
        let width = body.width();
        heading(ui, WHICH);
        let (at, _) = ui.allocate_exact_size(vec2(width, SWITCH_HEIGHT), Sense::hover());
        let chosen = way.limits.provider;
        let id = Id::NULL.with("way-limits-which");
        if let Some(index) = parts::logo_tabs(ui, at, id, &PROVIDER_WORDS, chosen) {
            way.limits.set_provider(index);
        }
        ui.add_space(GROUP_GAP);
        heading(ui, HOW_MUCH);
        let cells = parts::row(ui, 2, CARD_HEIGHT, CARD_GAP);
        for (index, cell) in cells.into_iter().enumerate() {
            let chosen = usize::from(way.limits.one) == index;
            if size_card(
                ui,
                cell,
                index,
                way.limits.provider,
                chosen,
                now == Some(index),
            ) {
                way.limits.one = index == 1;
            }
        }
        if way.limits.one {
            ui.add_space(GROUP_GAP);
            let windows = periods_of(PROVIDERS[way.limits.provider].0);
            let names: Vec<&str> = windows.iter().map(|period| period_word(*period)).collect();
            let (at, _) = ui.allocate_exact_size(vec2(width, SWITCH_HEIGHT), Sense::hover());
            let chosen = windows
                .iter()
                .position(|period| *period == way.limits.period)
                .unwrap_or(0);
            let id = Id::NULL.with("way-limits-window");
            if let Some(index) = parts::tabs(ui, at, id, &names, chosen) {
                way.limits.period = windows[index];
            }
        }
        Step::Stay
    });
    let add = last::add_rect(ui, foot);
    if let Some(note) = &way.note {
        ui.painter().text(
            pos2(foot.left() + 132.0, add.center().y),
            Align2::LEFT_CENTER,
            note,
            fonts::text(14.0),
            SOFT,
        );
    }
    let words = if way.change.is_some() {
        DONE_WORDS
    } else {
        last::ADD_WORDS
    };
    if !last::add_button_as(ui, add, words) {
        return Step::Stay;
    }
    let (choice, form) = way.limits.made();
    if way.change.is_some() {
        return Step::Take(choice, Box::new(form));
    }
    way.made = Some(Made::new(choice, form));
    Step::Add
}

fn heading(ui: &mut Ui, words: &str) {
    let (at, _) =
        ui.allocate_exact_size(vec2(ui.available_width(), HEADING_HEIGHT), Sense::hover());
    parts::heading(ui.painter(), at.left_top(), words);
    ui.add_space(HEADING_BELOW);
}

/// One of the two sizes: a small picture of its tile, its title and its line. The chosen one has
/// a blue frame. True when it is pressed.
fn size_card(
    ui: &mut Ui,
    at: Rect,
    index: usize,
    provider: usize,
    chosen: bool,
    now: bool,
) -> bool {
    let (title, line) = SIZES[index];
    let id = Id::NULL.with(("way-limits-size", index));
    let (response, face) = parts::card_face(ui, at, id, Card::Big);
    let Some(face) = face else {
        return false;
    };
    let name = PROVIDER_WORDS[provider];
    let painter = ui.painter();
    if chosen && !response.has_focus() {
        painter.rect_stroke(
            face,
            key::corners(18.0),
            egui::Stroke::new(3.0, parts::ENTER_RING),
            egui::StrokeKind::Inside,
        );
    }
    let room = face.width() - 2.0 * PAD;
    let preview = Rect::from_min_size(
        face.min + vec2(PAD, PAD),
        vec2(
            if index == 0 { room.min(190.0) } else { 104.0 },
            PREVIEW_HEIGHT,
        ),
    );
    if index == 0 {
        let id = PROVIDERS[provider].0;
        let periods = media::periods(Some(id));
        media::paint_limits(painter, preview, name, periods);
    } else {
        painter.rect_filled(preview, key::corners(12.0), TRAY);
        painter.text(
            preview.min + vec2(12.0, 10.0),
            Align2::LEFT_TOP,
            "%",
            fonts::medium(28.0),
            TEXT,
        );
        let words = painter.layout(name.to_owned(), fonts::text(13.0), SOFT, 80.0);
        painter.galley(preview.min + vec2(12.0, 50.0), words, Color32::WHITE);
    }
    if now {
        painter.text(
            pos2(face.right() - PAD, face.bottom() - PAD),
            Align2::RIGHT_BOTTOM,
            "Now",
            fonts::text(14.0),
            SOFT,
        );
    }
    let top = preview.bottom() + 8.0;
    painter.text(
        pos2(face.left() + PAD, top),
        Align2::LEFT_TOP,
        title,
        fonts::medium(17.0),
        TEXT,
    );
    let words = painter.layout(line.to_owned(), fonts::text(14.0), SOFT, room - 40.0);
    painter.galley(pos2(face.left() + PAD, top + 23.0), words, SOFT);
    response.widget_info(|| {
        WidgetInfo::selected(Role::Button, true, chosen, format!("{title}, {line}"))
    });
    response.clicked()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The page's providers are the ones the host reads, in the same order.
    #[test]
    fn the_programs_are_the_providers_the_host_reads() {
        let ids: Vec<&str> = PROVIDERS.iter().map(|(id, ..)| *id).collect();
        assert_eq!(ids, deck_host::usage::PROVIDER_IDS);
        let names: Vec<&str> = PROVIDERS.iter().map(|(_, name, ..)| *name).collect();
        assert_eq!(names, PROVIDER_WORDS);
    }

    /// A stored tile of either size is read back as the answers that made it.
    #[test]
    fn a_stored_tile_of_either_size_is_read_back() {
        for one in [false, true] {
            let pick = Pick {
                provider: 2,
                one,
                period: if one { Period::Week } else { Period::FiveHours },
            };
            let (_, form) = pick.made();
            assert_eq!(Pick::of_form(&form), pick);
        }
    }

    #[test]
    fn a_window_the_program_does_not_report_goes_to_five_hours() {
        let mut pick = Pick {
            provider: 1,
            one: true,
            period: Period::Month,
        };
        pick.set_provider(0);
        assert_eq!(pick.period, Period::FiveHours);
    }
}
