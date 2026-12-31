//! The Connections section of the PC window (`docs/features/connections.md`): one list in
//! three groups (AI, Work, Your own). A row is a raised face with its picture, name, the line
//! that says what is inside and how it stands, its switch and a caret; a press opens it in
//! place, and the sunk part under it holds what the connection needs. One row is open at a
//! time. Everything is off until a switch is on. The words, rules and states that need no
//! drawing are in `words` and `rows`; the parts are `ai`, `scripts`, `github` and `calendar`,
//! the sign-in sheet is `sign_in`, and what they share is `column`. A row that cannot work yet
//! has a button with its next step in place of the switch: it opens a guide (`guide`, with
//! `discord`, `others` for OBS, `github`) or the one page of a missing program (`get`).

pub mod ai;
pub mod answer;
pub mod answer_opencode;
pub mod answering;
pub mod calendar;
pub mod column;
pub mod discord;
pub mod get;
pub mod github;
pub mod guide;
pub mod guide_art;
pub mod lists;
pub mod others;
pub mod rows;
pub mod scripts;
pub mod sign_in;
pub mod wanted;
pub mod words;

use deck_host::apps::AppLinks;
use deck_host::apps::discord::DiscordState;
use deck_host::apps::obs::ObsState;
use deck_host::asks::handle::AskHandle;
use deck_host::asks::opencode_switch::OpenCodeSwitch;
use deck_host::connections::handle::{ChatProgram, Handle, HandleError, Listed};
use deck_host::connections::{
    CALENDAR, CHAT_PROGRAMS, CHATS, CODEX, DISCORD, DOCKER, GITHUB, OBS, SCRIPTS, STEAM,
};
use deck_host::watchers::WatcherGuard;
use eframe::egui::{self, Align, CornerRadius, Id, Rect, Sense, Ui, UiBuilder, pos2, vec2};

use crate::look::colors::Tint;
use crate::look::colors::{self, PANEL, SOFT, TEXT, TRAY};
use crate::look::fonts;
use crate::look::key::{Button, Width};
use crate::look::{key, logos, switch};

use guide::{Progress, Which};

/// The raised face of a row: its colour at rest, when the mouse is over it, and its side.
const FACE: egui::Color32 = PANEL;
const FACE_HOVER: egui::Color32 = egui::Color32::from_rgb(0x22, 0x30, 0x4D);
const FACE_SIDE: egui::Color32 = egui::Color32::from_rgb(0x1A, 0x24, 0x38);
const ROW_CORNER: u8 = 14;
const GROUP_GAP: f32 = 14.0;
/// The sunk part hangs 2 px under the row's side.
const BODY_GAP: f32 = rows::ROW_SIDE + 2.0;
/// How long the frame of "Can answer" stays when a device asked for it.
const FRAME_FOR: f64 = 6.0;
const ROW_GAP: f32 = 8.0;
const TRAY_SIDE: f32 = 44.0;
const CARET_SIDE: f32 = 20.0;
/// The switch's place: 58 wide, 14 from the caret, which is 14 from the edge of the row.
const SWITCH_SPACE: f32 = 106.0;
/// The button of a row that cannot work yet, at least this wide.
const NEXT_WIDTH: f32 = 128.0;

/// Where "Devices" in a column takes the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Go {
    Devices,
    /// "New button", with this typed in its search.
    MakeButton(&'static str),
}

/// A frame around "Can answer" that a device asked for: its device (None for the first one without
/// the right) and the time of the window's clock when it goes.
#[derive(Debug, Clone, PartialEq)]
pub struct Framed {
    pub device: Option<String>,
    pub until: f64,
}

