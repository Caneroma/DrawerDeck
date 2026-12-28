//! Discord's row in the Connections list (`docs/features/discord.md`): its line, and the open
//! part. Not signed in: an app of its own first, in four steps, one open at a time; then the
//! two codes and Connect. Signed in: what Discord's list of devices may see and do, "Show what
//! was written" (off at first), and Disconnect. The codes are typed here only: the secret leaves
//! the window's memory when Connect is pressed, and once kept it is never shown again.

use std::sync::Arc;

use deck_host::apps::AppLinks;
use deck_host::apps::discord::sign_in::{REDIRECT, valid_client_id, valid_secret};
use deck_host::apps::discord::{self, DiscordLink, DiscordState};
use deck_host::connections::handle::{Handle, HandleError, Listed};
use deck_host::connections::{CALENDAR, DISCORD, GITHUB};
use eframe::egui::{self, Align, Align2, Id, Rect, Sense, Ui, pos2, vec2};

use super::sign_in::open_address;
use super::{ConnectionsView, Go, column, rows, words};
use crate::look::colors::{self, SOFT, TEXT};
use crate::look::field;
use crate::look::fonts;
use crate::look::key::{self, Button, Width};

const INTRO: &str =
    "Discord asks everyone to make a small app of their own first. It takes about 5 minutes, once.";
const STEPS: [&str; 4] = [
    "Make your app",
    "Allow this PC",
    "Copy two codes",
    "Connect",
];
const MAKE_APP: &str = "This app is only a name at Discord, so that DrawerDeck may talk to it. You do not program anything.";
const NEW_APP: &str = "https://discord.com/developers/applications?new_application=true";
const DEVELOPERS: &str = "https://discord.com/developers/applications";
const PAGE_OPEN: &str = "Discord's page is open in your browser. Come back here for the next step.";
const ADDRESS_MEANS: &str = "This address means: only this PC.";
const CODES_MEAN: &str =
    "They are like a user name and a password for your app: Client ID and Client Secret.";
const DISCORD_OPEN: &str = "Discord must be open on this PC.";
const ID_LETTERS: &str = "That is not a Client ID: it has only digits.";
const ID_LENGTH: &str = "A Client ID has about 19 digits.";
const SECRET_IS_ID: &str = "That looks like the Client ID. It goes in the field above.";
const SECRET_ONCE: &str = "Discord shows the secret only once. If you lose it, press Reset Secret again. It is not the Public Key and not the Bot Token.";
const BROWSER_FAILED: &str = "The browser did not open. Open Discord's developer page by hand.";
const SAVED: &str = "Saved. It is never shown again.";
const SAID_NO_TRY: &str = "Discord said no. Press Try again, then Authorize in Discord.";
const NOT_OWNER: &str = "Discord lets only the owner of the app in.";
const SAME_ACCOUNT: &str = "Use the same account in your browser and in the Discord app.";
const LEAVE_TEAM: &str = "When you make it, leave Team on Personal.";
const BOTH_STAY: &str = "Both codes stay on this PC.";
const WAITING: &str = "Press Authorize in Discord ...";
const NOT_CONNECTED: &str = "Not connected";
const CONNECTED: &str = "Connected";
const CONNECTED_OFF: &str = "Connected, alerts off";
const CLOSED: &str = "Discord is closed";
const LOOKING: &str = "Looking for Discord";
const TEST_CONNECTS_NOTHING: &str = "This test window connects to nothing.";
const TEST_SAVES_NOTHING: &str = "This test window saves nothing.";
const SAVE_FAILED: &str = "The setting could not be saved.";

/// The line under Discord's name. Signed in but switched off says so; a failed sign-in says why.
pub fn line(state: Option<DiscordState>, linked: bool) -> String {
    let words = match state.unwrap_or(DiscordState::NotConnected) {
        DiscordState::Off if linked => CONNECTED_OFF,
        DiscordState::Off | DiscordState::NotConnected => NOT_CONNECTED,
        DiscordState::Asking => WAITING,
        DiscordState::Closed => CLOSED,
        DiscordState::LookingForIt => LOOKING,
        DiscordState::Refused => "This Discord lets nobody in",
        DiscordState::SaidNo | DiscordState::NotOwner => "Discord said no",
        DiscordState::WrongSecret => "The Client Secret is wrong",
        DiscordState::NoInternet => "Discord's page did not answer",
        DiscordState::Connected => CONNECTED,
    };
    words.to_string()
}

/// The line under the name as the list draws it. Discord is still an experiment here: off it
/// says what a setup needs, and on without one it says to follow the steps.
pub fn row_line(on: bool, apps: Option<&AppLinks>) -> String {
    let state = apps.and_then(AppLinks::discord_state);
    let linked = apps.is_some_and(AppLinks::discord_linked);
    if !linked && !on {
        return "Experimental. Needs a setup of 5 minutes, once".to_string();
    }
    if !linked
        && matches!(
            state,
            None | Some(DiscordState::Off | DiscordState::NotConnected)
        )
    {
        return "Not connected. Follow the four steps below".to_string();
    }
    rows::experimental(&line(state, linked))
}

