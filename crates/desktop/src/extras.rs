//! The Pages section: which pages the phone and tablet show. The first row, Deck
//! (the buttons, `macros`), is always there. The others have a switch, which
//! changes the stored layout (`LayoutStore`) at once: Music is one page; Touchpad
//! is the touchpad and the keyboard together; PC is the readings and the power
//! (`system` and `usage`).

use deck_host::layout::LayoutStore;
use deck_protocol::PageConfig;
use eframe::egui::{self, Align2, Rect, RichText, UiBuilder, pos2, vec2};

use crate::look::colors::{PANEL, SOFT, TEXT, TRAY};
use crate::look::lines::{Line, Lines};
use crate::look::{fonts, key, switch};
use crate::theme;

/// The page that stays on whatever the switches say.
const BUTTONS_PAGE: &str = "macros";

/// One switch on the Pages section.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Row {
    Music,
    Touchpad,
    Pc,
}

impl Row {
    /// The rows in the order they are shown.
    pub const ALL: [Row; 3] = [Row::Music, Row::Touchpad, Row::Pc];

    /// The phone pages this row switches together.
    pub fn pages(self) -> &'static [&'static str] {
        match self {
            Row::Music => &["media"],
            Row::Touchpad => &["touchpad", "keyboard"],
            Row::Pc => &["system", "usage"],
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Row::Music => "Music",
            Row::Touchpad => "Touchpad",
            Row::Pc => "PC",
        }
    }

    pub fn line(self) -> &'static str {
        match self {
            Row::Music => "What is playing, and the volume",
            Row::Touchpad => "Pointer and keyboard",
            Row::Pc => "Readings, AI limits and power",
        }
    }

    pub fn picture(self) -> &'static str {
        match self {
            Row::Music => "music-notes",
            Row::Touchpad => "cursor-click",
            Row::Pc => "desktop-tower",
        }
    }
}

/// Whether a row shows: one of its pages is on. A half-on pair counts as on.
pub fn row_on(pages: &[PageConfig], row: Row) -> bool {
    pages
        .iter()
        .any(|page| page.enabled && row.pages().contains(&page.id.as_str()))
}

/// The layout with `row` switched on or off, as the switch was used: all of its
/// pages get the new value, the other pages keep theirs and their order.
pub fn with_row(pages: &[PageConfig], row: Row, on: bool) -> Vec<PageConfig> {
    let mut next = pages.to_vec();
    for id in row.pages() {
        match next.iter_mut().find(|page| page.id == *id) {
            Some(page) => page.enabled = on,
            None => next.push(PageConfig {
                id: (*id).to_string(),
                enabled: on,
            }),
        }
    }
    settled(&next)
}

/// The layout with the rules applied: the buttons page is always on, and is added if it is missing.
pub fn settled(pages: &[PageConfig]) -> Vec<PageConfig> {
    let mut next = pages.to_vec();
    match next.iter_mut().find(|page| page.id == BUTTONS_PAGE) {
        Some(page) => page.enabled = true,
        None => next.push(PageConfig {
            id: BUTTONS_PAGE.to_string(),
            enabled: true,
        }),
    }
    next
}

/// What the section keeps between frames: the last save's error, if it failed.
#[derive(Default)]
pub struct ExtrasView {
    pub error: Option<String>,
}

const ROW_CORNER: u8 = 14;
const TRAY_SIDE: f32 = 44.0;
const PICTURE_SIZE: f32 = 22.0;
const ROW_GAP: f32 = 10.0;
const TEXT_GAP: f32 = 12.0;
/// The boxes of the name and of the line under it.
const NAME_LINE: f32 = 21.6;
const SOFT_LINE: f32 = 18.9;

/// The first row, the page that has no switch: its picture, name and line, and
/// what stands where the others have their switch.
const DECK_PICTURE: &str = "squares-four";
const DECK_NAME: &str = "Deck";
const DECK_LINE: &str = "Your buttons";
const ALWAYS: &str = "Always there";

/// Draws the Deck row and the three with a switch. A switch writes the stored layout at once; the buttons
/// page is put back on first if an old layout had it off.
pub fn show(ui: &mut egui::Ui, store: &LayoutStore, view: &mut ExtrasView) {
    let stored = store.current().pages;
    let fixed = settled(&stored);
    if fixed != stored
        && let Err(error) = store.set_pages(fixed)
    {
        view.error = Some(format!("Couldn't save the change: {error}"));
    }
    let pages = store.current().pages;
    deck_row(ui);
    // The layout adds its own item spacing between the rows.
    ui.add_space(ROW_GAP - ui.spacing().item_spacing.y);
    for row in Row::ALL {
        let mut on = row_on(&pages, row);
        if row_frame(ui, row, &mut on) {
            match store.set_pages(with_row(&pages, row, on)) {
                Ok(_) => view.error = None,
                Err(error) => view.error = Some(format!("Couldn't save the change: {error}")),
            }
        }
        // The layout adds its own item spacing between the rows.
        ui.add_space(ROW_GAP - ui.spacing().item_spacing.y);
    }
    if let Some(error) = &view.error {
        ui.add(
            egui::Label::new(
                RichText::new(error)
                    .font(fonts::text(13.0))
                    .color(theme::danger()),
            )
            .wrap(),
        );
    }
}