/// What the section keeps between frames.
#[derive(Default)]
pub struct ConnectionsView {
    /// The row that is open, by its connection id (an AI program's name, GitHub, calendar or
    /// your own scripts). None until someone opens one.
    pub open: Option<&'static str>,
    /// The line under the open part: why a change could not be made, or what a try said.
    pub note: Option<String>,
    /// The frame of "Can answer" that a device asked for, until when it stays.
    pub framed: Option<Framed>,
    /// The row that was open at the last frame: a note is said under the row it came from, so it
    /// goes when another row opens.
    pub open_before: Option<&'static str>,
    /// The row opened by the last press, until its part has been brought into view.
    pub just_opened: Option<&'static str>,
    /// The sign-in sheet is open.
    pub sign_in_open: bool,
    /// The project being typed for "Add a project"; None when the field is closed.
    pub adding: Option<String>,
    /// The field for a project takes the keyboard on the frame it opens.
    pub add_focus: bool,
    /// When "Copy" was pressed last, in seconds of the window's clock.
    pub copied: Option<f64>,
    /// The question before a device may answer is open (its device is `right_for`).
    pub asking: Option<answer::Asking>,
    /// The device whose "Can answer" the question is about.
    pub right_for: Option<String>,
    /// OpenCode's answer row as the window holds it.
    pub opencode: answer_opencode::OpenCodeRow,
    /// The threads of OpenCode's row: a look for its command and a write of its switch.
    pub opencode_threads: answer::OpenCodeThreads,
    /// The calendar's secret address as it is typed; Connect empties it. It is never shown
    /// (the field hides it), logged or copied.
    pub calendar_address: String,
    /// Whether the address field shows what is typed.
    pub calendar_shown: bool,
    /// What a device asked for when it opened this place on the PC; None when nobody asked.
    pub wanted: Option<wanted::Wanted>,
    /// OBS' port as it is typed; empty keeps the port OBS has.
    pub obs_port: String,
    /// OBS' password as it is typed; it leaves the window at once when it is saved.
    pub obs_password: String,
    /// Whether the saved password is being changed (its field is shown instead of "Saved").
    pub obs_changing: bool,
    /// Whether OBS' saved port has been put in its field, once, when the row was first drawn.
    pub obs_port_loaded: bool,
    /// Whether OBS' port field is shown.
    pub obs_port_open: bool,
    /// The guide or one-page sheet that is open.
    pub guide: Option<Which>,
    /// Where each guide stands, kept while it is closed.
    pub discord_guide: Progress,
    pub obs_guide: Progress,
    pub github_guide: Progress,
    /// A one-page sheet has just opened: its button takes the keyboard.
    pub get_focus: bool,
    /// "I have it now" was pressed.
    pub get_looking: bool,
    /// Discord's Client ID as it is typed (or read from the kept one once).
    pub discord_client_id: String,
    /// Discord's Client Secret as it is typed; Connect empties it at once.
    pub discord_secret: String,
    /// Whether the secret field shows what is typed.
    pub discord_secret_shown: bool,
    /// Whether a kept secret is being replaced (its field is shown instead of "Saved").
    pub discord_changing: bool,
    /// Whether the kept Client ID has been read into its field.
    pub discord_prefilled: bool,
    /// Holds the links of OBS, Docker, Steam and Discord from frame to frame; let go when the section is not shown.
    pub watch: Vec<WatcherGuard>,
}

impl ConnectionsView {
    /// Opens a guide or a one-page sheet at the step where it was left.
    pub fn open_guide(&mut self, which: Which) {
        self.guide = Some(which);
        self.note = None;
        self.get_looking = false;
        match which {
            Which::Discord => self.discord_guide.focus = true,
            Which::Obs => self.obs_guide.focus = true,
            Which::GitHub => self.github_guide.focus = true,
            Which::Get(_) => self.get_focus = true,
        }
    }

    /// What a press on a guide's last sheet does: it starts the guide anew, and goes where the
    /// press says. "Choose who sees it" opens `row`, or Devices where a connection has no list.
    fn end(&mut self, end: guide::End, row: Option<&'static str>) -> Option<Go> {
        let which = self.guide?;
        let go = match end {
            guide::End::Stay => return None,
            guide::End::Close => None,
            guide::End::Make => Some(Go::MakeButton(match which {
                Which::Obs => "OBS",
                _ => "Discord",
            })),
            guide::End::Who => match row {
                Some(row) => {
                    self.open = Some(row);
                    self.just_opened = Some(row);
                    None
                }
                None => Some(Go::Devices),
            },
        };
        match which {
            Which::Discord => self.discord_guide = Progress::default(),
            Which::Obs => self.obs_guide = Progress::default(),
            _ => {}
        }
        self.guide = None;
        go
    }

    /// Keeps the outcome of a change: a failed one is said under the open part, a good one clears it.
    pub fn tell(&mut self, result: Result<(), HandleError>) {
        self.note = result
            .err()
            .map(|error| words::change_error(&error).to_string());
    }
}