/// Connect is pressed only with a Client ID of 17 to 20 digits, and a secret: typed, or kept
/// and not being changed.
pub fn can_connect(client_id: &str, secret: &str, kept: bool) -> bool {
    valid_client_id(client_id.trim()) && (kept || valid_secret(secret.trim()))
}

/// The amber words under the Client ID: letters, or not 17 to 20 digits. Empty when right.
pub fn id_message(value: &str) -> &'static str {
    let value = value.trim();
    if value.is_empty() || valid_client_id(value) {
        ""
    } else if value.chars().any(|c| !c.is_ascii_digit()) {
        ID_LETTERS
    } else {
        ID_LENGTH
    }
}

/// The amber words under the Client Secret: a Client ID pasted here by mistake. The secret keeps
/// its rule (1 to 256 characters), so nothing else is said. Empty when nothing is said.
pub fn secret_message(value: &str) -> &'static str {
    let value = value.trim();
    if valid_client_id(value) {
        SECRET_IS_ID
    } else {
        ""
    }
}

/// Step 1 opens the new-app page, the other steps the app list. Opening a page moves on to
/// nothing: Next does that, and step 3 does it once both codes are right.
pub fn page_address(number: u8) -> &'static str {
    if number == 1 { NEW_APP } else { DEVELOPERS }
}

/// Next is the blue key while the step's last press can be made: the page opened (step 1) or
/// the address copied (step 2).
pub fn next_lit(view: &ConnectionsView, number: u8) -> bool {
    match number {
        1 => view.discord_page != 0,
        2 => view.discord_copied,
        _ => false,
    }
}

/// Step 3 is done, and step 4 opens, once both codes are right; a wrong code takes the check off.
pub fn after_codes(view: &mut ConnectionsView, both: bool) {
    if both && !view.discord_done[2] {
        view.discord_done[2] = true;
        view.discord_step = 4;
    } else if !both && view.discord_done[2] {
        view.discord_done[2] = false;
        if view.discord_step == 4 {
            view.discord_step = 3;
        }
    }
}

/// A switch turned on opens its row when the row has no setup yet (Discord, GitHub, Google
/// Calendar), so that the steps are seen. Other rows stay as they are.
pub fn opens_on_switch(id: &str, set_up: bool) -> bool {
    matches!(id, DISCORD | GITHUB | CALENDAR) && !set_up
}

/// The whole sentence of a sign-in that failed. Step 4 says it; the row's line is short.
fn failure(state: Option<DiscordState>) -> Option<&'static str> {
    Some(match state? {
        DiscordState::SaidNo => SAID_NO_TRY,
        DiscordState::NotOwner => NOT_OWNER,
        DiscordState::Refused => discord::REFUSED,
        DiscordState::WrongSecret => discord::WRONG_SECRET,
        DiscordState::NoInternet => discord::NO_INTERNET,
        DiscordState::Closed => discord::CLOSED,
        _ => return None,
    })
}

/// A sign-in that fails opens step 4, once: the other steps can still be opened after.
fn open_after_failure(view: &mut ConnectionsView, state: Option<DiscordState>) {
    let failed = failure(state).is_some();
    if failed && !view.discord_failed {
        view.discord_step = 4;
    }
    view.discord_failed = failed;
}

/// What Connect and Try again do: the connection is switched on first (while it is off the
/// state says Off, whatever Discord answers), then Discord is asked, with the kept secret when
/// the window has none. Returns what to say when it could not start.
fn start_sign_in(
    link: &DiscordLink,
    switch_on: impl FnOnce() -> Result<(), HandleError>,
    client_id: &str,
    secret: &str,
    kept: bool,
) -> Option<String> {
    if let Err(error) = switch_on() {
        return Some(words::change_error(&error).to_string());
    }
    let started = if kept {
        link.sign_in_again(client_id)
    } else {
        link.sign_in(client_id, secret)
    };
    started.err().map(str::to_string)
}

/// The open part of Discord's row.
pub fn show(
    ui: &mut Ui,
    handle: &Handle,
    apps: Option<&AppLinks>,
    listed: &Listed,
    view: &mut ConnectionsView,
) -> Option<Go> {
    let link = apps.and_then(AppLinks::discord);
    let linked = apps.is_some_and(AppLinks::discord_linked);
    let go = if linked {
        signed_in(ui, handle, link.as_ref(), listed, view)
    } else {
        let state = apps.and_then(AppLinks::discord_state);
        not_signed_in(ui, handle, link.as_ref(), state, view);
        None
    };
    if let Some(note) = view.note.clone() {
        ui.add_space(6.0);
        column::problem(ui, &note);
    }
    go
}