/// The Deck row: it has words where the others have their switch.
fn deck_row(ui: &mut egui::Ui) {
    plate(ui, DECK_PICTURE, DECK_NAME, DECK_LINE, |ui, area| {
        ui.painter().text(
            pos2(area.right(), area.center().y),
            Align2::RIGHT_CENTER,
            ALWAYS,
            fonts::text(14.0),
            SOFT,
        );
    });
}

/// One row with a switch at its right. Returns true when the switch was used.
fn row_frame(ui: &mut egui::Ui, row: Row, value: &mut bool) -> bool {
    let mut used = false;
    plate(ui, row.picture(), row.name(), row.line(), |ui, area| {
        // The track ends where the row does; the touch area around it is larger.
        let spot = Rect::from_center_size(
            pos2(area.right() - switch::TRACK.x / 2.0, area.center().y),
            switch::TRACK + vec2(12.0, 12.0),
        );
        let id = egui::Id::NULL.with(("extras-switch", row.name()));
        let mut at = ui.new_child(UiBuilder::new().max_rect(spot));
        used = switch::switch(&mut at, id, row.name(), value, true);
    });
    used
}

/// The panel of one row: its picture, its name and line, and what `end` puts at
/// its right, where a switch is `TRACK` wide.
fn plate(
    ui: &mut egui::Ui,
    picture: &str,
    name: &str,
    line: &str,
    end: impl FnOnce(&mut egui::Ui, Rect),
) {
    egui::Frame::NONE
        .fill(PANEL)
        .corner_radius(egui::CornerRadius::same(ROW_CORNER))
        .inner_margin(egui::Margin::symmetric(16, 14))
        .show(ui, |ui| {
            let width = ui.available_width();
            ui.set_width(width);
            let (area, _) = ui.allocate_exact_size(vec2(width, TRAY_SIDE), egui::Sense::hover());
            let tray = Rect::from_min_size(area.min, vec2(TRAY_SIDE, TRAY_SIDE));
            ui.painter()
                .rect_filled(tray, egui::CornerRadius::same(12), TRAY);
            key::picture(ui.painter(), tray.center(), picture, PICTURE_SIZE, TEXT);
            // The words leave the room of a switch in every row, so that they wrap alike.
            let words = Lines::lay(
                ui,
                width - TRAY_SIDE - 2.0 * TEXT_GAP - switch::TRACK.x,
                &[
                    Line::new(name, fonts::medium(16.0), TEXT, NAME_LINE),
                    Line::new(line, fonts::text(14.0), SOFT, SOFT_LINE),
                ],
            );
            words.paint(
                ui.painter(),
                pos2(
                    tray.right() + TEXT_GAP,
                    area.center().y - words.height / 2.0,
                ),
            );
            end(ui, area);
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(id: &str, enabled: bool) -> PageConfig {
        PageConfig {
            id: id.to_string(),
            enabled,
        }
    }

    /// Every page on, in the order a new PC starts with.
    fn all_on() -> Vec<PageConfig> {
        ["usage", "system", "macros", "media", "keyboard", "touchpad"]
            .into_iter()
            .map(|id| page(id, true))
            .collect()
    }

    fn enabled(pages: &[PageConfig], id: &str) -> Option<bool> {
        pages
            .iter()
            .find(|page| page.id == id)
            .map(|page| page.enabled)
    }

    #[test]
    fn each_row_is_on_when_one_of_its_pages_is_on() {
        assert!(row_on(&all_on(), Row::Music));
        assert!(row_on(&all_on(), Row::Touchpad));
        assert!(row_on(&all_on(), Row::Pc));
        let half = vec![page("keyboard", true), page("touchpad", false)];
        assert!(row_on(&half, Row::Touchpad), "a half-on pair counts as on");
        assert!(!row_on(&[page("media", false)], Row::Music));
        assert!(!row_on(&[], Row::Pc));
    }

    #[test]
    fn the_touchpad_row_writes_both_of_its_pages_and_leaves_the_others_alone() {
        let off = with_row(&all_on(), Row::Touchpad, false);
        assert_eq!(enabled(&off, "touchpad"), Some(false));
        assert_eq!(enabled(&off, "keyboard"), Some(false));
        assert_eq!(enabled(&off, "media"), Some(true));
        assert_eq!(enabled(&off, "system"), Some(true));
        let on = with_row(&off, Row::Touchpad, true);
        assert_eq!(enabled(&on, "touchpad"), Some(true));
        assert_eq!(enabled(&on, "keyboard"), Some(true));
    }

    #[test]
    fn a_half_on_pair_is_only_written_as_a_whole_when_its_switch_is_used() {
        let half = vec![
            page("touchpad", true),
            page("keyboard", false),
            page("media", true),
        ];
        assert_eq!(
            enabled(&half, "keyboard"),
            Some(false),
            "nothing is written by reading it"
        );
        let used = with_row(&half, Row::Touchpad, false);
        assert_eq!(enabled(&used, "touchpad"), Some(false));
        assert_eq!(enabled(&used, "keyboard"), Some(false));
    }

    #[test]
    fn the_pc_row_is_the_readings_and_the_power_together() {
        let off = with_row(&all_on(), Row::Pc, false);
        assert_eq!(enabled(&off, "system"), Some(false));
        assert_eq!(enabled(&off, "usage"), Some(false));
        assert_eq!(enabled(&off, "media"), Some(true));
        assert!(!row_on(&off, Row::Pc));
    }

    #[test]
    fn buttons_stay_on_even_in_an_old_layout_where_they_were_off() {
        let old = vec![page("macros", false), page("media", false)];
        let fixed = settled(&old);
        assert_eq!(enabled(&fixed, "macros"), Some(true));
        assert_eq!(
            enabled(&fixed, "media"),
            Some(false),
            "other pages keep their switch"
        );
        let missing = settled(&[page("media", true)]);
        assert_eq!(
            enabled(&missing, "macros"),
            Some(true),
            "a missing buttons page is added on"
        );
    }

    #[test]
    fn a_switch_keeps_the_stored_order_and_ignores_pages_it_does_not_know() {
        let stored = vec![
            page("touchpad", true),
            page("unknown", false),
            page("usage", true),
        ];
        let next = with_row(&stored, Row::Pc, false);
        let order: Vec<&str> = next.iter().map(|page| page.id.as_str()).collect();
        assert_eq!(order[0], "touchpad");
        assert_eq!(order[1], "unknown");
        assert_eq!(order[2], "usage");
        assert_eq!(enabled(&next, "usage"), Some(false));
        assert_eq!(
            enabled(&next, "system"),
            Some(false),
            "a missing pair page is added"
        );
    }

    /// Draws the section once and returns its words with where each stands.
    fn drawn(store: &LayoutStore) -> Vec<(String, f32)> {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let mut view = ExtrasView::default();
        let mut words = Vec::new();
        for frame in 0..2 {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(640.0, 600.0))),
                time: Some(f64::from(frame) / 30.0),
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| show(ui, store, &mut view));
            output.textures_delta.clear();
            words.clear();
            for clipped in output.shapes {
                if let egui::Shape::Text(text) = clipped.shape {
                    let top = text.visual_bounding_rect().top();
                    words.push((text.galley.text().to_owned(), top));
                }
            }
        }
        words
    }

    #[test]
    fn the_deck_comes_first_and_is_always_there() {
        let dir = tempfile::tempdir().expect("temp dir");
        let store = LayoutStore::load(dir.path().join("layout.toml"));
        let words = drawn(&store);
        let top = |wanted: &str| {
            words
                .iter()
                .find(|(text, _)| text == wanted)
                .unwrap_or_else(|| panic!("no {wanted:?} in {words:?}"))
                .1
        };
        assert!(top("Deck") < top("Music"));
        assert!(top("Music") < top("Touchpad"));
        assert!(top("Touchpad") < top("PC"));
        // Its words stand where the other rows have their switch.
        assert!((top("Always there") - top("Deck")).abs() < 20.0);
    }

    #[test]
    fn each_row_has_its_words_and_its_picture() {
        assert_eq!(Row::Music.name(), "Music");
        assert_eq!(Row::Music.line(), "What is playing, and the volume");
        assert_eq!(Row::Music.picture(), "music-notes");
        assert_eq!(Row::Touchpad.line(), "Pointer and keyboard");
        assert_eq!(Row::Touchpad.picture(), "cursor-click");
        assert_eq!(Row::Pc.line(), "Readings, AI limits and power");
        assert_eq!(Row::Pc.picture(), "desktop-tower");
        assert_eq!(Row::ALL.len(), 3, "Agents is not in the app yet");
    }
}
