//! "If you want": the options a button has, each as a sentence that says what
//! happens now, for on and for off. Each kind has its own; "Ask me first" is on
//! every kind and always last. One list for the last page of the way and for the
//! column of a chosen button. The model is pure; `show` draws the rows, changes
//! the form, and says which page an option needs (`Go`).

use eframe::egui::{self, Id, Rect, Sense, Shape, Ui, pos2, vec2};

use super::OneOf;
use super::level;
use super::made;
use super::nav;
use super::parts;
use super::reach::{self, Reach};
use super::results;
use super::sentence;
use super::which;
use crate::buttons::choices::Choice;
use crate::buttons::deck::tint_of;
use crate::buttons::edit_model::stop_name;
use crate::buttons::edit_parts::place;
use crate::buttons::edit_switch;
use crate::buttons::open_file;
use crate::buttons::programs::Programs;
use crate::buttons::switch_form;
use crate::buttons::widgets;
use crate::look::colors::{SOFT, TAB_FACE, TEXT, TRAY};
use crate::look::fonts;
use crate::look::key::{self, Button, Width, corners};
use crate::look::switch::{Ground, switch_on};
use crate::macros::model::MacroForm;
use deck_host::macros::KeysTo;
use deck_host::macros::level::LevelOf;

/// The options a button can have.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wish {
    /// A mic: "Everywhere" or "Only in one program", with the program's "Change".
    OneProgram,
    /// "Hold them down while I press": keys stay down while the finger is there.
    Hold,
    /// "Show on and off": keys, a script or a program, with the way the button knows it.
    OnOff,
    /// "Another script turns it off".
    OffScript,
    /// "What it says": the two words of a button that shows on and off.
    Words,
    /// "Run it quietly": a file runs without a window, with its time limit.
    Quiet,
    /// "Use it as a wheel": keys for turning right and keys for turning left.
    Wheel,
    /// "Stop it if it takes too long": a script's time limit.
    Stop,
    /// "Ask me first": the phone asks before the press does anything.
    Ask,
    /// "How you use it": a level's wheel or slider, one press to change.
    How,
    /// "Which ones": the outputs of one of a few, each on or off, named.
    Which,
}

/// The times "Stop it if it takes too long" offers, in seconds; off is never.
pub const STOP_TIMES: [u64; 4] = [30, 60, 300, 3600];

/// The options of a button of `choice` as its form stands, in the order they are
/// drawn, for what this PC can do (`reach`). "Ask me first" is always last. Where a mic of one program or
/// keys cannot be used, its option is left out, unless the button has it already:
/// then the option stays, so that it says so. Options that cannot be combined are
/// not offered together: keys that are held neither show on and off nor ask first
/// (there is no time while the finger is down), and a wheel is only keys that are
/// neither held, shown on and off, nor for one program.
pub fn wishes_of_at(choice: Choice, form: &MacroForm, reach: Reach) -> Vec<Wish> {
    let mut list = Vec::new();
    let shows = form.switch.is_some();
    let words = shows.then_some(Wish::Words);
    match choice {
        Choice::Mic | Choice::Talk => {
            if reach.mic || form.of.is_some() {
                list.push(Wish::OneProgram);
            }
        }
        Choice::Keys => {
            if form.hold || !shows {
                list.push(Wish::Hold);
            }
            if shows || !form.hold {
                list.push(Wish::OnOff);
            }
            list.extend(words);
            if reach.levels.keys && !form.hold && !shows && form.to.is_none() {
                list.push(Wish::Wheel);
            }
        }
        Choice::Script => {
            list.push(Wish::OnOff);
            list.extend(shows.then_some(Wish::OffScript));
            list.extend(words);
            list.push(Wish::Stop);
        }
        Choice::Program => {
            list.push(Wish::OnOff);
            list.extend(words);
        }
        // Only where the host lets the file run without a window; one that is quiet can be switched off.
        Choice::Open => {
            if form.quiet || open_file::seen(&form.file).quiet_fits {
                list.push(Wish::Quiet);
            }
        }
        // A level is used as a wheel or a slider; it has no "Ask me first".
        Choice::Level => list.extend(form.level.as_ref().map(|level| match level.of {
            LevelOf::Keys => Wish::Wheel,
            _ => Wish::How,
        })),
        Choice::Few => list.push(Wish::Which),
        _ => {}
    }
    let held = choice == Choice::Keys && form.hold;
    // An app button asks by itself where it matters (going live, stopping), and no other wish is kept.
    if !held && !matches!(choice, Choice::Level | Choice::Few | Choice::App) {
        list.push(Wish::Ask);
    }
    list
}