/// The rows of the list: group, id, name, picture and colour. An AI program's id is its name.
pub(crate) const LIST: [(&str, &str, &str, &str, Tint); 11] = [
    (
        "AI",
        "Claude Code",
        "Claude Code",
        "asterisk",
        colors::CORAL,
    ),
    ("AI", "Codex", "Codex", "brain", colors::GREEN),
    ("AI", "OpenCode", "OpenCode", "code", colors::CYAN_TINT),
    ("AI", "Antigravity", "Antigravity", "planet", colors::VIOLET),
    ("Work", GITHUB, "GitHub", "github-logo", colors::SLATE),
    (
        "Work",
        CALENDAR,
        "Google Calendar",
        "calendar-blank",
        colors::GREEN,
    ),
    ("Work", DOCKER, "Docker", "cube", colors::BLUE),
    ("Play", OBS, "OBS", "broadcast", colors::SLATE),
    ("Play", STEAM, "Steam", "steam-logo", colors::CYAN_TINT),
    ("Play", DISCORD, "Discord", "discord-logo", colors::VIOLET),
    (
        "Your own",
        SCRIPTS,
        "Your own scripts",
        "terminal-window",
        colors::BLUE,
    ),
];

/// The connection a row's contents read: every AI program reads the AI chats.
fn connection_of(row: &str) -> &str {
    if CHAT_PROGRAMS.contains(&row) {
        CHATS
    } else {
        row
    }
}

/// Draws the list with its open row. Returns where the window must go next, if anywhere.
#[allow(clippy::too_many_arguments)]
pub fn show(
    ui: &mut Ui,
    ctx: &egui::Context,
    area: Rect,
    handle: &Handle,
    asks: Option<&AskHandle>,
    opencode: Option<&OpenCodeSwitch>,
    apps: Option<&AppLinks>,
    view: &mut ConnectionsView,
) -> Option<Go> {
    if !rows::note_stays(view.open_before, view.open) {
        view.note = None;
    }
    view.open_before = view.open;
    if let Some(switch) = opencode {
        answer::poll_threads(ctx, switch, view);
    }
    // A device's wish opens its program's row, once, and frames its "Can answer".
    if let Some(wanted) = view.wanted.take() {
        if CHAT_PROGRAMS.contains(&wanted.program) {
            view.open = Some(wanted.program);
            view.just_opened = Some(wanted.program);
        }
        let now = ctx.input(|i| i.time);
        view.framed = Some(Framed {
            device: wanted.device,
            until: now + FRAME_FOR,
        });
    }
    if let Some(framed) = view.framed.clone() {
        let now = ctx.input(|i| i.time);
        if now >= framed.until {
            view.framed = None;
        } else {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(framed.until - now));
        }
    }
    answer::question(ctx, handle, asks, opencode, view);
    let listed = handle.list();
    let programs = handle.programs();
    // The new guards are taken before the old ones go: the count never drops between frames.
    let guided = view.guide.map(|which| match which {
        Which::Discord => DISCORD,
        Which::Obs => OBS,
        Which::GitHub => GITHUB,
        Which::Get(lacks) => get::row(lacks),
    });
    view.watch = others::watching(apps, &listed, &[view.open, guided]);
    // While this section is open, GitHub's sign-in is checked alone (at most every 30 seconds).
    handle.check_sign_in();
    let rect = ui.available_rect_before_wrap();
    sign_in::show(ctx, handle, view, rect);
    // The sheet is drawn before the list: a press that opens it is not also a press beside it.
    let sheet_was_open = view.guide.is_some();
    let mut go = match view.guide {
        None => None,
        Some(Which::Discord) => {
            discord::guide(ctx, area, &|| handle.set_on(DISCORD, true), apps, view)
        }
        Some(Which::Obs) => others::guide(ctx, area, &|| handle.set_on(OBS, true), apps, view),
        Some(Which::GitHub) => {
            github::guide(ctx, area, handle, view);
            None
        }
        Some(Which::Get(lacks)) => {
            get::show(ctx, area, handle, apps, lacks, view);
            None
        }
    };
    if sheet_was_open {
        // What a sheet waits for comes from other programs: look again every second.
        ctx.request_repaint_after(std::time::Duration::from_secs(1));
    }
    // Escape closes the open row, unless a sheet or a question is over the list.
    if view.open.is_some()
        && !view.sign_in_open
        && !sheet_was_open
        && view.asking.is_none()
        && ctx.input(|i| i.key_pressed(egui::Key::Escape))
    {
        view.open = None;
    }
    ui.allocate_rect(rect, Sense::hover());
    let width = rows::list_width(rect.width());
    let list_rect = Rect::from_min_size(rect.min, vec2(width, rect.height()));
    let mut left = ui.new_child(
        UiBuilder::new()
            .id_salt("connections-list")
            .max_rect(list_rect),
    );
    scroll("connections-list-scroll", &mut left, |ui| {
        ui.set_width(width);
        let asked = list(
            ctx, ui, handle, asks, opencode, apps, &listed, &programs, view,
        );
        go = go.take().or(asked);
    });
    go
}