/// Not signed in: the intro, the four steps, one open at a time.
fn not_signed_in(
    ui: &mut Ui,
    handle: &Handle,
    link: Option<&Arc<DiscordLink>>,
    state: Option<DiscordState>,
    view: &mut ConnectionsView,
) {
    column::line(ui, INTRO, 15.0);
    if !view.discord_prefilled {
        view.discord_prefilled = true;
        if let Some(id) = link.and_then(|link| link.client_id()) {
            view.discord_client_id = id;
        }
    }
    open_after_failure(view, state);
    // Step 3 is done for as long as a secret is kept.
    let saved = link.is_some_and(|link| link.has_secret());
    let open = if view.discord_step == 0 {
        1
    } else {
        view.discord_step
    };
    for number in 1..=4u8 {
        if number > 1 {
            ui.add_space(HEAD_GAP);
        }
        let top = ui.cursor().top();
        if step_header(
            ui,
            number,
            view.discord_done[usize::from(number) - 1] || (number == 3 && saved),
            open == number,
        ) {
            view.discord_step = number;
        }
        if open == number {
            let body = ui
                .horizontal(|ui| {
                    ui.add_space(TEXT_INDENT);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        step_body(ui, handle, link, state, number, view);
                    })
                    .response
                    .rect
                })
                .inner;
            // A step that opens comes into view whole; if it does not fit, its title stays 60 px under the top.
            if view.discord_seen_step != number {
                view.discord_seen_step = number;
                let whole = Rect::from_min_max(pos2(body.left(), top - 60.0), body.right_bottom());
                if whole.height() <= ui.clip_rect().height() {
                    ui.scroll_to_rect(whole, None);
                } else {
                    let title = Rect::from_min_size(pos2(body.left(), top - 60.0), vec2(1.0, 1.0));
                    ui.scroll_to_rect(title, Some(Align::TOP));
                }
            }
        }
    }
}

/// One step's header: its number, or a check once done, and its words. Returns true when pressed.
fn step_header(ui: &mut Ui, number: u8, done: bool, open: bool) -> bool {
    let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::hover());
    let id = Id::NULL.with(("connections-discord-step", number));
    let response = ui.interact(area, id, Sense::click());
    let (acted, _) = key::press(ui, id, true, &response);
    let title = STEPS[usize::from(number) - 1];
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::Role::Button,
            true,
            format!(
                "Step {number}, {title}, {}",
                if open { "open" } else { "closed" }
            ),
        )
    });
    if response.has_focus() && key::keyboard_in_use(ui) {
        key::outline(ui.painter(), area, 12.0);
    }
    let painter = ui.painter();
    let mark = pos2(area.left() + 12.0, area.center().y);
    if done {
        key::picture(painter, mark, "check", 16.0, colors::GREEN.bright);
    } else {
        painter.text(
            mark,
            Align2::CENTER_CENTER,
            number.to_string(),
            fonts::medium(14.0),
            SOFT,
        );
    }
    let colour = if open { TEXT } else { SOFT };
    painter.text(
        pos2(area.left() + 36.0, area.center().y),
        Align2::LEFT_CENTER,
        title,
        fonts::medium(15.0),
        colour,
    );
    acted
}

/// Space: the words start under the step's title; the air between a step's parts.
const TEXT_INDENT: f32 = 36.0;
const FIRST_GAP: f32 = 8.0;
const LINE_GAP: f32 = 6.0;
const KEY_GAP: f32 = 6.0;
const HEAD_GAP: f32 = 16.0;

/// One lettered line of a step: its letter in a column of its own, then its words.
fn letter(ui: &mut Ui, mark: char, text: &str) {
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.add_sized(
            vec2(24.0, 20.0),
            egui::Label::new(
                egui::RichText::new(mark.to_string())
                    .font(fonts::text(14.0))
                    .color(SOFT),
            ),
        );
        ui.vertical(|ui| rich_line(ui, text, 14.0));
    });
    ui.add_space(LINE_GAP);
}

/// The parts of a line: the words between ** marks (true), the rest (false). Empty parts are left out.
fn parts(text: &str) -> Vec<(&str, bool)> {
    text.split("**")
        .enumerate()
        .filter(|(_, part)| !part.is_empty())
        .map(|(i, part)| (part, i % 2 == 1))
        .collect()
}

/// A line of Discord's page: its ** words in medium white, the rest soft; one wrapping text.
fn rich_line(ui: &mut Ui, text: &str, size: f32) {
    let mut job = egui::text::LayoutJob::default();
    for (part, bold) in parts(text) {
        let (font_id, color) = if bold {
            (fonts::medium(size), TEXT)
        } else {
            (fonts::text(size), SOFT)
        };
        job.append(
            part,
            0.0,
            egui::TextFormat {
                font_id,
                color,
                ..Default::default()
            },
        );
    }
    ui.add(egui::Label::new(job).wrap());
}