/// What the program option of a mic says for on and for off.
pub fn one_program_line(on: bool) -> &'static str {
    if on {
        "Everywhere else your mic stays as it is."
    } else {
        "Now it is muted everywhere."
    }
}

/// The line under a program option. Only a probe that said no makes a button that
/// has its program say the PC cannot do it; an answer not known yet gives the
/// option's usual line.
pub fn program_line(set: bool, answer: reach::Answer) -> &'static str {
    if set && answer == reach::Answer::Fails {
        ONE_PROGRAM_MISSING
    } else {
        one_program_line(set)
    }
}

/// What the program option says on a PC that cannot do it, for a button that has its program.
pub const ONE_PROGRAM_MISSING: &str = "This PC cannot do this, so the button does nothing here.";

/// Whether a time limit is set. A limit of 0 is "never".
pub fn stop_on(form: &MacroForm) -> bool {
    form.timeout
        .trim()
        .parse::<u64>()
        .is_ok_and(|secs| secs != 0)
}

/// Sets the time limit: `secs`, where 0 is never.
pub fn set_stop(form: &mut MacroForm, secs: u64) {
    form.timeout = secs.to_string();
}

/// The times the segments offer, with a stored time that is none of them kept
/// at the end.
pub fn stop_options(form: &MacroForm) -> Vec<u64> {
    made::stop_options(form)
        .into_iter()
        .filter(|secs| *secs != 0)
        .collect()
}

/// The words of a switch, the usual ones where none is written.
pub fn words_of(form: &MacroForm) -> (String, String) {
    match &form.switch {
        Some(switch) => (
            if switch.on.is_empty() {
                "On".into()
            } else {
                switch.on.clone()
            },
            if switch.off.is_empty() {
                "Off".into()
            } else {
                switch.off.clone()
            },
        ),
        None => ("On".into(), "Off".into()),
    }
}

/// Sets the words a switch shows on and off, on the switch the form holds.
pub fn set_words(form: &mut MacroForm, on: &str, off: &str) {
    let switch = form.switch.get_or_insert_with(Default::default);
    switch.on = on.to_string();
    switch.off = off.to_string();
}

/// "Ask me first": a press asks before it acts.
pub fn set_ask(form: &mut MacroForm, ask: bool) {
    form.confirm = ask;
}

/// "Hold them down while I press": the keys stay down while the button is
/// pressed. Keys that are held cannot ask first, so holding them clears it.
pub fn set_hold(form: &mut MacroForm, hold: bool) {
    form.hold = hold;
    if hold {
        form.confirm = false;
    }
}

/// The sentence under the title of "Ask me first", for on and for off.
pub fn ask_line(on: bool) -> &'static str {
    if on {
        "Your phone asks \"Are you sure?\" before it does it."
    } else {
        "So that a wrong tap does nothing."
    }
}

/// The sentence under the title of "Stop it if it takes too long", for on and for off.
pub fn stop_line(on: bool) -> &'static str {
    if on {
        "After this time DrawerDeck ends it."
    } else {
        "Now it runs until it is finished."
    }
}

const WISH_CORNER: f32 = 14.0;
/// What stays in view round a stop the list scrolls to: its option's words.
const ROOM_ROUND: f32 = 16.0;
/// The corners of a way of use's segment (11 points).
const SEGMENT_CORNER: u8 = 11;
const WISH_PADDING_X: f32 = 15.0;
const WISH_PADDING_Y: f32 = 13.0;
pub const WISH_MARGIN: f32 = 9.0;
/// The room under a label before the field it names: 7px.
const LABEL_GAP: f32 = 7.0;
const TITLE_SIZE: f32 = 16.0;
const LINE_SIZE: f32 = 14.0;
const TITLE_LINE: f32 = 20.0;
const LINE_HEIGHT: f32 = 19.0;
const LINE_GAP: f32 = 2.0;
/// The switch's track is 58px wide; its room is the track with its touch margin.
const SWITCH_WIDTH: f32 = 58.0;
const SWITCH_ROOM: egui::Vec2 = egui::vec2(70.0, 46.0);
const SWITCH_GAP: f32 = 14.0;

/// A page that an option needs before it can change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Go {
    /// "In which program?" for a mic.
    Program(OneOf),
    /// "Show it once": the watch.
    Watch,
    /// The script that turns the button off.
    OffScript,
    /// The keys for turning a wheel left.
    Wheel,
    /// The wheel is switched off: the keys of turning right are a button again.
    Keys,
}

