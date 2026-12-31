//! Settings: one box, 640px
//! wide, with rows of at least 76px: PC name, Start with the PC, Keep running, Power
//! buttons, AI chats, only while the touchpad and keyboard lack their permission on Linux the
//! row that asks for it, and the Updates row last. Each switch applies at once; one
//! that cannot be stored goes back and a soft line says why.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, Id, Rect, RichText, Sense, Stroke, Ui, UiBuilder, pos2, vec2};

use deck_host::identity::HostIdentity;

use crate::autostart;
use crate::buttons::model::EmptyDeck;
use crate::look::colors::{GREEN, LINE, PANEL, SOFT, TEXT};
use crate::look::field;
use crate::look::key::{self, Button, Width};
use crate::look::lines::{Line, Lines};
use crate::look::{fonts, switch};
use crate::pc_name;
use crate::settings::{self, DesktopSettings};
use crate::theme;
use crate::update_ui::UiAction;
use crate::update_words::RowView;

/// The box is 640px wide and its rows at least 76px high.
const BOX_WIDTH: f32 = 640.0;
/// A row is at least 76px. Every row after the first has a 1px line above it.
const ROW_HEIGHT: f32 = 76.0;
const ROW_PADDING_X: f32 = 18.0;
const BOX_CORNER: u8 = 18;
/// The PC name field is 260px wide.
const NAME_FIELD_WIDTH: f32 = 260.0;
/// The name is stored this long after the last key, or when the field is left.
const NAME_SAVE_AFTER: Duration = Duration::from_millis(800);
const NAME_LINE: f32 = 21.6;
/// The line under a row's name: 13px.
const SMALL_LINE: f32 = 17.55;
const ALLOW_HEIGHT: f32 = 44.0;
/// Between two buttons of one row.
const BUTTON_GAP: f32 = 10.0;
/// The words of a row take this share of its width; the Updates row's buttons are narrow, so its words take more.
const TEXT_SHARE: f32 = 0.6;
const UPDATE_TEXT_SHARE: f32 = 0.72;

pub const START_AT_LOGIN_LABEL: &str = "Start with the PC";
pub const KEEP_RUNNING_LABEL: &str = "Keep running";
pub const KEEP_RUNNING_LINE: &str = "Your phone stays connected when the window is closed";
/// The same where an icon stays beside the clock.
pub const KEEP_RUNNING_TRAY_LINE: &str =
    "The X only closes the window. Your phone stays connected.";
pub const POWER_LABEL: &str = "Power buttons";
pub const POWER_LINE: &str = "Sleep, restart and turn off from a device";
pub const CHATS_LABEL: &str = "AI chats";
/// AI chats moved to Connections; this row only says where they are now, for this version.
pub const CHATS_LINE: &str = "AI chats are under Connections";
pub const CHATS_BUTTON: &str = "Open Connections";
/// The last words of Settings: whose the logos and names are.
pub const LOGOS_LINE: &str =
    "Logos and names belong to their owners. DrawerDeck is not connected with them.";
pub const PERMISSION_LABEL: &str = "Touchpad and keyboard";
pub const PERMISSION_LINE: &str = "They need your permission once";
pub const UPDATES_LABEL: &str = "Updates";

/// What the window shows of the PC and the permission.
pub struct SettingsView<'a> {
    pub host_name: &'a str,
    /// The touchpad and keyboard lack their permission (Linux).
    pub permission_missing: bool,
    /// An icon beside the clock stays when the window closes.
    pub tray: bool,
    /// The Updates row: its line and its buttons.
    pub update: &'a RowView,
}

/// What a press in Settings asks the window to do besides saving.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SettingsAction {
    /// The power buttons switch was flipped: the phones are made to match.
    Rights,
    /// The AI chats row's button: the Connections section opens.
    OpenConnections,
    /// Allow was pressed for the touchpad and keyboard permission.
    Allow,
    /// A button of the Updates row was pressed.
    Update(UiAction),
    /// The PC name was stored; the pairing code must carry it from now on.
    Renamed(String),
}