/// How long "Copied" stays after the address was copied, and how long it has still to stay.
const COPIED_FOR: f64 = 2.0;
fn copied_left(at: Option<f64>, now: f64) -> Option<f64> {
    at.map(|at| COPIED_FOR - (now - at))
        .filter(|left| *left > 0.0)
}

/// The amber words under a field: empty words show nothing.
fn amber(ui: &mut Ui, text: &str) {
    if !text.is_empty() {
        ui.add(
            egui::Label::new(
                egui::RichText::new(text)
                    .font(fonts::text(13.0))
                    .color(colors::AMBER.bright),
            )
            .wrap(),
        );
    }
}

/// A check inside the right end of a field, when its code is right.
fn check_in(ui: &Ui, field: Rect, right: bool) {
    if right {
        key::picture(
            ui.painter(),
            pos2(field.right() - 16.0, field.center().y),
            "check",
            16.0,
            colors::GREEN.bright,
        );
    }
}

/// "Page closed?" and the page again, for steps 2 to 4: the words centred with the key.
fn page_closed(ui: &mut Ui, view: &mut ConnectionsView, number: u8) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        ui.add(egui::Label::new(
            egui::RichText::new("Page closed?")
                .font(fonts::text(13.0))
                .color(SOFT),
        ));
        let again = Button {
            picture: Some("globe"),
            width: Width::Exact(220.0, 40.0),
            ..Button::new(
                Id::NULL.with("connections-discord-reopen"),
                "Open Discord's page",
            )
        };
        if key::button(ui, &again).acted {
            view.discord_page = number;
            if !open_address(page_address(number)) {
                view.note = Some(BROWSER_FAILED.to_string());
            }
        }
    });
}

/// The note under a step whose page was opened last.
fn page_note(ui: &mut Ui, view: &ConnectionsView, number: u8) {
    if view.discord_page == number {
        column::line(ui, PAGE_OPEN, 13.0);
    }
}

/// Next: marks the step done and opens the next one. `width` is its share of the row.
fn next_key(ui: &mut Ui, view: &mut ConnectionsView, number: u8, width: f32) {
    let lit = next_lit(view, number);
    let next = Button {
        lit,
        tint: if lit { colors::BLUE } else { colors::SLATE },
        width: Width::Exact(width, 44.0),
        ..Button::new(Id::NULL.with(("connections-discord-next", number)), "Next")
    };
    if key::button(ui, &next).acted {
        view.discord_done[usize::from(number) - 1] = true;
        view.discord_step = number + 1;
    }
}