/// What a frame of the options changed: a choice made (stored at once), or words
/// typed (stored after a pause, as the column does with typing).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Edited {
    pub now: bool,
    pub typed: bool,
    pub go: Option<Go>,
}

/// One option drawn as a row: its title and what it does now on the left, and
/// its switch on the right, in a rounded sunk box. Returns
/// true when the switch was changed.
fn row(
    ui: &mut Ui,
    salt: &'static str,
    id: Id,
    title: &str,
    line: &str,
    on: &mut bool,
    above: f32,
) -> bool {
    tray(ui, salt, id, title, line, on, above, None)
}

/// A stop for the keyboard of the sheet. The column has no steering of its own,
/// and its widgets must not be stops under the sheet's shade. When the keyboard
/// comes to a stop, the list scrolls to it.
fn stop(ui: &Ui, salt: &str, id: Id, rect: Rect) {
    if salt != "sheet" {
        return;
    }
    nav::register(ui.ctx(), id, rect);
    let focused = ui.ctx().memory(|memory| memory.has_focus(id));
    let seen = id.with("way-seen");
    let was = ui.ctx().data(|data| data.get_temp::<bool>(seen)) == Some(true);
    if focused && !was {
        ui.scroll_to_rect(rect.expand(ROOM_ROUND), None);
    }
    if focused != was {
        ui.ctx().data_mut(|data| data.insert_temp(seen, focused));
    }
}

/// An option drawn as a tray: its title and what it does now on the left, and its
/// switch on the right, centred on the two lines, as every option has it. While
/// the option is on, `more` draws under the title inside the same tray. The tray's
/// ground is drawn last, sized to what is inside it. Returns true when the switch
/// was changed.
#[allow(clippy::too_many_arguments)]
fn tray(
    ui: &mut Ui,
    salt: &'static str,
    id: Id,
    title: &str,
    line: &str,
    on: &mut bool,
    above: f32,
    more: Option<&mut dyn FnMut(&mut Ui)>,
) -> bool {
    ui.add_space(above);
    let width = ui.available_width();
    let text_width = (width - 2.0 * WISH_PADDING_X - SWITCH_GAP - SWITCH_WIDTH).max(60.0);
    let painter = ui.painter().clone();
    let title_galley = painter.layout(
        title.to_owned(),
        fonts::medium(TITLE_SIZE),
        TEXT,
        text_width,
    );
    let line_galley = painter.layout(line.to_owned(), fonts::text(LINE_SIZE), SOFT, text_width);
    let title_high = title_galley.size().y.max(TITLE_LINE);
    let line_high = line_galley.size().y.max(LINE_HEIGHT);
    let height = 2.0 * WISH_PADDING_Y + title_high + LINE_GAP + line_high;
    let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    let ground = painter.add(Shape::Noop);
    let left = rect.left() + WISH_PADDING_X;
    let top = rect.top() + WISH_PADDING_Y;
    let title_top = top + (title_high - title_galley.size().y) / 2.0;
    painter.galley(pos2(left, title_top), title_galley, TEXT);
    let line_top = top + title_high + LINE_GAP + (line_high - line_galley.size().y) / 2.0;
    painter.galley(pos2(left, line_top), line_galley, SOFT);
    let switch_at = Rect::from_center_size(
        pos2(
            rect.right() - WISH_PADDING_X - SWITCH_WIDTH / 2.0,
            rect.center().y,
        ),
        SWITCH_ROOM,
    );
    // The switch takes its place in its own room, so the row keeps its height.
    let shown = *on;
    let mut child = place(ui, switch_at);
    let changed = switch_on(&mut child, id, title, on, true, Ground::Row);
    stop(ui, salt, id, switch_at);
    let mut bottom = rect.bottom();
    if let (true, Some(more)) = (shown, more) {
        ui.add_space(WISH_MARGIN);
        ui.horizontal(|ui| {
            ui.add_space(WISH_PADDING_X);
            ui.vertical(|ui| {
                ui.set_max_width(width - 2.0 * WISH_PADDING_X);
                more(ui);
            });
        });
        ui.add_space(WISH_PADDING_Y);
        bottom = ui.cursor().top() - ui.spacing().item_spacing.y;
    }
    painter.set(
        ground,
        Shape::rect_filled(
            Rect::from_min_max(rect.min, pos2(rect.right(), bottom)),
            corners(WISH_CORNER),
            TRAY,
        ),
    );
    changed
}