/// The list: a group heading, then one row for each connection, with the open part under its row.
#[allow(clippy::too_many_arguments)]
fn list(
    ctx: &egui::Context,
    ui: &mut Ui,
    handle: &Handle,
    asks: Option<&AskHandle>,
    opencode: Option<&OpenCodeSwitch>,
    apps: Option<&AppLinks>,
    listed: &[Listed],
    programs: &[ChatProgram],
    view: &mut ConnectionsView,
) -> Option<Go> {
    // The rows and the headings keep their own gaps: no spacing of the layout is added.
    ui.spacing_mut().item_spacing.y = 0.0;
    let mut group = "";
    let mut ids = Vec::new();
    let codex = handle.codex();
    let mut go = None;
    let now_ms = now_ms();
    for (name_group, id, name, picture, tint) in LIST {
        if name_group != group {
            group = name_group;
            ui.add_space(GROUP_GAP);
            let (area, _) =
                ui.allocate_exact_size(vec2(ui.available_width(), 17.0), Sense::hover());
            ui.add_space(ROW_GAP);
            ui.painter().text(
                pos2(area.left() + 2.0, area.center().y),
                egui::Align2::LEFT_CENTER,
                name_group,
                fonts::medium(14.0),
                SOFT,
            );
        }
        let mut found = None;
        let (pickable, on, switchable, line) = if let Some(program) =
            programs.iter().find(|p| p.name == id)
        {
            found = program.found;
            let state = answer::program_state(program.name, asks, opencode, codex.as_deref(), view);
            let answering = if state == Some(Some(true)) {
                answering(asks)
            } else {
                rows::Answering::Nobody
            };
            let line = rows::ai_line(
                program.name,
                program.on,
                program.found,
                &answering,
                state == Some(None),
                seeing_of(listed),
            );
            let line = match codex.as_deref() {
                Some(codex) if program.name == CODEX && program.on && !codex.heard() => {
                    rows::CODEX_TRUST_LINE.to_string()
                }
                _ => line,
            };
            (
                program.found != Some(false),
                program.on,
                program.found != Some(false),
                line,
            )
        } else {
            let Some(item) = listed.iter().find(|item| item.id == id) else {
                continue;
            };
            let status = handle.github_status();
            let (line, pickable, switchable) = match id {
                GITHUB => (rows::github_line(item.on, &status), true, true),
                CALENDAR => {
                    let has = handle.calendar_has_address();
                    (
                        rows::calendar_line(
                            has,
                            item.on,
                            item.lead,
                            handle.calendar_next().len(),
                            &handle.calendar_sentence(),
                        ),
                        true,
                        has,
                    )
                }
                DOCKER | OBS | STEAM => (others::line(id, item.on, apps), true, true),
                DISCORD => (discord::row_line(apps, view.discord_guide.at), true, true),
                _ => {
                    let last = handle
                        .recent()
                        .last()
                        .map(|(at, _)| words::ago(now_ms, *at));
                    (rows::scripts_line(item.on, last.as_deref()), true, true)
                }
            };
            (pickable, item.on, switchable, line)
        };
        let problem = others::problem_of(id, apps);
        let github = handle.github_status();
        let next = rows::next_step(
            id,
            &line,
            &rows::Known {
                on,
                found,
                problem: problem.as_deref(),
                github: &github,
                has_address: id != CALENDAR || handle.calendar_has_address(),
                obs_saved: id != OBS || others::password_stored(apps),
                obs_wrong: id == OBS
                    && apps.and_then(AppLinks::obs_state) == Some(ObsState::WrongPassword),
                discord_linked: apps.is_some_and(AppLinks::discord_linked),
                discord_started: discord::GUIDE.number(view.discord_guide.at).is_some()
                    || apps.and_then(AppLinks::discord_state).is_some_and(|state| {
                        !matches!(state, DiscordState::Off | DiscordState::NotConnected)
                    }),
            },
        );
        let row = Row {
            id,
            name,
            picture,
            tint,
            line: next.as_ref().map_or(line, |next| next.line.clone()),
            on,
            pickable,
            switchable,
            next,
        };
        let (pick, opened) = row_of(
            ctx, ui, handle, asks, opencode, apps, listed, programs, &row, view,
        );
        ids.push(pick);
        if opened.is_some() {
            go = opened;
        }
        ui.add_space(ROW_GAP);
    }
    key::answers(ui, &ids, None);
    go
}