/// The words and controls of an open step. Only Next and the codes move on.
fn step_body(
    ui: &mut Ui,
    handle: &Handle,
    link: Option<&Arc<DiscordLink>>,
    state: Option<DiscordState>,
    number: u8,
    view: &mut ConnectionsView,
) {
    match number {
        1 => {
            column::line(ui, MAKE_APP, 14.0);
            ui.add_space(FIRST_GAP);
            letter(
                ui,
                'a',
                "**Sign in** with the same account as in the Discord app on this PC.",
            );
            letter(ui, 'b', "Type a name, for example DrawerDeck.");
            letter(
                ui,
                'c',
                "If it asks for a **Team**, leave it on **Personal**.",
            );
            letter(ui, 'd', "Press **Create**.");
            ui.add_space(KEY_GAP);
            let opened = view.discord_page != 0;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let half = (ui.available_width() - 8.0) / 2.0;
                let open_page = Button {
                    picture: Some("globe"),
                    lit: !opened,
                    tint: if opened { colors::SLATE } else { colors::BLUE },
                    width: Width::Exact(half, 44.0),
                    ..Button::new(
                        Id::NULL.with("connections-discord-open"),
                        if opened {
                            "Open it again"
                        } else {
                            "Open Discord's page"
                        },
                    )
                };
                if key::button(ui, &open_page).acted {
                    view.discord_page = 1;
                    if !open_address(page_address(1)) {
                        view.note = Some(BROWSER_FAILED.to_string());
                    }
                }
                next_key(ui, view, 1, half);
            });
            page_note(ui, view, 1);
        }
        2 => {
            column::line(ui, ADDRESS_MEANS, 14.0);
            ui.add_space(FIRST_GAP);
            letter(ui, 'a', "On the left of Discord's page, press **OAuth2**.");
            letter(
                ui,
                'b',
                "Under **Redirects** press **Add Redirect** and paste this address.",
            );
            ui.add_space(KEY_GAP);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let field_width = ui.available_width() - 100.0;
                let (sunk, _) =
                    ui.allocate_exact_size(vec2(field_width, field::FIELD_HEIGHT), Sense::hover());
                ui.painter()
                    .rect_filled(sunk, egui::CornerRadius::same(14), colors::TRAY);
                ui.painter().text(
                    pos2(sunk.left() + 14.0, sunk.center().y),
                    Align2::LEFT_CENTER,
                    REDIRECT,
                    fonts::text(15.0),
                    TEXT,
                );
                let now = ui.input(|i| i.time);
                let showing = copied_left(view.discord_copied_at, now).is_some();
                let copy = Button {
                    picture: Some(if showing { "check" } else { "copy" }),
                    width: Width::Exact(92.0, field::FIELD_HEIGHT),
                    ..Button::new(
                        Id::NULL.with("connections-discord-copy"),
                        if showing { "Copied" } else { "Copy" },
                    )
                };
                if key::button(ui, &copy).acted {
                    ui.ctx().copy_text(REDIRECT.to_string());
                    view.discord_copied = true;
                    view.discord_copied_at = Some(now);
                }
                if let Some(left) = copied_left(view.discord_copied_at, now) {
                    ui.ctx()
                        .request_repaint_after(std::time::Duration::from_secs_f64(left));
                }
            });
            ui.add_space(KEY_GAP);
            letter(ui, 'c', "Press **Save Changes**.");
            ui.add_space(KEY_GAP);
            let full = ui.available_width();
            ui.horizontal(|ui| next_key(ui, view, 2, full));
            page_closed(ui, view, 2);
            page_note(ui, view, 2);
        }
        3 => {
            column::line(ui, CODES_MEAN, 14.0);
            ui.add_space(FIRST_GAP);
            letter(
                ui,
                'a',
                "On the left of Discord's page, press **OAuth2**. Both codes are near the top.",
            );
            letter(
                ui,
                'b',
                "Under **Client ID** press **Copy**, and paste it here.",
            );
            ui.add_space(KEY_GAP);
            let id = field::field_on_part(
                ui,
                Id::NULL.with("connections-discord-client-id"),
                &mut view.discord_client_id,
                "Only digits, about 19 of them",
                "Client ID",
                ui.available_width(),
            );
            check_in(ui, id.rect, valid_client_id(view.discord_client_id.trim()));
            ui.add_space(KEY_GAP);
            amber(ui, id_message(&view.discord_client_id));
            letter(
                ui,
                'c',
                "Under **Client Secret** press **Reset Secret**, confirm, then **Copy**, and paste it here.",
            );
            ui.add_space(KEY_GAP);
            let saved = link.is_some_and(|link| link.has_secret());
            if saved && !view.discord_changing {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    column::line(ui, SAVED, 13.0);
                    let change = Button {
                        width: Width::Exact(92.0, field::FIELD_HEIGHT),
                        ..Button::new(Id::NULL.with("connections-discord-change"), "Change")
                    };
                    if key::button(ui, &change).acted {
                        view.discord_changing = true;
                    }
                });
            } else {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let secret = field::secret_field_on_part(
                        ui,
                        Id::NULL.with("connections-discord-secret"),
                        &mut view.discord_secret,
                        "32 letters and digits",
                        "Client Secret",
                        ui.available_width() - 109.0,
                        !view.discord_secret_shown,
                    );
                    check_in(ui, secret.rect, valid_secret(view.discord_secret.trim()));
                    let show = Button {
                        width: Width::Exact(92.0, field::FIELD_HEIGHT),
                        ..Button::new(
                            Id::NULL.with("connections-discord-show"),
                            if view.discord_secret_shown {
                                "Hide"
                            } else {
                                "Show"
                            },
                        )
                    };
                    if key::button(ui, &show).acted {
                        view.discord_secret_shown = !view.discord_secret_shown;
                    }
                });
                amber(ui, secret_message(&view.discord_secret));
                column::line(ui, SECRET_ONCE, 13.0);
                ui.add_space(LINE_GAP);
            }
            column::line(ui, BOTH_STAY, 13.0);
            page_closed(ui, view, 3);
            page_note(ui, view, 3);
            after_codes(
                view,
                can_connect(&view.discord_client_id, &view.discord_secret, false),
            );
        }
        _ => connect(ui, handle, link, state, view),
    }
}