/// A settings box: the title and what it says on the left, its switch on the
/// right, and, while it is on, what `more` draws under them in the same box. The
/// settings of "More ways" use it. Returns true when the switch was flipped.
pub fn switch_box(
    ui: &mut Ui,
    id: Id,
    title: &str,
    line: &str,
    on: &mut bool,
    more: &mut dyn FnMut(&mut Ui),
) -> bool {
    let mut flipped = false;
    egui::Frame::NONE
        .fill(TRAY)
        .corner_radius(corners(WISH_CORNER))
        .inner_margin(egui::Margin::symmetric(
            WISH_PADDING_X as i8,
            WISH_PADDING_Y as i8,
        ))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    // The words wrap before the switch's room, never under it.
                    ui.set_max_width((ui.available_width() - SWITCH_GAP - SWITCH_ROOM.x).max(60.0));
                    ui.label(
                        egui::RichText::new(title)
                            .font(fonts::medium(TITLE_SIZE))
                            .color(TEXT),
                    );
                    ui.label(
                        egui::RichText::new(line)
                            .font(fonts::text(LINE_SIZE))
                            .color(SOFT),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    flipped = switch_on(ui, id, title, on, true, Ground::Row);
                });
            });
            if *on {
                ui.add_space(WISH_MARGIN);
                more(ui);
            }
        });
    flipped
}

/// Shows the options of `choice` on the form: a row for each, and the segments
/// of the time limit under "Stop it if it takes too long". Returns what changed.
///
/// `salt` tells the sheet's rows from the column's: both can be drawn in one
/// frame, with the sheet over the column, so their ids must not be the same.
#[allow(clippy::too_many_arguments)]
pub fn show(
    ui: &mut Ui,
    choice: Choice,
    form: &mut MacroForm,
    salt: &'static str,
    programs: &mut Programs,
    owner: &str,
    names: &mut Option<super::few_pick::NameEdit>,
    // An option the page shows somewhere else.
    shown_elsewhere: Option<Wish>,
) -> Edited {
    let mut edited = Edited::default();
    let reach = reach::now();
    // The label above the first row leaves 7px; the rows are 9px apart.
    let mut above = WISH_MARGIN - LABEL_GAP;
    let wishes = wishes_of_at(choice, form, reach);
    for wish in wishes
        .into_iter()
        .filter(|wish| Some(*wish) != shown_elsewhere)
    {
        let gap = std::mem::replace(&mut above, WISH_MARGIN);
        let id = Id::NULL.with((salt, "way-wish", wish as u8));
        match wish {
            Wish::OneProgram => one_program(ui, form, salt, programs, gap, &mut edited),
            Wish::Quiet => quiet_row(ui, form, salt, gap, &mut edited),
            Wish::Hold => {
                let mut on = form.hold;
                if row(
                    ui,
                    salt,
                    id,
                    "Hold them down while I press",
                    "Like a walkie-talkie: to talk in a game.",
                    &mut on,
                    gap,
                ) {
                    set_hold(form, on);
                    edited.now = true;
                }
            }
            Wish::OnOff => {
                let known = form
                    .switch
                    .is_some()
                    .then(|| edit_switch::switch_line(form, programs.list()));
                let mut on = known.is_some();
                let mut watch = false;
                let mut more = |ui: &mut Ui| {
                    hint(ui, known.as_deref().unwrap_or_default());
                    watch |= small_button(ui, salt, "way-wish-watch", "Show it once");
                };
                let switched = tray(
                    ui,
                    salt,
                    id,
                    "Show on and off",
                    if choice == Choice::Program {
                        "For a program that each press turns on or off."
                    } else {
                        "The button shows whether it is on."
                    },
                    &mut on,
                    gap,
                    Some(&mut more),
                );
                // Switching on only asks: the watch says how the button knows it.
                if switched && on {
                    edited.go = Some(Go::Watch);
                } else if switched {
                    form.switch = None;
                    edited.now = true;
                }
                if watch {
                    edited.go = Some(Go::Watch);
                }
            }
            Wish::OffScript => {
                let set = switch_form::off_index(form).is_some();
                let mut on = set;
                let mut change = false;
                let line = if set {
                    "Its own script turns it off."
                } else {
                    "The same script runs again."
                };
                let mut more = |ui: &mut Ui| {
                    change |= small_button(ui, salt, "way-wish-off-change", "Change the script");
                };
                let switched = tray(
                    ui,
                    salt,
                    id,
                    "Another script turns it off",
                    line,
                    &mut on,
                    gap,
                    Some(&mut more),
                );
                if switched && on {
                    edited.go = Some(Go::OffScript);
                } else if switched {
                    switch_form::clear_off_press(form);
                    edited.now = true;
                }
                if change {
                    edited.go = Some(Go::OffScript);
                }
            }
            Wish::Wheel => {
                let wheel = form.level.is_some();
                let mut on = wheel;
                if row(
                    ui,
                    salt,
                    id,
                    "Use it as a wheel",
                    "Turn right for these keys, left for others.",
                    &mut on,
                    gap,
                ) {
                    edited.go = Some(if on { Go::Wheel } else { Go::Keys });
                }
            }
            Wish::Stop => {
                let mut on = stop_on(form);
                let line = stop_line(on);
                if row(
                    ui,
                    salt,
                    id,
                    "Stop it if it takes too long",
                    line,
                    &mut on,
                    gap,
                ) {
                    set_stop(form, if on { STOP_TIMES[2] } else { 0 });
                    edited.now = true;
                }
                if on && segments(ui, form, salt) {
                    edited.now = true;
                }
            }
            Wish::Words => {
                let typed = words_rows(ui, form, gap, salt);
                edited.typed |= typed;
            }
            Wish::How => {
                if how_row(ui, form, gap, salt) {
                    edited.now = true;
                }
            }
            Wish::Which => {
                let changed = which::show(ui, form, gap, salt, owner, names);
                edited.now |= changed.now;
                edited.typed |= changed.typed;
            }
            Wish::Ask => {
                let mut on = form.confirm;
                if row(ui, salt, id, "Ask me first", ask_line(on), &mut on, gap) {
                    set_ask(form, on);
                    edited.now = true;
                }
            }
        }
    }
    edited
}