/// One row of the list and its open part.
struct Row {
    id: &'static str,
    name: &'static str,
    picture: &'static str,
    tint: Tint,
    line: String,
    on: bool,
    /// Whether the row can be opened: an AI program not on this PC cannot, and has no switch.
    pickable: bool,
    /// Whether its switch can be used now: a calendar with no address cannot.
    switchable: bool,
    /// The button in place of the switch, when the row cannot work yet.
    next: Option<rows::Next>,
}

/// Draws one row: the raised face and what is on it, then its open part when it is open.
/// Returns the id of the button that opens it, and where the window goes next when its part
/// asks for it.
#[allow(clippy::too_many_arguments)]
fn row_of(
    ctx: &egui::Context,
    ui: &mut Ui,
    handle: &Handle,
    asks: Option<&AskHandle>,
    opencode: Option<&OpenCodeSwitch>,
    apps: Option<&AppLinks>,
    listed: &[Listed],
    programs: &[ChatProgram],
    row: &Row,
    view: &mut ConnectionsView,
) -> (Id, Option<Go>) {
    let width = ui.available_width();
    let pick_id = Id::NULL.with(("connections-row", row.id));
    let (outer, _) = ui.allocate_exact_size(vec2(width, rows::ROW_HEIGHT), Sense::hover());
    let open = view.open == Some(row.id);
    // The face: the whole row, the caret included, opens it. The switch is drawn after it and
    // takes its own clicks: a click on the switch only switches, it never opens or closes the row.
    let face_pick = Rect::from_min_max(
        outer.min,
        pos2(outer.right(), outer.top() + rows::ROW_HEIGHT),
    );
    let response = ui.interact(face_pick, pick_id, Sense::click());
    // A program that is not on this PC has no open part: its row opens its page instead.
    let live = row.pickable || row.next.is_some();
    let (acted, _) = key::press(ui, pick_id, live, &response);
    let pressed = response.is_pointer_button_down_on() && live;
    let shift = if pressed { 2.0 } else { 0.0 };
    let top = outer.top() + shift;
    let face = Rect::from_min_size(pos2(outer.left(), top), vec2(width, rows::ROW_HEIGHT));
    // The side shows under the face, in the 4 px the row's box does not take.
    let side = Rect::from_min_max(
        pos2(outer.left(), top),
        pos2(
            outer.right(),
            outer.top() + rows::ROW_HEIGHT + rows::ROW_SIDE,
        ),
    );
    let fill = if response.hovered() { FACE_HOVER } else { FACE };
    ui.painter()
        .rect_filled(side, CornerRadius::same(ROW_CORNER), FACE_SIDE);
    ui.painter()
        .rect_filled(face, CornerRadius::same(ROW_CORNER), fill);
    // a light edge along the top of the raised face
    ui.painter().line_segment(
        [
            pos2(face.left() + 12.0, face.top() + 0.75),
            pos2(face.right() - 12.0, face.top() + 0.75),
        ],
        egui::Stroke::new(1.5, crate::look::colors::white_at(14.0)),
    );
    let mut followed = false;
    if (acted || response.clicked())
        && !row.pickable
        && let Some(next) = &row.next
    {
        followed = true;
        follow(ctx, handle, row.id, next.press, view);
    }
    if (acted || response.clicked()) && row.pickable {
        let before = view.open;
        view.open = rows::toggled(view.open, row.id);
        if view.open == Some(row.id) && before != Some(row.id) {
            view.just_opened = Some(row.id);
        }
    }
    if response.has_focus() && key::keyboard_in_use(ui) {
        key::outline(ui.painter(), face, f32::from(ROW_CORNER));
    }
    let state = if open { "expanded" } else { "collapsed" };
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::Role::Button,
            true,
            format!("{}, {}, {}", row.name, row.line, state),
        )
    });
    // the picture on its tray, the name and the line
    let tray = Rect::from_min_size(
        pos2(face.left() + 10.0, face.center().y - TRAY_SIDE / 2.0),
        vec2(TRAY_SIDE, TRAY_SIDE),
    );
    ui.painter().rect_filled(tray, CornerRadius::same(14), TRAY);
    let stand_in = Rect::from_center_size(tray.center(), vec2(22.0, 22.0));
    if !logos::draw(ui.painter(), stand_in, row.name, false) {
        key::picture(
            ui.painter(),
            tray.center(),
            row.picture,
            22.0,
            row.tint.bright,
        );
    }
    // Before the caret: the switch, or the button of the next step.
    let track_right = face.right() - 14.0 - CARET_SIDE - 14.0;
    let button = row.next.as_ref().map(|next| {
        let wide = ui
            .painter()
            .layout_no_wrap(next.key.to_string(), fonts::medium(15.0), TEXT)
            .size()
            .x;
        let wide = (wide + 32.0).max(NEXT_WIDTH);
        let at = Rect::from_min_size(
            pos2(track_right - wide, face.center().y - 24.0),
            vec2(wide, 48.0),
        );
        (next, at)
    });
    let text_left = tray.right() + 14.0;
    let text_right = button
        .as_ref()
        .map_or(face.right() - SWITCH_SPACE - 4.0, |(_, at)| {
            at.left() - 12.0
        });
    let text_width = (text_right - text_left).max(0.0);
    let name = key::cut_galley(
        ui.painter(),
        row.name,
        fonts::medium(16.0),
        TEXT,
        text_width,
    );
    let line_colour = if row.next.is_some() {
        colors::WARN_FILL
    } else {
        SOFT
    };
    let line_font = fonts::text(column::HELP_SIZE);
    let line_galley = key::cut_galley(ui.painter(), &row.line, line_font, line_colour, text_width);
    ui.painter()
        .galley(pos2(text_left, face.center().y - 20.0), name, TEXT);
    ui.painter()
        .galley(pos2(text_left, face.center().y + 1.0), line_galley, SOFT);
    if let Some((next, at)) = button {
        let button = Button {
            lit: next.lit,
            tint: if next.lit {
                colors::BLUE
            } else {
                colors::SLATE
            },
            width: Width::Exact(at.width(), 44.0),
            ..Button::new(Id::NULL.with(("connections-next", row.id)), next.key)
        };
        let mut place = ui.new_child(UiBuilder::new().max_rect(at));
        if key::button(&mut place, &button).acted && !followed {
            follow(ctx, handle, row.id, next.press, view);
        }
    } else if row.pickable {
        let mut on = row.on;
        let spot = Rect::from_center_size(
            pos2(track_right - switch::TRACK.x / 2.0, face.center().y),
            switch::TRACK + vec2(12.0, 12.0),
        );
        let mut at = ui.new_child(UiBuilder::new().max_rect(spot));
        let switch_id = Id::NULL.with(("connections-switch", row.id));
        if switch::switch(&mut at, switch_id, row.name, &mut on, row.switchable) {
            let result = if CHAT_PROGRAMS.contains(&row.id) {
                handle.set_program(row.id, on)
            } else {
                handle.set_on(row.id, on)
            };
            // A switch that failed opens its row, so that the reason is seen where it is.
            if result.is_err() {
                view.open = Some(row.id);
                view.open_before = view.open;
                view.just_opened = Some(row.id);
            }
            if result.is_ok() && CHAT_PROGRAMS.contains(&row.id) {
                answer::follow_all(ctx, handle, asks, opencode, view);
            }
            view.tell(result);
        }
    }
    if live {
        caret(
            ui.painter(),
            pos2(face.right() - 14.0 - CARET_SIDE / 2.0, face.center().y),
            open,
        );
    }
    let mut go = None;
    if open && row.pickable {
        ui.add_space(BODY_GAP);
        let top = ui.cursor().top();
        // The ground is painted after the parts, so that its size is the parts' size; the parts
        // are clipped to the row's width, so that a part wider than the row cannot widen the card.
        let ground = ui.painter().add(egui::Shape::Noop);
        let clip = body_clip(outer, top, ui.clip_rect());
        let mut body = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_max(
            pos2(outer.left() + 18.0, top + 16.0),
            pos2(outer.right() - 18.0, top + 10_000.0),
        )));
        body.set_clip_rect(clip);
        // The parts inside keep the spacing of the rest of the window.
        body.spacing_mut().item_spacing = vec2(8.0, 3.0);
        go = body_of(
            ctx, &mut body, handle, asks, opencode, apps, listed, programs, row.id, view,
        );
        let used = body.min_rect();
        let card = Rect::from_min_max(
            pos2(outer.left(), top),
            pos2(outer.right(), used.bottom() + 18.0),
        );
        ui.allocate_rect(card, Sense::hover());
        ui.painter().set(
            ground,
            egui::Shape::rect_filled(card, CornerRadius::same(ROW_CORNER), TRAY),
        );
        if view.just_opened == Some(row.id) {
            view.just_opened = None;
            let view_h = ui.clip_rect().height();
            let align = if rows::head_first(card.height(), view_h) {
                Some(Align::TOP)
            } else {
                None
            };
            ui.scroll_to_rect(card, align);
        }
    }
    (pick_id, go)
}