pub struct SettingsSection {
    data_dir: PathBuf,
    settings: DesktopSettings,
    /// A line under the box: why a change could not be stored.
    note: Option<String>,
    /// A line under the box: a phone whose rights could not be changed by the power
    /// buttons or the AI chats switch. It goes once every phone matches the switches.
    rights_note: Option<String>,
    /// The name as it is stored, once this window has stored one. Until then the name the host started with.
    name_saved: Option<String>,
    /// The name being typed. None shows the stored name.
    name_text: Option<String>,
    /// When the typed name last changed, for the save a moment after the last key.
    name_changed_at: Option<Instant>,
}

impl SettingsSection {
    /// Load the saved values. Start with the PC follows the real sign-in entry, so
    /// the switch is right even if the entry was removed by hand.
    pub fn load(data_dir: &Path) -> Self {
        let mut settings = settings::load(data_dir);
        if let Ok(enabled) = autostart::is_enabled() {
            settings.start_at_login = enabled;
        }
        Self::with_settings(data_dir, settings)
    }

    /// A section that stores its values in `data_dir`, with `settings` as they are now.
    fn with_settings(data_dir: &Path, settings: DesktopSettings) -> Self {
        Self {
            data_dir: data_dir.to_path_buf(),
            settings,
            note: None,
            rights_note: None,
            name_saved: None,
            name_text: None,
            name_changed_at: None,
        }
    }

    pub fn keep_running_on_close(&self) -> bool {
        self.settings.keep_running_on_close
    }

    /// Whether DrawerDeck is set to start when the user signs in.
    pub fn start_with_pc(&self) -> bool {
        self.settings.start_at_login
    }

    /// Stores a PC name that was typed and is still waiting. Returns it when stored.
    pub fn flush_name(&mut self) -> Option<String> {
        let typed = self.name_text.take()?;
        let saved = self.name_saved.clone().unwrap_or_default();
        self.store_name(&typed, &saved)
    }

    /// The decks without a button, as stored in `desktop.json`.
    pub fn empty_decks(&self) -> Vec<EmptyDeck> {
        self.settings.empty_decks.clone()
    }

    /// How many buttons the way has added, as stored in `desktop.json`.
    pub fn buttons_made(&self) -> u32 {
        self.settings.buttons_made
    }

    /// Saves how many buttons the way has added, so the tips stay as they were.
    pub fn remember_buttons_made(&mut self, made: u32) {
        if self.settings.buttons_made != made {
            self.settings.buttons_made = made;
            self.persist();
        }
    }

    /// Saves the decks without a button, so the next start has them again.
    pub fn remember_empty_decks(&mut self, decks: &[EmptyDeck]) {
        if self.settings.empty_decks != decks {
            self.settings.empty_decks = decks.to_vec();
            self.persist();
        }
    }

    /// The section the window last showed, as stored in `desktop.json`.
    pub fn last_section(&self) -> &str {
        &self.settings.last_section
    }

    /// Saves the section the window now shows, so the next start opens on it.
    pub fn remember_section(&mut self, section_id: &str) {
        if self.settings.last_section != section_id {
            self.settings.last_section = section_id.to_string();
            self.persist();
        }
    }

    /// Whether automatic update checks are wanted (the config file can still turn them off).
    pub fn auto_update_check(&self) -> bool {
        self.settings.auto_update_check
    }

    /// Whether the notice that closing only hides the window has been read.
    pub fn kept_running_told(&self) -> bool {
        self.settings.kept_running_told
    }

    /// Whether the offer "You can answer your AI chats from your phone" was answered.
    /// The version whose "What is new" list was closed last.
    pub fn news_seen(&self) -> Option<&str> {
        self.settings.news_seen.as_deref()
    }

    /// Stores `version` as the one whose "What is new" list was closed.
    pub fn mark_news_seen(&mut self, version: &str) -> Result<(), String> {
        let before = self.settings.news_seen.take();
        self.settings.news_seen = Some(version.to_string());
        self.store_or_revert(|settings| settings.news_seen = before)
    }

    pub fn answer_offer_told(&self) -> bool {
        self.settings.answer_offer_told
    }