/// The times "Run it quietly" offers, in seconds, and their words; 0 is never.
pub const QUIET_TIMES: [u64; 5] = [30, 60, 300, 3600, 0];
const QUIET_NAMES: [&str; 5] = ["30 s", "1 min", "5 min", "1 h", "Never"];

/// The line under "Run it quietly". `double_click` is whether a double click runs the file.
pub fn quiet_line(on: bool, double_click: bool) -> &'static str {
    match (on, double_click) {
        (true, _) => "No window opens. Your button says Running, Done or Failed.",
        (false, true) => "Now it opens a window of its own if it has one.",
        (false, false) => "Windows opens this kind of file in an editor. Quietly, it runs.",
    }
}

/// "Run it quietly", and under it, while it is on, how long it may take.
fn quiet_row(
    ui: &mut Ui,
    form: &mut MacroForm,
    salt: &'static str,
    above: f32,
    edited: &mut Edited,
) {
    let double_click =
        deck_host::macros::open::double_click_runs(std::path::Path::new(&form.file), cfg!(windows));
    let mut on = form.quiet;
    let line = quiet_line(on, double_click);
    let now = form.timeout.trim().parse::<u64>().unwrap_or(0);
    // A time of a deck file that is none of these leaves every one unchosen.
    let chosen = QUIET_TIMES
        .iter()
        .position(|secs| *secs == now)
        .unwrap_or(QUIET_TIMES.len());
    let mut picked = None;
    let mut more = |ui: &mut Ui| {
        hint(ui, "Stop it if it takes longer than");
        let (at, _) = ui.allocate_exact_size(vec2(ui.available_width(), 44.0), Sense::hover());
        let id = Id::NULL.with((salt, "way-quiet-time"));
        picked = parts::tabs(ui, at, id, &QUIET_NAMES, chosen);
        // As `stop` does: the list scrolls to the times when the keyboard comes to one.
        let has = (0..QUIET_TIMES.len())
            .any(|index| ui.ctx().memory(|memory| memory.has_focus(id.with(index))));
        let seen = id.with("way-seen");
        let was = ui.ctx().data(|data| data.get_temp::<bool>(seen)) == Some(true);
        if salt == "sheet" && has && !was {
            ui.scroll_to_rect(at.expand(ROOM_ROUND), None);
        }
        ui.ctx().data_mut(|data| data.insert_temp(seen, has));
    };
    let id = Id::NULL.with((salt, "way-wish", Wish::Quiet as u8));
    let switched = tray(
        ui,
        salt,
        id,
        "Run it quietly",
        line,
        &mut on,
        above,
        Some(&mut more),
    );
    if switched {
        open_file::set_quiet(form, on);
        edited.now = true;
    } else if let Some(index) = picked {
        set_stop(form, QUIET_TIMES[index]);
        edited.now = true;
    }
}