/// What the button of a row that cannot work yet does.
fn follow(
    ctx: &egui::Context,
    handle: &Handle,
    row: &'static str,
    press: rows::Press,
    view: &mut ConnectionsView,
) {
    match press {
        rows::Press::Sheet(which) => view.open_guide(which),
        rows::Press::SignIn => match handle.github_sign_in() {
            Ok(()) => view.sign_in_open = true,
            Err(line) => {
                view.open = Some(row);
                view.open_before = view.open;
                view.note = Some(line.to_string());
            }
        },
        rows::Press::Open => {
            view.open = Some(row);
            view.just_opened = Some(row);
        }
    }
    ctx.request_repaint();
}

/// The clip of an open part: its row's width, from its top down, and never outside the place the
/// row is drawn in (the list's scroll area), so that a part scrolled up does not paint over the
/// heading above the list nor take a press meant for it.
fn body_clip(row: Rect, top: f32, place: Rect) -> Rect {
    Rect::from_min_max(pos2(row.left(), top), pos2(row.right(), top + 10_000.0)).intersect(place)
}

/// The thin caret of a row: a chevron pointing down, or up when the row is open.
fn caret(painter: &egui::Painter, centre: egui::Pos2, open: bool) {
    let dy = if open { -1.0 } else { 1.0 };
    let stroke = egui::Stroke::new(2.0, SOFT);
    let at = |x: f32, y: f32| pos2(centre.x + x, centre.y + dy * y);
    painter.line_segment([at(-7.0, -3.0), at(0.0, 4.0)], stroke);
    painter.line_segment([at(0.0, 4.0), at(7.0, -3.0)], stroke);
}