    /// Stores that the offer "You can answer your AI chats from your phone" was answered.
    pub fn mark_answer_offer_told(&mut self) {
        self.settings.answer_offer_told = true;
        self.persist();
    }

    /// Stores that the notice about closing the window was read.
    pub fn mark_kept_running_told(&mut self) {
        self.settings.kept_running_told = true;
        self.persist();
    }

    /// The power buttons switch as stored. None before the first start with this version decided it.
    pub fn power_buttons(&self) -> Option<bool> {
        self.settings.power_buttons
    }

    /// Stores the first-start decision for the power buttons switch.
    pub fn decide_power_buttons(&mut self, on: bool) -> Result<(), String> {
        let before = self.settings.power_buttons;
        self.settings.power_buttons = Some(on);
        self.store_or_revert(|settings| settings.power_buttons = before)
    }

    /// Stores the power buttons switch. A value that cannot be stored goes back,
    /// and the line under the box says why.
    pub fn set_power_buttons(&mut self, on: bool) -> Result<(), String> {
        let before = self.settings.power_buttons;
        self.settings.power_buttons = Some(on);
        self.store_or_revert(|settings| settings.power_buttons = before)
    }

    /// Shows a line under the box, for a change the window could not make.
    pub fn set_note(&mut self, note: String) {
        self.note = Some(note);
    }

    /// Sets or clears the line about a phone whose rights the switches could not change.
    pub fn set_rights_note(&mut self, note: Option<String>) {
        self.rights_note = note;
    }

    fn store_or_revert(&mut self, revert: impl FnOnce(&mut DesktopSettings)) -> Result<(), String> {
        match settings::save(&self.data_dir, &self.settings) {
            Ok(()) => {
                self.note = None;
                Ok(())
            }
            Err(error) => {
                revert(&mut self.settings);
                self.note = Some(format!("Couldn't save the change. {error}"));
                Err(error)
            }
        }
    }

    fn persist(&mut self) {
        if let Err(error) = settings::save(&self.data_dir, &self.settings) {
            self.note = Some(format!("Couldn't save the change. {error}"));
        }
    }