/// The mic's two sides, "Everywhere" and "Only in one program", and on the second
/// side the program with its "Change".
fn one_program(
    ui: &mut Ui,
    form: &mut MacroForm,
    salt: &'static str,
    programs: &mut Programs,
    above: f32,
    edited: &mut Edited,
) {
    let set = form.of.is_some();
    let line = program_line(set, reach::answers_now().1);
    let to = form.of.clone();
    let mut side = None;
    let mut change = false;
    ui.add_space(above);
    wish_frame(ui, |ui| {
        ui.set_width(ui.available_width());
        wish_words(ui, "Where it mutes your mic", line);
        ui.add_space(10.0);
        let (at, _) = ui.allocate_exact_size(vec2(ui.available_width(), 44.0), Sense::hover());
        let id = Id::NULL.with((salt, "way-wish-one"));
        let chosen = usize::from(set);
        side = parts::tabs(ui, at, id, &["Everywhere", "Only in one program"], chosen)
            .filter(|side| *side != chosen);
        ui.add_space(LABEL_GAP);
        experimental_line(ui);
        if to.is_some() {
            ui.add_space(WISH_MARGIN);
            change = which_program(ui, programs, to.as_ref(), salt);
        }
    });
    // The second side only asks: the program is chosen on its page, and nothing
    // is stored until that choice.
    match side {
        Some(0) => {
            form.of = None;
            edited.now = true;
        }
        Some(_) => edited.go = Some(Go::Program(OneOf::Mic)),
        None if change => edited.go = Some(Go::Program(OneOf::Mic)),
        None => {}
    }
}

/// "Where it mutes your mic" as the last page of a mic button shows it: the two sides, the note
/// and, for the program chosen, its name and "Change". `one` says that the second side is on.
/// Returns the side asked for: 0 everywhere, 1 a program (also from "Change").
pub(super) fn mic_where(
    ui: &mut Ui,
    form: &MacroForm,
    one: bool,
    programs: &mut Programs,
    salt: &'static str,
) -> Option<usize> {
    let (at, _) = ui.allocate_exact_size(vec2(ui.available_width(), 44.0), Sense::hover());
    let id = Id::NULL.with((salt, "way-mic-where"));
    let chosen = usize::from(one);
    let side = parts::tabs(ui, at, id, &super::talk::WHERE, chosen).filter(|side| *side != chosen);
    ui.add_space(LABEL_GAP);
    experimental_line(ui);
    let mut change = false;
    if form.of.is_some() {
        ui.add_space(WISH_MARGIN);
        change = which_program(ui, programs, form.of.as_ref(), salt);
    } else if one {
        // The second side is on and no program is chosen yet.
        ui.add_space(WISH_MARGIN);
        change = small_button(ui, salt, "way-mic-choose", "Choose a program");
    }
    side.or(change.then_some(1))
}

/// Whether a button is for one program, so that it says it may not work in every
/// program: keys that press in one program, and a volume of one program. A mic
/// says it under its switch instead, so it is not here.
pub fn is_for_one_program(choice: Choice, form: &MacroForm) -> bool {
    (choice == Choice::Keys && form.to.is_some())
        || form
            .level
            .as_ref()
            .is_some_and(|level| level.of == LevelOf::Program)
}

/// The note that a button for one program may not work in every program, in the
/// width of the box it is in.
fn experimental_line(ui: &mut Ui) {
    let galley = parts::experimental_galley(ui.painter(), ui.available_width(), LINE_SIZE);
    let (at, _) =
        ui.allocate_exact_size(vec2(ui.available_width(), galley.size().y), Sense::hover());
    ui.painter().galley(at.left_top(), galley, SOFT);
}

/// A line inside an option's box.
fn hint(ui: &mut Ui, words: &str) {
    ui.label(
        egui::RichText::new(words)
            .font(fonts::text(LINE_SIZE))
            .color(SOFT),
    );
    ui.add_space(LABEL_GAP);
}

/// A button inside an option's box. True when it is pressed.
fn small_button(ui: &mut Ui, salt: &'static str, id: &str, words: &str) -> bool {
    let button = Button {
        width: Width::Fit,
        ..Button::new(Id::NULL.with((salt, id)), words)
    };
    let hit = key::button(ui, &button);
    stop(ui, salt, hit.response.id, hit.response.rect);
    hit.acted
}