/// The open part of a connection: its contents as the connection has them.
#[allow(clippy::too_many_arguments)]
fn body_of(
    ctx: &egui::Context,
    ui: &mut Ui,
    handle: &Handle,
    asks: Option<&AskHandle>,
    opencode: Option<&OpenCodeSwitch>,
    apps: Option<&AppLinks>,
    listed: &[Listed],
    programs: &[ChatProgram],
    id: &str,
    view: &mut ConnectionsView,
) -> Option<Go> {
    let item = listed.iter().find(|item| item.id == connection_of(id))?;
    match id {
        GITHUB => github::show(ui, handle, item, view),
        CALENDAR => calendar::show(ui, handle, item, view),
        SCRIPTS => scripts::show(ui, ctx, handle, item, view),
        OBS | DOCKER | STEAM => {
            others::show(ui, apps, id, view);
            None
        }
        DISCORD => discord::show(ui, handle, apps, item, view),
        program => {
            let program = programs.iter().find(|p| p.name == program)?;
            ai::show(ui, ctx, handle, asks, opencode, item, program, view)
        }
    }
}

/// Who can answer the AI chats now: the devices whose "Can answer" is on, named as Devices names
/// them, by their count and name.
fn answering(asks: Option<&AskHandle>) -> rows::Answering {
    let devices: Vec<(String, bool)> = asks
        .map(|asks| {
            asks.devices()
                .into_iter()
                .map(|d| (d.name, d.answers))
                .collect()
        })
        .unwrap_or_default();
    let refs: Vec<(&str, bool)> = devices
        .iter()
        .map(|(name, answers)| (name.as_str(), *answers))
        .collect();
    let names = words::answering_labels(&refs);
    match names.as_slice() {
        [] => rows::Answering::Nobody,
        [one] => rows::Answering::One(one.clone()),
        many => rows::Answering::Many(many.len()),
    }
}