/// Step 4: what went wrong last time, the wait with Cancel, and Connect (Try again after a fail).
fn connect(
    ui: &mut Ui,
    handle: &Handle,
    link: Option<&Arc<DiscordLink>>,
    state: Option<DiscordState>,
    view: &mut ConnectionsView,
) {
    // A failed sign-in says why here, and Connect becomes Try again.
    let failure = failure(state);
    if let Some(words) = failure {
        column::problem(ui, words);
    }
    if let Some(link) = link {
        match state {
            Some(DiscordState::NotOwner) => {
                let account = link.account();
                let who = if account.is_empty() {
                    SAME_ACCOUNT.to_string()
                } else {
                    format!(
                        "The Discord app on this PC is signed in as {account}. Make the app with this account."
                    )
                };
                column::problem(ui, &who);
                column::problem(ui, LEAVE_TEAM);
            }
            Some(DiscordState::SaidNo) if !link.said().is_empty() => {
                column::line(ui, &format!("Discord's words: {}", link.said()), 13.0);
            }
            _ => {}
        }
    }
    // While Discord is asked to authorize, the only button is Cancel.
    if state == Some(DiscordState::Asking) {
        rich_line(ui, "Press **Authorize** in Discord ...", 14.0);
        let cancel = Button {
            width: Width::Exact(ui.available_width(), 40.0),
            ..Button::new(Id::NULL.with("connections-discord-cancel"), "Cancel")
        };
        if key::button(ui, &cancel).acted
            && let Some(link) = link
        {
            link.cancel_sign_in();
        }
        return;
    }
    column::line(ui, DISCORD_OPEN, 14.0);
    ui.add_space(FIRST_GAP);
    ui.add_space(KEY_GAP);
    let kept = link.is_some_and(|link| link.has_secret()) && !view.discord_changing;
    let enabled = can_connect(&view.discord_client_id, &view.discord_secret, kept);
    let connect = Button {
        lit: true,
        tint: colors::BLUE,
        enabled,
        width: Width::Exact(ui.available_width(), 44.0),
        ..Button::new(
            Id::NULL.with("connections-discord-connect"),
            if failure.is_some() {
                "Try again"
            } else {
                "Connect"
            },
        )
    };
    if key::button(ui, &connect).acted {
        // The secret leaves the window's memory whatever the answer is.
        let secret = std::mem::take(&mut view.discord_secret);
        view.discord_secret_shown = false;
        view.discord_changing = false;
        view.note = match link {
            None => Some(TEST_CONNECTS_NOTHING.to_string()),
            Some(link) => start_sign_in(
                link,
                || handle.set_on(DISCORD, true),
                view.discord_client_id.trim(),
                secret.trim(),
                kept,
            ),
        };
    }
    ui.add_space(KEY_GAP);
    page_closed(ui, view, 4);
    page_note(ui, view, 4);
}

/// Signed in: the devices that see Discord, Disconnect; and what its list may do.
fn signed_in(
    ui: &mut Ui,
    handle: &Handle,
    link: Option<&Arc<DiscordLink>>,
    listed: &Listed,
    view: &mut ConnectionsView,
) -> Option<Go> {
    let (go, ()) = column::split(
        ui,
        view,
        |ui, view| {
            let go =
                column::show_on_column(ui, handle, view, DISCORD, "Show on", None, &listed.devices);
            disconnect(ui, link, view);
            go
        },
        |ui, view| switches(ui, handle, link, listed, view),
    );
    go
}

/// The switches of what Discord's list may do, and "Show what was written" (off at first).
fn switches(
    ui: &mut Ui,
    handle: &Handle,
    link: Option<&Arc<DiscordLink>>,
    listed: &Listed,
    view: &mut ConnectionsView,
) {
    column::heading(ui, "On my devices");
    let rows_on = [
        ("mute", "Mic and sound", true),
        ("join", "Join and leave channels", true),
        ("who", "Who is in my channel", true),
    ];
    for (name, label, default) in rows_on {
        choice_row(ui, handle, listed, view, name, label, default);
    }
    column::heading(ui, "Tell me when");
    choice_row(
        ui,
        handle,
        listed,
        view,
        "mention",
        "Somebody mentions me",
        true,
    );
    choice_row(
        ui,
        handle,
        listed,
        view,
        "dm",
        "A direct message comes",
        false,
    );
    let mut text = link.is_some_and(|link| link.shows_text());
    if column::switch_row(
        ui,
        Id::NULL.with("connections-discord-text"),
        None,
        "Show what was written",
        &mut text,
    ) {
        view.note = match link {
            None => Some(TEST_SAVES_NOTHING.to_string()),
            Some(link) => link
                .set_shows_text(text)
                .err()
                .map(|_| SAVE_FAILED.to_string()),
        };
    }
}

/// One choice of Discord's list as a switch; a change is written to the handle.
fn choice_row(
    ui: &mut Ui,
    handle: &Handle,
    listed: &Listed,
    view: &mut ConnectionsView,
    name: &str,
    label: &str,
    default: bool,
) {
    let mut on = listed
        .choices
        .iter()
        .find(|(choice, _)| choice == name)
        .map_or(default, |(_, on)| *on);
    if column::switch_row(
        ui,
        Id::NULL.with(("connections-discord-choice", name)),
        None,
        label,
        &mut on,
    ) {
        view.tell(handle.set_choice(DISCORD, name, on));
    }
}