    /// Draws the box and the line under it. Returns what the window must do next.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        ctx: &egui::Context,
        view: &SettingsView<'_>,
    ) -> Option<SettingsAction> {
        let mut action = None;
        let width = ui.available_width().min(BOX_WIDTH);
        // The rows from the top: name, start, keep running, power, AI chats, then
        // the permission while it is missing, and Updates last.
        let mut heights = vec![ROW_HEIGHT, ROW_HEIGHT, ROW_HEIGHT, ROW_HEIGHT, ROW_HEIGHT];
        if view.permission_missing {
            heights.push(ROW_HEIGHT);
        }
        heights.push(ROW_HEIGHT);
        let total: f32 = heights.iter().sum::<f32>() + (heights.len() - 1) as f32;
        let (area, _) = ui.allocate_exact_size(vec2(width, total), Sense::hover());
        ui.painter()
            .rect_filled(area, egui::CornerRadius::same(BOX_CORNER), PANEL);
        let rects = row_rects(area, &heights);
        for rect in rects.iter().skip(1) {
            ui.painter()
                .hline(area.x_range(), rect.top() - 1.0, Stroke::new(1.0, LINE));
        }

        let name_row = rects[0];
        if let Some(renamed) = self.name_row(ui, ctx, name_row, view.host_name) {
            action = Some(SettingsAction::Renamed(renamed));
        }

        let start_row = rects[1];
        let mut start = self.settings.start_at_login;
        if switch_row(
            ui,
            start_row,
            START_AT_LOGIN_LABEL,
            &[],
            &mut start,
            "settings-start",
        ) {
            self.set_start_at_login(start);
        }

        let keep_row = rects[2];
        let mut keep = self.settings.keep_running_on_close;
        if switch_row(
            ui,
            keep_row,
            KEEP_RUNNING_LABEL,
            &[(keep_running_line(view.tray), SOFT)],
            &mut keep,
            "settings-keep",
        ) {
            self.set_keep_running(keep);
        }

        let power_row = rects[3];
        let mut power = self.settings.power_buttons == Some(true);
        if switch_row(
            ui,
            power_row,
            POWER_LABEL,
            &[(POWER_LINE, SOFT)],
            &mut power,
            "settings-power",
        ) && self.set_power_buttons(power).is_ok()
        {
            action = Some(SettingsAction::Rights);
        }

        let chats_row = rects[4];
        if link_row(
            ui,
            chats_row,
            CHATS_LABEL,
            &[(CHATS_LINE, SOFT)],
            CHATS_BUTTON,
            "settings-chats",
        ) {
            action = Some(SettingsAction::OpenConnections);
        }

        let mut next = 5;
        if view.permission_missing {
            if permission_row(ui, rects[next]) {
                action = Some(SettingsAction::Allow);
            }
            next += 1;
        }

        if let Some(pressed) = update_row(ui, rects[next], view.update) {
            action = Some(SettingsAction::Update(pressed));
        }

        for note in [&self.note, &self.rights_note].into_iter().flatten() {
            ui.add_space(12.0);
            ui.label(
                RichText::new(note)
                    .font(fonts::text(13.0))
                    .color(theme::danger()),
            );
        }
        ui.add_space(16.0);
        ui.label(
            RichText::new(LOGOS_LINE)
                .font(fonts::text(12.0))
                .color(SOFT),
        );
        action
    }

    /// The PC name: a field 260px wide. It is stored a moment after the last key,
    /// or when it is left; a blank name stores nothing and the old name comes back.
    /// Returns the name when it was stored.
    fn name_row(
        &mut self,
        ui: &mut Ui,
        ctx: &egui::Context,
        row: Rect,
        host_name: &str,
    ) -> Option<String> {
        let saved = self
            .name_saved
            .get_or_insert_with(|| host_name.to_string())
            .clone();
        let mut text = self.name_text.clone().unwrap_or_else(|| saved.clone());
        draw_row_words(ui, row, pc_name::LABEL, &[]);
        let spot = Rect::from_min_size(
            pos2(
                row.right() - ROW_PADDING_X - NAME_FIELD_WIDTH,
                row.center().y - field::FIELD_HEIGHT / 2.0,
            ),
            vec2(NAME_FIELD_WIDTH, field::FIELD_HEIGHT),
        );
        let mut child = ui.new_child(UiBuilder::new().max_rect(spot));
        let id = Id::NULL.with("settings-pc-name");
        let edit = field::field(
            &mut child,
            id,
            &mut text,
            "",
            pc_name::LABEL,
            NAME_FIELD_WIDTH,
        );
        if edit.changed() {
            self.name_text = Some(text.clone());
            self.name_changed_at = Some(Instant::now());
        }
        let typing = self.name_text.is_some();
        let waited = self
            .name_changed_at
            .is_some_and(|at| at.elapsed() >= NAME_SAVE_AFTER);
        if typing && !waited {
            ctx.request_repaint_after(NAME_SAVE_AFTER);
        }
        if typing && (edit.lost_focus() || waited) {
            return self.store_name(&text, &saved);
        }
        None
    }

    fn store_name(&mut self, typed: &str, saved: &str) -> Option<String> {
        self.name_text = None;
        self.name_changed_at = None;
        let name = pc_name::name_to_store(typed, saved)?;
        match HostIdentity::set_host_name(&self.data_dir, &name) {
            Ok(identity) => {
                self.name_saved = Some(identity.host_name.clone());
                self.note = None;
                Some(identity.host_name)
            }
            Err(error) => {
                self.note = Some(format!("Couldn't save the PC name. {error}"));
                None
            }
        }
    }

    /// Keep running is stored at once; a value that cannot be stored goes back.
    fn set_keep_running(&mut self, value: bool) {
        let before = self.settings.keep_running_on_close;
        self.settings.keep_running_on_close = value;
        let _ = self.store_or_revert(|settings| settings.keep_running_on_close = before);
    }

    /// Start with the PC follows the sign-in entry: the entry is written first, and
    /// a failure leaves the switch where it was.
    fn set_start_at_login(&mut self, value: bool) {
        match autostart::set_enabled(value) {
            Ok(()) => {
                let before = self.settings.start_at_login;
                self.settings.start_at_login = value;
                let _ = self.store_or_revert(|settings| settings.start_at_login = before);
            }
            Err(error) => {
                self.note = Some(format!("Couldn't change start at login. {error}"));
            }
        }
    }
}