/// Sets the program a keys button goes to, or the program a mic is for.
pub fn set_program(kind: OneOf, form: &mut MacroForm, to: Option<KeysTo>) {
    match kind {
        OneOf::Mic | OneOf::Talk => form.of = to,
        OneOf::Keys => form.to = to,
    }
}

/// The side of the picture of the program in its option's box.
const PROGRAM_PICTURE: f32 = 40.0;
/// The box the program is in: its ground, its corners and
/// its Change button, 38px high.
const PROGRAM_BOX: egui::Color32 = egui::Color32::from_rgb(0x1B, 0x27, 0x40);
const BOX_CORNER: f32 = 13.0;
const PROGRAM_CHANGE_HEIGHT: f32 = 38.0;
/// The words of "Change" and the room either side of them: the window's own button.
const CHANGE_WORDS: f32 = 15.0;
const CHANGE_PAD: f32 = 16.0;

/// The program an option works in, in its box: its picture and name, and
/// "Change" at the right. Returns true when "Change" is pressed.
fn which_program(
    ui: &mut Ui,
    programs: &mut Programs,
    to: Option<&KeysTo>,
    salt: &'static str,
) -> bool {
    let Some(to) = to else {
        return false;
    };
    let name = sentence::named_program(to, programs.list());
    let icon_path = programs
        .of(&to.command, &to.args)
        .and_then(|(program, _)| program.picture.clone());
    let texture = icon_path.and_then(|path| programs.icon(ui.ctx(), &path));
    let mut pressed = false;
    egui::Frame::NONE
        .fill(PROGRAM_BOX)
        .corner_radius(corners(BOX_CORNER))
        .inner_margin(egui::Margin {
            left: 14,
            right: 10,
            top: 10,
            bottom: 10,
        })
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                // "Change" takes its room first, so that a long name is cut before it.
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let words = ui.painter().layout_no_wrap(
                        "Change".to_owned(),
                        fonts::medium(CHANGE_WORDS),
                        TEXT,
                    );
                    let face = Button {
                        width: Width::Exact(
                            words.size().x + 2.0 * CHANGE_PAD,
                            PROGRAM_CHANGE_HEIGHT,
                        ),
                        ..Button::new(Id::NULL.with((salt, "way-option-program-change")), "Change")
                    };
                    let hit = key::button(ui, &face);
                    stop(ui, salt, hit.response.id, hit.response.rect);
                    pressed = hit.acted;
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        let (picture, _) = ui.allocate_exact_size(
                            vec2(PROGRAM_PICTURE, PROGRAM_PICTURE),
                            Sense::hover(),
                        );
                        ui.painter().rect_filled(
                            picture,
                            corners(11.0),
                            tint_of(results::SLATE).deep,
                        );
                        widgets::badge(
                            ui.painter(),
                            picture.shrink(6.0),
                            Some(&name),
                            texture.as_ref(),
                        );
                        ui.add_space(10.0);
                        let words = egui::RichText::new(&name)
                            .font(fonts::text(16.0))
                            .color(TEXT);
                        ui.add(egui::Label::new(words).truncate());
                    });
                });
            });
        });
    pressed
}

/// The four times as segments, the stored one (if it is none of them) last and chosen.
/// "How you use it": a wheel or a slider, in two segments under the line that
/// says what each does. Returns true when the way was changed; the rest of the
/// button stays as it is.
fn how_row(ui: &mut Ui, form: &mut MacroForm, above: f32, salt: &'static str) -> bool {
    let Some(current) = form.level.as_ref().map(|level| level.how) else {
        return false;
    };
    let mut changed = false;
    ui.add_space(above);
    wish_frame(ui, |ui| {
        ui.set_width(ui.available_width());
        let line = match current {
            deck_host::macros::level::LevelHow::Wheel => "Turn it without looking.",
            deck_host::macros::level::LevelHow::Slider => "Set it to a place at once.",
        };
        wish_words(ui, "How you use it", line);
        ui.add_space(10.0);
        // The two ways in a sunk track: equal halves, 4 points apart.
        egui::Frame::NONE
            .fill(parts::SMALL_FACE)
            .corner_radius(corners(WISH_CORNER))
            .inner_margin(egui::Margin::same(4))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.columns(2, |columns| {
                    for (column, (how, label)) in columns.iter_mut().zip([
                        (deck_host::macros::level::LevelHow::Wheel, "Wheel"),
                        (deck_host::macros::level::LevelHow::Slider, "Slider"),
                    ]) {
                        let on = how == current;
                        // The chosen way is in medium weight.
                        let font = if on {
                            fonts::medium(15.0)
                        } else {
                            fonts::text(15.0)
                        };
                        let button =
                            egui::Button::new(egui::RichText::new(label).font(font).color(if on {
                                TEXT
                            } else {
                                SOFT
                            }))
                            .fill(if on { TAB_FACE } else { parts::SMALL_FACE })
                            .stroke(egui::Stroke::NONE)
                            .min_size(egui::vec2(column.available_width(), 40.0));
                        let mut response = None;
                        column.vertical_centered_justified(|ui| {
                            response = Some(ui.add(button.corner_radius(SEGMENT_CORNER)));
                        });
                        let response = response.expect("the segment is drawn");
                        stop(column, salt, response.id, response.rect);
                        if response.clicked() && !on {
                            changed |= level::set_how(form, how);
                        }
                    }
                });
            });
    });
    changed
}