/// Disconnect: the tokens are deleted and revoked by the link; the typed codes leave the window.
fn disconnect(ui: &mut Ui, link: Option<&Arc<DiscordLink>>, view: &mut ConnectionsView) {
    ui.add_space(8.0);
    let disconnect = Button {
        tint: colors::CORAL,
        width: Width::Exact(ui.available_width(), 44.0),
        ..Button::new(
            Id::NULL.with("connections-discord-disconnect"),
            "Disconnect",
        )
    };
    if key::button(ui, &disconnect).acted {
        view.discord_client_id.clear();
        view.discord_secret.clear();
        view.discord_secret_shown = false;
        view.discord_changing = false;
        view.discord_prefilled = false;
        view.discord_done = [false; 4];
        view.discord_step = 1;
        view.discord_failed = false;
        view.note = match link {
            // The window's frame runs inside the host's runtime (`screens`), so the spawn is there.
            Some(link) => {
                let link = Arc::clone(link);
                tokio::spawn(async move {
                    let _ = link.disconnect().await;
                });
                None
            }
            None => Some(TEST_SAVES_NOTHING.to_string()),
        };
    }
}

#[cfg(test)]
mod tests {
    #[cfg(unix)]
    use serde_json::json;

    use super::*;

    #[test]
    fn each_state_says_its_line() {
        assert_eq!(line(None, false), NOT_CONNECTED);
        assert_eq!(line(Some(DiscordState::Off), false), NOT_CONNECTED);
        assert_eq!(line(Some(DiscordState::Off), true), CONNECTED_OFF);
        assert_eq!(line(Some(DiscordState::NotConnected), false), NOT_CONNECTED);
        assert_eq!(line(Some(DiscordState::Asking), false), WAITING);
        assert_eq!(line(Some(DiscordState::Closed), true), CLOSED);
        assert_eq!(line(Some(DiscordState::LookingForIt), true), LOOKING);
        assert_eq!(line(Some(DiscordState::Connected), true), CONNECTED);
    }

    #[test]
    fn the_row_says_a_failure_short_and_step_four_whole() {
        for (state, short, whole) in [
            (DiscordState::SaidNo, "Discord said no", SAID_NO_TRY),
            (DiscordState::NotOwner, "Discord said no", NOT_OWNER),
            (
                DiscordState::WrongSecret,
                "The Client Secret is wrong",
                discord::WRONG_SECRET,
            ),
            (
                DiscordState::NoInternet,
                "Discord's page did not answer",
                discord::NO_INTERNET,
            ),
            (
                DiscordState::Refused,
                "This Discord lets nobody in",
                discord::REFUSED,
            ),
            (DiscordState::Closed, CLOSED, discord::CLOSED),
        ] {
            assert_eq!(line(Some(state), false), short);
            assert_eq!(failure(Some(state)), Some(whole));
        }
        assert_eq!(failure(Some(DiscordState::Asking)), None);
        assert_eq!(failure(Some(DiscordState::NotConnected)), None);
    }

    #[test]
    fn a_failed_sign_in_opens_step_four_once() {
        let mut view = ConnectionsView::default();
        open_after_failure(&mut view, Some(DiscordState::SaidNo));
        assert_eq!(view.discord_step, 4);
        // Another step can still be opened.
        view.discord_step = 3;
        open_after_failure(&mut view, Some(DiscordState::SaidNo));
        assert_eq!(view.discord_step, 3);
        // The next try fails too: step 4 again.
        open_after_failure(&mut view, Some(DiscordState::Asking));
        open_after_failure(&mut view, Some(DiscordState::SaidNo));
        assert_eq!(view.discord_step, 4);
    }

    #[test]
    fn connect_needs_both_codes_right() {
        assert!(!can_connect("", "", false));
        assert!(!can_connect("12345678901234567", "", false));
        assert!(!can_connect("", "secret-example", false));
        assert!(!can_connect("1234567890123456", "secret-example", false));
        assert!(!can_connect(
            "123456789012345678901",
            "secret-example",
            false
        ));
        assert!(!can_connect("1234567890123456x", "secret-example", false));
        assert!(can_connect("12345678901234567", "secret-example", false));
        assert!(can_connect(
            " 12345678901234567890 ",
            "secret-example",
            false
        ));
    }

    #[test]
    fn a_kept_secret_is_enough_with_a_right_id() {
        assert!(can_connect("12345678901234567", "", true));
        assert!(!can_connect("1234567890123456", "", true));
        assert!(!can_connect("", "", true));
    }