/// The rows of the box from the top, one under the other. Each row is as high as it
/// is given, and every row after the first starts 1px lower, below the line above it.
fn row_rects(area: Rect, heights: &[f32]) -> Vec<Rect> {
    let mut top = area.top();
    heights
        .iter()
        .enumerate()
        .map(|(index, height)| {
            if index > 0 {
                top += 1.0;
            }
            let rect = Rect::from_min_size(pos2(area.left(), top), vec2(area.width(), *height));
            top += height;
            rect
        })
        .collect()
}

/// What the line under Keep running says, with an icon beside the clock or without.
fn keep_running_line(tray: bool) -> &'static str {
    if tray {
        KEEP_RUNNING_TRAY_LINE
    } else {
        KEEP_RUNNING_LINE
    }
}

/// A row's words at its left: the name, and the lines under it, each in its own colour.
fn draw_row_words(ui: &Ui, row: Rect, name: &str, lines: &[(&str, Color32)]) {
    draw_row_words_in(ui, row, name, lines, TEXT_SHARE);
}

/// A row's words as lines: the name, then each line in its colour.
fn words_block<'a>(name: &'a str, lines: &[(&'a str, Color32)]) -> Vec<Line<'a>> {
    let mut block = vec![Line::new(name, fonts::text(16.0), TEXT, NAME_LINE)];
    block.extend(
        lines
            .iter()
            .map(|(line, colour)| Line::new(line, fonts::text(13.0), *colour, SMALL_LINE)),
    );
    block
}

/// Like `draw_row_words`, with its words given `share` of the row's width.
fn draw_row_words_in(ui: &Ui, row: Rect, name: &str, lines: &[(&str, Color32)], share: f32) {
    let words = Lines::lay(ui, row.width() * share, &words_block(name, lines));
    let at = pos2(
        row.left() + ROW_PADDING_X,
        row.center().y - words.height / 2.0,
    );
    words.paint(ui.painter(), at);
}

/// One row with a button at its right, in the look of the Updates row's buttons. Returns true when it is pressed.
fn link_row(
    ui: &mut Ui,
    row: Rect,
    name: &str,
    lines: &[(&str, Color32)],
    button_words: &str,
    id: &str,
) -> bool {
    draw_row_words(ui, row, name, lines);
    let width = ui
        .painter()
        .layout_no_wrap(button_words.to_owned(), fonts::medium(15.0), TEXT)
        .size()
        .x
        + 2.0 * 16.0;
    let spot = Rect::from_min_size(
        pos2(
            row.right() - ROW_PADDING_X - width,
            row.center().y - ALLOW_HEIGHT / 2.0,
        ),
        vec2(width, ALLOW_HEIGHT),
    );
    let button = Button {
        width: Width::Exact(width, ALLOW_HEIGHT),
        ..Button::new(Id::NULL.with(id), button_words)
    };
    key::button(&mut ui.new_child(UiBuilder::new().max_rect(spot)), &button).acted
}

/// One row with a switch at its right. Returns true when the switch was used.
fn switch_row(
    ui: &mut Ui,
    row: Rect,
    name: &str,
    lines: &[(&str, Color32)],
    on: &mut bool,
    id: &str,
) -> bool {
    draw_row_words(ui, row, name, lines);
    let spot = Rect::from_center_size(
        pos2(
            row.right() - ROW_PADDING_X - switch::TRACK.x / 2.0,
            row.center().y,
        ),
        switch::TRACK + vec2(12.0, 12.0),
    );
    let mut child = ui.new_child(UiBuilder::new().max_rect(spot));
    switch::switch(&mut child, Id::NULL.with(id), name, on, true)
}

/// The Updates row: its words, and its buttons at the right in the order given. Returns the
/// action of the button pressed.
fn update_row(ui: &mut Ui, row: Rect, view: &RowView) -> Option<UiAction> {
    let colour = if view.danger { theme::danger() } else { SOFT };
    draw_row_words_in(
        ui,
        row,
        UPDATES_LABEL,
        &[(&view.line, colour)],
        UPDATE_TEXT_SHARE,
    );
    let widths: Vec<f32> = view
        .steps
        .iter()
        .map(|step| {
            ui.painter()
                .layout_no_wrap(step.words.to_owned(), fonts::medium(15.0), TEXT)
                .size()
                .x
                + 2.0 * 16.0
                + if step.picture.is_some() {
                    20.0 + 8.0
                } else {
                    0.0
                }
        })
        .collect();
    let total: f32 = widths.iter().map(|width| width + BUTTON_GAP).sum();
    let mut left = row.right() - ROW_PADDING_X - total + BUTTON_GAP;
    let mut pressed = None;
    for (index, (step, width)) in view.steps.iter().zip(widths).enumerate() {
        let spot = Rect::from_min_size(
            pos2(left, row.center().y - ALLOW_HEIGHT / 2.0),
            vec2(width, ALLOW_HEIGHT),
        );
        let button = Button {
            words: Some(step.words),
            picture: step.picture,
            tint: step.tint,
            lit: step.lit,
            enabled: step.enabled,
            width: Width::Exact(width, ALLOW_HEIGHT),
            ..Button::new(Id::NULL.with(("settings-update", index)), step.words)
        };
        let hit = key::button(&mut ui.new_child(UiBuilder::new().max_rect(spot)), &button);
        if hit.acted {
            pressed = Some(step.action);
        }
        left += width + BUTTON_GAP;
    }
    pressed
}

/// The permission row: its words, and Allow in the green lit face. Returns true when Allow is pressed.
fn permission_row(ui: &mut Ui, row: Rect) -> bool {
    draw_row_words(ui, row, PERMISSION_LABEL, &[(PERMISSION_LINE, SOFT)]);
    // The face is as wide as its word with 16px on each side, as the notices' buttons are.
    let words = ui
        .painter()
        .layout_no_wrap("Allow".to_owned(), fonts::medium(15.0), TEXT)
        .size()
        .x;
    let width = words + 2.0 * 16.0;
    let spot = Rect::from_min_size(
        pos2(
            row.right() - ROW_PADDING_X - width,
            row.center().y - ALLOW_HEIGHT / 2.0,
        ),
        vec2(width, ALLOW_HEIGHT),
    );
    let allow = Button {
        words: Some("Allow"),
        lit: true,
        tint: GREEN,
        width: Width::Exact(width, ALLOW_HEIGHT),
        ..Button::new(Id::NULL.with("settings-allow"), "Allow")
    };
    key::button(&mut ui.new_child(UiBuilder::new().max_rect(spot)), &allow).acted
}

#[cfg(test)]
mod tests {

    use super::*;

    #[test]
    fn the_labels_are_the_plain_copy_of_the_picture() {
        assert_eq!(START_AT_LOGIN_LABEL, "Start with the PC");
        assert_eq!(
            KEEP_RUNNING_LINE,
            "Your phone stays connected when the window is closed"
        );
        assert_eq!(POWER_LINE, "Sleep, restart and turn off from a device");
        assert_eq!(PERMISSION_LINE, "They need your permission once");
    }

    #[test]
    fn a_failed_save_puts_the_power_switch_back() {
        let dir = tempfile::tempdir().expect("temp dir");
        // A file where the data folder should be: nothing can be stored there.
        let blocked = dir.path().join("not-a-folder");
        std::fs::write(&blocked, "x").expect("write");
        let mut section = SettingsSection::with_settings(&blocked, DesktopSettings::default());
        assert_eq!(section.power_buttons(), None);
        assert!(section.set_power_buttons(true).is_err());
        assert_eq!(section.power_buttons(), None, "the switch goes back");
        assert!(
            section
                .note
                .as_deref()
                .unwrap_or_default()
                .contains("Couldn't save")
        );
    }

    #[test]
    fn the_line_under_keep_running_says_what_the_x_does() {
        assert_eq!(
            keep_running_line(true),
            "The X only closes the window. Your phone stays connected."
        );
        assert_eq!(
            keep_running_line(false),
            "Your phone stays connected when the window is closed"
        );
    }

    #[test]
    fn a_name_typed_just_before_the_window_closes_is_stored() {
        let dir = tempfile::tempdir().expect("temp dir");
        HostIdentity::load_or_create(dir.path(), Some("Old name")).expect("identity");
        let mut section = SettingsSection::load(dir.path());
        assert_eq!(section.flush_name(), None, "nothing typed");
        section.name_saved = Some("Old name".to_string());
        section.name_text = Some("New name".to_string());
        assert_eq!(section.flush_name().as_deref(), Some("New name"));
        let stored = HostIdentity::load_or_create(dir.path(), None).expect("identity");
        assert_eq!(stored.host_name, "New name");
        assert_eq!(section.flush_name(), None, "stored once");
    }

    #[test]
    fn a_failed_save_puts_keep_running_back() {
        let dir = tempfile::tempdir().expect("temp dir");
        let blocked = dir.path().join("not-a-folder");
        std::fs::write(&blocked, "x").expect("write");
        let mut section = SettingsSection::with_settings(&blocked, DesktopSettings::default());
        assert!(section.keep_running_on_close());
        section.set_keep_running(false);
        assert!(section.keep_running_on_close(), "the switch goes back");
        assert!(section.note.is_some());
    }

    #[test]
    fn a_stored_power_switch_is_read_back_and_kept() {
        let dir = tempfile::tempdir().expect("temp dir");
        let mut section = SettingsSection::with_settings(dir.path(), DesktopSettings::default());
        section.set_power_buttons(true).expect("store on");
        assert_eq!(settings::load(dir.path()).power_buttons, Some(true));
        section.set_power_buttons(false).expect("store off");
        assert_eq!(settings::load(dir.path()).power_buttons, Some(false));
    }

    #[test]
    fn rows_stand_one_under_the_other_with_a_1px_line_between_them() {
        let area = Rect::from_min_size(pos2(10.0, 20.0), vec2(640.0, 0.0));
        let rects = row_rects(area, &[76.0, 76.0, 110.0]);
        assert_eq!(rects[0].top(), 20.0);
        assert_eq!(
            rects[1].top(),
            20.0 + 77.0,
            "the line is at 96, the row starts at 97"
        );
        assert_eq!(rects[2].top(), 20.0 + 77.0 + 77.0);
        assert_eq!(rects[2].height(), 110.0);
        assert!(
            rects
                .iter()
                .all(|rect| rect.width() == 640.0 && rect.left() == 10.0)
        );
        // Five rows at 76px took 76 + 4 * 77 = 384px before a row could grow.
        let five = row_rects(area, &[76.0; 5]);
        assert_eq!(five[4].bottom(), 20.0 + 76.0 + 4.0 * 77.0);
    }

    /// Runs `check` with the window's fonts laid out, the way the box lays its words.
    fn with_window_fonts(check: impl Fn(&mut Ui)) {
        let ctx = egui::Context::default();
        let mut definitions = egui::FontDefinitions::default();
        fonts::add_to(&mut definitions);
        ctx.set_fonts(definitions);
        // The fonts take effect from the next pass on.
        // The outputs carry texture uploads that no test needs; they are dropped as handled.
        let mut first = ctx.run_ui(egui::RawInput::default(), |_| {});
        first.textures_delta.clear();
        let mut second = ctx.run_ui(egui::RawInput::default(), |ui| check(ui));
        second.textures_delta.clear();
    }

    #[test]
    fn a_line_with_no_words_keeps_its_room_so_nothing_moves_when_the_answer_comes() {
        with_window_fonts(|ui| {
            let empty = Lines::lay(
                ui,
                BOX_WIDTH * TEXT_SHARE,
                &[Line::new("", fonts::text(13.0), SOFT, SMALL_LINE)],
            );
            assert!(empty.height >= SMALL_LINE - 0.5, "{}", empty.height);
        });
    }
}