fn segments(ui: &mut Ui, form: &mut MacroForm, salt: &'static str) -> bool {
    let mut changed = false;
    let times = stop_options(form);
    let current = form.timeout.trim().parse::<u64>().unwrap_or(0);
    ui.horizontal(|ui| {
        for secs in times {
            let on = secs == current;
            let label = stop_name(secs);
            let button = egui::Button::new(
                egui::RichText::new(label)
                    .font(fonts::text(15.0))
                    .color(if on { TEXT } else { SOFT }),
            )
            .fill(if on { TAB_FACE } else { TRAY });
            let response = ui.add(button);
            stop(ui, salt, response.id, response.rect);
            if response.clicked() && !on {
                set_stop(form, secs);
                changed = true;
            }
        }
    });
    changed
}

/// A settings row drawn as "If you want" draws its rows: a tray with the same
/// corners and margins. `add` draws its title, its line and its controls.
pub fn wish_frame<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    egui::Frame::NONE
        .fill(TRAY)
        .corner_radius(corners(WISH_CORNER))
        .inner_margin(egui::Margin::symmetric(
            WISH_PADDING_X as i8,
            WISH_PADDING_Y as i8,
        ))
        .show(ui, add)
        .inner
}

/// The title of a settings row, and under it the line that says what it does.
pub fn wish_words(ui: &mut Ui, title: &str, line: &str) {
    ui.label(
        egui::RichText::new(title)
            .font(fonts::medium(TITLE_SIZE))
            .color(TEXT),
    );
    ui.label(
        egui::RichText::new(line)
            .font(fonts::text(LINE_SIZE))
            .color(SOFT),
    );
}

/// Most letters a word of a switch takes, as its field has always taken.
const WORD_CHARS: usize = 14;
/// Between the two word fields.
const WORD_GAP: f32 = 10.0;

/// What it says: the words on and off, in two fields side by side, in the row of
/// "If you want". Returns true when a word was typed.
fn words_rows(ui: &mut Ui, form: &mut MacroForm, above: f32, salt: &'static str) -> bool {
    let (mut on, mut off) = words_of(form);
    let before = (on.clone(), off.clone());
    ui.add_space(above);
    wish_frame(ui, |ui| {
        wish_words(ui, "What it says", "For example \"Listening\" and \"Off\".");
        ui.add_space(WISH_MARGIN);
        let width = (ui.available_width() - WORD_GAP) / 2.0;
        ui.horizontal(|ui| {
            word_field(ui, salt, "on", "When it is on", &mut on, width);
            ui.add_space(WORD_GAP);
            word_field(ui, salt, "off", "When it is off", &mut off, width);
        });
    });
    let changed = (on.clone(), off.clone()) != before;
    if changed {
        set_words(form, &on, &off);
    }
    changed
}

/// One word of a switch: its label above a field on the sheet's ground.
fn word_field(
    ui: &mut Ui,
    salt: &'static str,
    which: &'static str,
    label: &str,
    text: &mut String,
    width: f32,
) {
    ui.vertical(|ui| {
        ui.label(
            egui::RichText::new(label)
                .font(fonts::text(14.0))
                .color(SOFT),
        );
        ui.add_space(4.0);
        let id = egui::Id::NULL.with((salt, "buttons-edit-word", which));
        let response = crate::look::field::field_on_sheet(ui, id, text, "", label, width);
        stop(ui, salt, response.id, response.rect);
        if text.chars().count() > WORD_CHARS {
            *text = text.chars().take(WORD_CHARS).collect();
        }
    });
}

#[cfg(test)]
#[path = "options_tests.rs"]
mod tests;