    /// Step 4 with a real link and a pretended Discord that says no (a socket in a temp
    /// folder): Connect switches the connection on, so the page says how it goes.
    #[cfg(unix)]
    #[test]
    fn connect_switches_discord_on_and_step_four_says_what_discord_said() {
        use deck_host::alerts::service::AlertService;
        use deck_host::chats::ChatService;
        use deck_host::connections::store::ConnectionsStore;
        use deck_host::macros::{MacroRegistry, MacroService, MacroSettings};

        let runtime = tokio::runtime::Runtime::new().expect("runtime");
        let _entered = runtime.enter();
        let dir = tempfile::tempdir().expect("temp");
        saying_no(&dir.path().join("discord-ipc-0"));
        let macros = MacroService::new(
            MacroRegistry::from_toml("").expect("empty"),
            MacroSettings::default(),
        );
        let alerts =
            AlertService::start(macros, ChatService::pretend(), ConnectionsStore::load(None));
        let link = DiscordLink::with_endpoints(
            alerts.connections_store(),
            dir.path().to_path_buf(),
            alerts.clone(),
            vec![dir.path().to_path_buf()],
            // Never reached: Discord says no before any web call.
            "http://127.0.0.1:1",
            Arc::new(|| None),
        );
        assert_eq!(link.state(), DiscordState::Off);
        let note = start_sign_in(
            &link,
            || {
                alerts
                    .set_connection(DISCORD, true, &[])
                    .map(|_| ())
                    .map_err(|_| HandleError::Save)
            },
            "12345678901234567",
            "fake-secret-0123456789",
            false,
        );
        assert_eq!(note, None);
        for _ in 0..200 {
            if link.state() == DiscordState::SaidNo {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert_eq!(failure(Some(link.state())), Some(SAID_NO_TRY));
        // Try again is live although the window no longer has the secret.
        assert!(can_connect("12345678901234567", "", link.has_secret()));
    }

    /// A Discord that answers the handshake and says no to the question.
    #[cfg(unix)]
    fn saying_no(path: &std::path::Path) {
        use deck_host::apps::discord::door::{FRAME, encode};
        use std::io::{Read, Write};
        use std::os::unix::net::{UnixListener, UnixStream};

        fn read(stream: &mut UnixStream) -> Option<String> {
            let mut head = [0u8; 8];
            stream.read_exact(&mut head).ok()?;
            let length = u32::from_le_bytes(head[4..].try_into().ok()?);
            let mut body = vec![0; length as usize];
            stream.read_exact(&mut body).ok()?;
            String::from_utf8(body).ok()
        }

        let listener = UnixListener::bind(path).expect("bind");
        std::thread::spawn(move || {
            for mut stream in listener.incoming().flatten() {
                read(&mut stream);
                let ready = json!({"cmd": "DISPATCH", "evt": "READY", "data": {"v": 1}});
                let _ = stream.write_all(&encode(FRAME, &ready));
                if read(&mut stream).is_some() {
                    let no = json!({"cmd": "AUTHORIZE", "evt": "ERROR",
                        "data": {"code": 5000}, "nonce": "authorize"});
                    let _ = stream.write_all(&encode(FRAME, &no));
                }
            }
        });
    }

    #[test]
    fn the_bold_words_are_the_marked_ones_and_read_aloud_without_marks() {
        assert_eq!(
            parts("Press **Create**."),
            [("Press ", false), ("Create", true), (".", false)]
        );
        let plain: String = parts("Under **Client ID** press **Copy**, and paste it here.")
            .iter()
            .map(|(part, _)| *part)
            .collect();
        assert_eq!(plain, "Under Client ID press Copy, and paste it here.");
    }

    #[test]
    fn copied_says_so_for_two_seconds_and_then_goes_back() {
        assert_eq!(copied_left(None, 10.0), None);
        assert_eq!(copied_left(Some(10.0), 11.0), Some(1.0));
        assert_eq!(copied_left(Some(10.0), 12.5), None);
    }

    #[test]
    fn the_amber_words_name_letters_in_the_id_and_digits_in_the_secret() {
        assert_eq!(id_message(""), "");
        assert_eq!(id_message("123456789012345678"), "");
        assert_eq!(id_message("1234x"), ID_LETTERS);
        assert_eq!(id_message("12345"), ID_LENGTH);
        assert_eq!(secret_message(""), "");
        assert_eq!(secret_message(&"a".repeat(32)), "");
        assert_eq!(secret_message("12345678901234567"), SECRET_IS_ID);
        assert_eq!(secret_message("abc"), "");
    }

    #[test]
    fn steps_one_and_two_are_left_by_next_and_its_key_is_blue_once_the_page_or_address_is_done() {
        let mut view = ConnectionsView::default();
        assert!(!next_lit(&view, 1) && !next_lit(&view, 2));
        view.discord_page = 1;
        assert!(next_lit(&view, 1));
        view.discord_copied = true;
        assert!(next_lit(&view, 2));
        assert_eq!(view.discord_step, 0);
        assert!(!view.discord_done[0]);
    }

    #[test]
    fn the_pages_open_the_new_app_for_step_one_and_the_app_list_for_the_rest() {
        assert_eq!(
            page_address(1),
            "https://discord.com/developers/applications?new_application=true"
        );
        for number in 2..=4 {
            assert_eq!(
                page_address(number),
                "https://discord.com/developers/applications"
            );
        }
    }

    #[test]
    fn step_four_opens_when_both_codes_are_right_and_a_wrong_code_takes_it_back() {
        let mut view = ConnectionsView {
            discord_step: 3,
            ..Default::default()
        };
        after_codes(&mut view, true);
        assert!(view.discord_done[2]);
        assert_eq!(view.discord_step, 4);
        after_codes(&mut view, false);
        assert!(!view.discord_done[2]);
        assert_eq!(view.discord_step, 3);
    }
}