/// Which devices see the AI chats now, from the devices of the chats connection.
fn seeing_of(listed: &[Listed]) -> rows::Seeing {
    let devices = listed
        .iter()
        .find(|item| item.id == CHATS)
        .map(|item| item.devices.as_slice())
        .unwrap_or(&[]);
    if devices.is_empty() {
        rows::Seeing::NoDevice
    } else if devices.iter().any(|device| device.shown) {
        rows::Seeing::SomeSee
    } else {
        rows::Seeing::NoneSees
    }
}

/// The time now in milliseconds since the Unix epoch, as the alerts keep theirs.
fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// A scroll area that fills `ui`, with the scroll bar shown when it is needed.
fn scroll<R>(id: &'static str, ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    egui::ScrollArea::vertical()
        .id_salt(id)
        .auto_shrink([false, false])
        .scroll_bar_visibility(
            egui::containers::scroll_area::ScrollBarVisibility::VisibleWhenNeeded,
        )
        .show(ui, add)
        .inner
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_open_part_is_clipped_inside_the_list_it_scrolls_in() {
        let list = Rect::from_min_max(pos2(0.0, 100.0), pos2(300.0, 400.0));
        let row = Rect::from_min_max(pos2(10.0, 0.0), pos2(310.0, 80.0));
        // Scrolled up: the part starts above the list, and must not paint over the heading.
        let clip = body_clip(row, 50.0, list);
        assert_eq!(clip.top(), 100.0);
        assert_eq!(clip.bottom(), 400.0);
        assert_eq!(clip.left(), 10.0);
        assert_eq!(clip.right(), 300.0);
        assert!(list.contains_rect(clip));
    }

    #[test]
    fn the_list_has_each_ai_program_then_work_play_and_your_scripts_in_groups() {
        let ids: Vec<&str> = LIST.iter().map(|(_, id, _, _, _)| *id).collect();
        assert_eq!(
            ids,
            [
                "Claude Code",
                "Codex",
                "OpenCode",
                "Antigravity",
                GITHUB,
                CALENDAR,
                DOCKER,
                OBS,
                STEAM,
                DISCORD,
                SCRIPTS
            ]
        );
        for (_, _, _, picture, _) in LIST {
            assert!(!picture.is_empty());
        }
    }

    #[test]
    fn every_ai_program_reads_the_ai_chats_and_the_others_their_own() {
        assert_eq!(connection_of("OpenCode"), CHATS);
        assert_eq!(connection_of(GITHUB), GITHUB);
        assert_eq!(connection_of(SCRIPTS), SCRIPTS);
    }

    #[test]
    fn a_failed_change_is_said_under_the_open_part_and_a_good_one_clears_it() {
        let mut view = ConnectionsView::default();
        view.tell(Err(HandleError::Save));
        assert_eq!(view.note.as_deref(), Some("Couldn't save the change."));
        view.tell(Ok(()));
        assert_eq!(view.note, None);
    }

    #[test]
    fn no_ai_program_says_experimental_and_discord_does() {
        let none = rows::Answering::Nobody;
        for name in ["Claude Code", "Codex", "OpenCode", "Antigravity"] {
            for on in [false, true] {
                let line = rows::ai_line(name, on, Some(true), &none, false, rows::Seeing::SomeSee);
                assert!(!line.contains("Experimental"), "{name}: {line}");
            }
        }
        assert!(discord::row_line(None, 0).starts_with("Experimental."));
    }

    #[test]
    fn no_row_is_open_at_the_start() {
        assert_eq!(ConnectionsView::default().open, None);
    }
}
