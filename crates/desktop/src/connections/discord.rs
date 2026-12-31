//! Discord's row in the Connections list (`docs/features/discord.md`): its line, its open part
//! and its guide (`guide`). Not signed in: the open part has the button to the guide, which
//! makes an app of one's own at Discord and connects it. Signed in: what Discord's list of
//! devices may see and do, "Show what was written" (off at first), Disconnect, and the guide
//! again. The codes are typed here only: the secret leaves the window's memory when Connect is
//! pressed, and once kept it is never shown again.

use std::sync::Arc;

use deck_host::apps::AppLinks;
use deck_host::apps::discord::sign_in::{REDIRECT, valid_client_id, valid_secret};
use deck_host::apps::discord::{self, DiscordLink, DiscordState};
use deck_host::connections::DISCORD;
use deck_host::connections::handle::{Handle, HandleError, Listed};
use eframe::egui::{self, Id, Rect, Ui};

use super::guide::{self, Act, Fact, Foot, Guide, Progress, START, STEP, Shows, Slot, Step, Which};
use super::guide_art::Art;
use super::sign_in::open_address;
use super::{ConnectionsView, Go, column, rows, words};
use crate::look::colors;
use crate::look::key::{self, Button, Width};

const INTRO: &str =
    "Discord asks everyone to make a small app of their own first. It takes about 5 minutes, once.";
const DEVELOPERS: &str = "https://discord.com/developers/applications";
const ID_LETTERS: &str = "That is not the Client ID: it has only digits.";
const ID_LENGTH: &str = "A Client ID has about 19 digits.";
const SECRET_IS_ID: &str = "That is the Client ID. The secret has letters too.";
const SECRET_IS_KEY: &str = "That is the Public Key. The secret is on the OAuth2 page.";
const SECRET_LENGTH: &str = "A Client Secret has 32 letters and digits.";
const SECRET_STAYS: &str = "It stays on this PC. Lost it? Press Reset Secret again.";
const BROWSER_FAILED: &str = "The browser did not open. Open Discord's developer page by hand.";
const SAVED: &str = "Saved. It is never shown again.";
const SAID_NO_TRY: &str = "Discord said no. Press Try again, then Authorize in Discord.";
const SAME_ACCOUNT: &str = "Use the same account in your browser and in the Discord app.";
const LEAVE_TEAM: &str = "When you make it, leave Team on Personal.";
const WAITING: &str = "Press Authorize in Discord ...";
const NOT_CONNECTED: &str = "Not connected";
const CONNECTED: &str = "Connected";
const CONNECTED_OFF: &str = "Connected, alerts off";
const CLOSED: &str = "Discord is closed";
const LOOKING: &str = "Looking for Discord";
const TEST_CONNECTS_NOTHING: &str = "This test window connects to nothing.";
const TEST_SAVES_NOTHING: &str = "This test window saves nothing.";
const SAVE_FAILED: &str = "The setting could not be saved.";

/// The steps after "Before you start" that something else refers to.
const OPEN_PAGE: usize = 1;
const ADDRESS: usize = 5;
const CLIENT_ID: usize = 6;
const CLIENT_SECRET: usize = 7;
const CONNECT: usize = 8;

/// The guide, from "Before you start" to Connect.
pub const GUIDE: Guide = Guide {
    name: "Connect Discord",
    about: "About 5 minutes, once",
    picture: "discord-logo",
    tint: colors::VIOLET,
    groups: &[
        ("", 1),
        ("Make your app", 3),
        ("Allow this PC", 2),
        ("Copy two codes", 2),
        ("Connect", 1),
    ],
    steps: &[
        Step {
            title: "Before you start",
            head: "Discord wants to know who is asking",
            text: "Discord only talks to programs that have a name there. So you give DrawerDeck a name on Discord's own website. You do not program anything.",
            facts: &[
                Fact {
                    picture: "timer",
                    tint: colors::BLUE,
                    title: "8 small steps, about 5 minutes",
                    words: "You do it once. You can stop and go on later.",
                },
                Fact {
                    picture: "discord-logo",
                    tint: colors::BLUE,
                    title: "Discord open on this PC",
                    words: "And your Discord login, in case the website asks.",
                },
                Fact {
                    picture: "lock-simple",
                    tint: colors::GREEN,
                    title: "It stays with you",
                    words: "The website is made for developers, but nobody sees your app and it costs nothing.",
                },
            ],
            next: START,
            ..STEP
        },
        Step {
            title: "Open Discord's page",
            head: "Open Discord's page",
            text: "It opens in your browser. If it asks you to log in, use **the same account as in your Discord app**. Already logged in? Then this does not appear.",
            art: Some(Art::Login),
            ..STEP
        },
        Step {
            title: "New Application",
            head: "Press New Application",
            text: "The blue button at the top right. If you see something else, press **Applications** at the left first.",
            art: Some(Art::Apps),
            ..STEP
        },
        Step {
            title: "Give it a name",
            head: "Give it a name",
            list: &[
                "Type a name, for example **DrawerDeck**.",
                "Leave the team on **Personal**.",
                "Tick the box.",
                "Press **Create**.",
            ],
            art: Some(Art::Create),
            side: true,
            ..STEP
        },
        Step {
            title: "Open OAuth2",
            head: "Press OAuth2 at the left",
            text: "You are now on a page full of settings. You need only this one. **Leave everything else as it is.**",
            art: Some(Art::Menu),
            ..STEP
        },
        Step {
            title: "Add the address",
            head: "Tell Discord where to answer",
            text: "This address means \"only this PC\". Copy it, then:",
            list: &[
                "Under **Redirects**, press **Add Redirect**. (It says **Add Another** if there is one already.)",
                "Paste the address into the new line.",
                "Press **Save Changes** at the bottom.",
            ],
            art: Some(Art::Redirect),
            ..STEP
        },
        Step {
            title: "Client ID",
            head: "Copy the Client ID",
            text: "On the same page, at the top. Press **the small blue icon** beside the number, then paste it here.",
            art: Some(Art::ClientId),
            ..STEP
        },
        Step {
            title: "Client Secret",
            head: "Make and copy the Client Secret",
            text: "Discord hides it, so you make a new one.",
            list: &[
                "Press **Reset Secret**.",
                "Say **yes**. Discord may ask for your password or a code.",
                "Press **the small blue icon** and paste it here.",
            ],
            art: Some(Art::Secret),
            ..STEP
        },
        Step {
            title: "Connect",
            head: "Connect",
            text: "Press Connect. Then **Discord asks you** in its own window: press **Authorize**.",
            art: Some(Art::Allow),
            next: "Connect",
            ..STEP
        },
    ],
};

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

/// The line under the name as the list draws it, `at` being the guide's step. Discord is still
/// an experiment here: without a setup it says what one needs, or which step comes next.
pub fn row_line(apps: Option<&AppLinks>, at: usize) -> String {
    let state = apps.and_then(AppLinks::discord_state);
    let linked = apps.is_some_and(AppLinks::discord_linked);
    let waiting = matches!(
        state,
        None | Some(DiscordState::Off | DiscordState::NotConnected)
    );
    if linked || !waiting {
        return rows::experimental(&line(state, linked));
    }
    match GUIDE.number(at) {
        Some(number) => format!("Step {number} of {} is next", GUIDE.count()),
        None => "Experimental. Needs a setup of 5 minutes, once".to_string(),
    }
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

/// A secret as Discord makes them: 32 letters and digits, not digits only.
fn looks_like_a_secret(value: &str) -> bool {
    value.len() == 32
        && value.chars().all(|c| c.is_ascii_alphanumeric())
        && !value.chars().all(|c| c.is_ascii_digit())
}

/// The amber words under the Client Secret: what was likely pasted instead. They only hint:
/// Connect takes any secret the host takes. Empty when right.
pub fn secret_message(value: &str) -> &'static str {
    let value = value.trim();
    if value.is_empty() || looks_like_a_secret(value) {
        ""
    } else if value.chars().all(|c| c.is_ascii_digit()) {
        SECRET_IS_ID
    } else if value.len() == 64 {
        SECRET_IS_KEY
    } else {
        SECRET_LENGTH
    }
}

/// Whether the step's own condition holds: its blue key is lit. `kept` is a secret that is kept
/// and not being changed.
fn lit(
    at: usize,
    progress: &Progress,
    client_id: &str,
    secret: &str,
    kept: bool,
    state: Option<DiscordState>,
) -> bool {
    match at {
        OPEN_PAGE => progress.opened,
        ADDRESS => progress.copied,
        CLIENT_ID => valid_client_id(client_id.trim()),
        CLIENT_SECRET => kept || looks_like_a_secret(secret.trim()),
        CONNECT => can_connect(client_id, secret, kept) && state != Some(DiscordState::Asking),
        _ => true,
    }
}

/// A sign-in that failed, as the last step says it.
#[derive(Debug, PartialEq, Eq)]
pub struct Refusal {
    pub title: &'static str,
    pub words: String,
    /// The step where it is put right; None: Try again.
    pub step: Option<usize>,
}

/// The refusal of a state, from the reason the host gives: `said` is Discord's own words,
/// `account` the name the Discord app is signed in as.
pub fn refusal(state: Option<DiscordState>, said: &str, account: &str) -> Option<Refusal> {
    const NOT_IN: &str = "Discord did not let DrawerDeck in";
    // Discord's words stand between quotes, without marks of our own.
    let said = said.replace("**", "");
    let says = format!("It says: \"{said}\".");
    let (title, words, step) = match state? {
        DiscordState::SaidNo if said.contains("redirect_uri") => (
            NOT_IN,
            format!("{says} The address of step {ADDRESS} is missing or was not saved."),
            Some(ADDRESS),
        ),
        DiscordState::SaidNo if said.contains("access_denied") => (
            "You pressed Cancel in Discord",
            "Press Try again, then **Authorize** in Discord.".to_string(),
            None,
        ),
        DiscordState::SaidNo if said.is_empty() => (NOT_IN, SAID_NO_TRY.to_string(), None),
        DiscordState::SaidNo => (NOT_IN, says, None),
        DiscordState::NotOwner => (
            "Discord lets only the owner of the app in",
            if account.is_empty() {
                format!("{SAME_ACCOUNT} {LEAVE_TEAM}")
            } else {
                format!(
                    "The Discord app on this PC is signed in as {account}. Make the app with this account. {LEAVE_TEAM}"
                )
            },
            Some(OPEN_PAGE),
        ),
        DiscordState::WrongSecret => (
            "The Client Secret is wrong",
            "Discord has another one. Copy it again.".to_string(),
            Some(CLIENT_SECRET),
        ),
        DiscordState::Closed => (
            "Discord is not open",
            "Open Discord on this PC, then try again.".to_string(),
            None,
        ),
        DiscordState::Refused => (NOT_IN, discord::REFUSED.to_string(), None),
        DiscordState::NoInternet => (
            "Discord's page did not answer",
            "Is the PC online?".to_string(),
            None,
        ),
        _ => return None,
    };
    Some(Refusal { title, words, step })
}

/// A sign-in that fails opens the last step, once: the other steps can still be opened after.
fn open_after_failure(progress: &mut Progress, state: Option<DiscordState>) {
    let failed = refusal(state, "", "").is_some();
    if failed && !progress.failed && progress.connecting {
        progress.go(CONNECT);
    }
    progress.failed = failed;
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

/// The open part of Discord's row: without a setup, the way into the guide.
pub fn show(
    ui: &mut Ui,
    handle: &Handle,
    apps: Option<&AppLinks>,
    listed: &Listed,
    view: &mut ConnectionsView,
) -> Option<Go> {
    let link = apps.and_then(AppLinks::discord);
    let go = if apps.is_some_and(AppLinks::discord_linked) {
        signed_in(ui, handle, link.as_ref(), listed, view)
    } else {
        column::line(ui, INTRO, 15.0);
        ui.add_space(8.0);
        let started = GUIDE.number(view.discord_guide.at).is_some();
        let set_up = Button {
            lit: true,
            tint: colors::BLUE,
            width: Width::Exact(ui.available_width(), 44.0),
            ..Button::new(
                Id::NULL.with("connections-discord-guide"),
                if started { "Go on" } else { "Set up" },
            )
        };
        if key::button(ui, &set_up).acted {
            view.open_guide(Which::Discord);
        }
        None
    };
    if let Some(note) = view.note.clone() {
        ui.add_space(6.0);
        column::problem(ui, &note);
    }
    go
}

/// The guide's sheet, and its end once the sign-in it started is done.
pub fn guide(
    ctx: &egui::Context,
    area: Rect,
    switch_on: &dyn Fn() -> Result<(), HandleError>,
    apps: Option<&AppLinks>,
    view: &mut ConnectionsView,
) -> Option<Go> {
    let link = apps.and_then(AppLinks::discord);
    if view.discord_guide.connecting && apps.is_some_and(AppLinks::discord_linked) {
        let end = guide::done(
            ctx,
            area,
            &GUIDE,
            "Discord is connected",
            "Make a Discord button",
            "A good first button is the Voice card: who is in your channel, with Mute and Leave.",
        );
        return view.end(end, Some(DISCORD));
    }
    if !view.discord_prefilled {
        view.discord_prefilled = true;
        if let Some(id) = link.as_ref().and_then(|link| link.client_id()) {
            view.discord_client_id = id;
        }
    }
    let state = apps.and_then(AppLinks::discord_state);
    let saved = link.as_ref().is_some_and(|link| link.has_secret());
    let mut progress = std::mem::take(&mut view.discord_guide);
    open_after_failure(&mut progress, state);
    let at = progress.at;
    let kept = saved && !view.discord_changing;
    let foot = Foot {
        lit: lit(
            at,
            &progress,
            &view.discord_client_id,
            &view.discord_secret,
            kept,
            state,
        ),
        label: None,
        again: (progress.opened && at > OPEN_PAGE).then_some("Open Discord's page again"),
    };
    let mut connect_now = false;
    let act = guide::sheet(
        ctx,
        area,
        &GUIDE,
        &mut progress,
        &foot,
        &mut |ui, slot, p| {
            match (slot, at) {
                (Slot::Top, OPEN_PAGE) => open_key(ui, p, &mut view.note),
                (Slot::Top, ADDRESS) => {
                    if guide::copy_box(ui, "discord-address", REDIRECT, p.copied) {
                        p.copied = true;
                    }
                }
                (Slot::Extra, CLIENT_ID) => id_field(ui, p, view),
                (Slot::Extra, CLIENT_SECRET) => secret_field(ui, p, view, saved),
                (Slot::Extra, CONNECT) => {
                    connect_now |= how_it_goes(ui, p, link.as_ref(), state);
                    // A wrong secret is typed anew: its field, not "Saved".
                    view.discord_changing |=
                        p.at == CLIENT_SECRET && state == Some(DiscordState::WrongSecret);
                }
                _ => {}
            }
            if slot == Slot::Extra
                && let Some(note) = &view.note
            {
                guide::say(ui, note);
            }
        },
    );
    match act {
        Act::Stay => {}
        Act::Close => view.guide = None,
        Act::Go(step) => progress.go(step),
        Act::Back => progress.go(at.saturating_sub(1)),
        Act::Again => open_page(&mut progress, &mut view.note),
        Act::Next if at == CONNECT => connect_now = true,
        Act::Next => progress.next(GUIDE.steps.len()),
    }
    if progress.at != at {
        view.note = None;
    }
    if connect_now && state != Some(DiscordState::Asking) {
        connect(switch_on, link.as_ref(), &mut progress, view, saved);
    }
    view.discord_guide = progress;
    None
}

/// Opens Discord's developer page in the browser; `note` says it when that fails.
fn open_page(progress: &mut Progress, note: &mut Option<String>) {
    progress.opened = true;
    *note = (!open_address(DEVELOPERS)).then(|| BROWSER_FAILED.to_string());
}

/// Step 1's own key.
fn open_key(ui: &mut Ui, progress: &mut Progress, note: &mut Option<String>) {
    let opened = progress.opened;
    let button = Button {
        picture: Some("arrow-square-out"),
        lit: !opened,
        tint: if opened { colors::SLATE } else { colors::BLUE },
        width: Width::Exact(ui.available_width().min(260.0), 44.0),
        words_size: guide::SIZE,
        ..Button::new(
            Id::NULL.with("connections-discord-open"),
            if opened {
                "Open the page again"
            } else {
                "Open Discord's page"
            },
        )
    };
    if key::button(ui, &button).acted {
        open_page(progress, note);
    }
}

fn id_field(ui: &mut Ui, progress: &mut Progress, view: &mut ConnectionsView) {
    let id = Id::NULL.with("connections-discord-client-id");
    let typed = view.discord_client_id.trim().to_string();
    let input = guide::Input {
        id,
        name: "Client ID",
        example: "Paste it here. Only digits",
        right: valid_client_id(&typed),
        wrong: id_message(&typed),
    };
    let response = guide::field(ui, &input, &mut view.discord_client_id, Shows::All);
    if std::mem::take(&mut progress.focus) {
        response.request_focus();
    }
}

/// Step 7: the field, or "Saved" with Change while a secret is kept.
fn secret_field(ui: &mut Ui, progress: &mut Progress, view: &mut ConnectionsView, saved: bool) {
    if saved && !view.discord_changing {
        ui.horizontal(|ui| {
            guide::note(ui, SAVED);
            if guide::button(ui, "discord-change", "Change", None, false) {
                view.discord_changing = true;
            }
        });
    } else {
        let typed = view.discord_secret.trim().to_string();
        let input = guide::Input {
            id: Id::NULL.with("connections-discord-secret"),
            name: "Client Secret",
            example: "Paste it here. 32 letters and digits",
            right: looks_like_a_secret(&typed),
            wrong: secret_message(&typed),
        };
        let response = guide::field(
            ui,
            &input,
            &mut view.discord_secret,
            Shows::Asked(&mut view.discord_secret_shown),
        );
        if std::mem::take(&mut progress.focus) {
            response.request_focus();
        }
    }
    guide::note(ui, SECRET_STAYS);
}

/// The last step: the wait with Cancel, or why the last try failed. True: try again.
fn how_it_goes(
    ui: &mut Ui,
    progress: &mut Progress,
    link: Option<&Arc<DiscordLink>>,
    state: Option<DiscordState>,
) -> bool {
    if state == Some(DiscordState::Asking) {
        if guide::waiting(ui, "Waiting for you. Press **Authorize** in Discord.", true)
            && let Some(link) = link
        {
            progress.connecting = false;
            link.cancel_sign_in();
        }
        return false;
    }
    let said = link.map(|link| link.said()).unwrap_or_default();
    let account = link.map(|link| link.account()).unwrap_or_default();
    let Some(refusal) = refusal(state, &said, &account) else {
        return false;
    };
    let button = refusal
        .step
        .map_or_else(|| "Try again".to_string(), |n| format!("Go to step {n}"));
    if guide::refused(ui, refusal.title, &refusal.words, &button) {
        match refusal.step {
            Some(step) => progress.go(step),
            None => return true,
        }
    }
    false
}

/// Connect: with a code missing it opens that code's step; else Discord is asked.
fn connect(
    switch_on: &dyn Fn() -> Result<(), HandleError>,
    link: Option<&Arc<DiscordLink>>,
    progress: &mut Progress,
    view: &mut ConnectionsView,
    saved: bool,
) {
    let kept = saved && !view.discord_changing;
    if !valid_client_id(view.discord_client_id.trim()) {
        return progress.go(CLIENT_ID);
    }
    if !can_connect(&view.discord_client_id, &view.discord_secret, kept) {
        return progress.go(CLIENT_SECRET);
    }
    // The secret leaves the window's memory whatever the answer is.
    let secret = std::mem::take(&mut view.discord_secret);
    view.discord_secret_shown = false;
    view.discord_changing = false;
    view.note = match link {
        None => Some(TEST_CONNECTS_NOTHING.to_string()),
        Some(link) => start_sign_in(
            link,
            switch_on,
            view.discord_client_id.trim(),
            secret.trim(),
            kept,
        ),
    };
    progress.connecting = view.note.is_none();
    progress.failed = false;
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
            set_up_again(ui, view);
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
        view.discord_guide = Progress::default();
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

/// The guide from its start, for a connected Discord.
fn set_up_again(ui: &mut Ui, view: &mut ConnectionsView) {
    ui.add_space(8.0);
    let again = Button {
        width: Width::Exact(ui.available_width(), 44.0),
        ..Button::new(
            Id::NULL.with("connections-discord-again"),
            "Set it up again",
        )
    };
    if key::button(ui, &again).acted {
        view.discord_guide = Progress::default();
        view.open_guide(Which::Discord);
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
    fn each_refusal_leads_to_the_step_where_it_is_put_right() {
        let step = |state, said| refusal(Some(state), said, "").and_then(|r| r.step);
        let redirect = "OAuth2 Error: invalid_request: Missing \"redirect_uri\" in request.";
        assert_eq!(step(DiscordState::SaidNo, redirect), Some(ADDRESS));
        assert_eq!(step(DiscordState::NotOwner, ""), Some(OPEN_PAGE));
        assert_eq!(step(DiscordState::WrongSecret, ""), Some(CLIENT_SECRET));
        for (state, said) in [
            (DiscordState::SaidNo, "access_denied: fake"),
            (DiscordState::SaidNo, "something new"),
            (DiscordState::SaidNo, ""),
            (DiscordState::Closed, ""),
            (DiscordState::Refused, ""),
            (DiscordState::NoInternet, ""),
        ] {
            let refusal = refusal(Some(state), said, "").expect("a failure");
            assert_eq!(refusal.step, None, "{state:?} {said}");
            assert!(!refusal.title.is_empty() && !refusal.words.is_empty());
        }
        // An unknown reason is said in Discord's own words.
        let unknown = refusal(Some(DiscordState::SaidNo), "something new", "").expect("a no");
        assert!(unknown.words.contains("something new"));
        let owner = refusal(Some(DiscordState::NotOwner), "", "river").expect("a no");
        assert!(owner.words.contains("signed in as river"));
        for state in [DiscordState::Asking, DiscordState::NotConnected] {
            assert_eq!(refusal(Some(state), "", ""), None);
        }
    }

    #[test]
    fn a_failed_sign_in_opens_the_last_step_once() {
        let mut progress = Progress {
            connecting: true,
            ..Default::default()
        };
        open_after_failure(&mut progress, Some(DiscordState::SaidNo));
        assert_eq!(progress.at, CONNECT);
        // Another step can still be opened.
        progress.go(3);
        open_after_failure(&mut progress, Some(DiscordState::SaidNo));
        assert_eq!(progress.at, 3);
        // The next try fails too: the last step again.
        open_after_failure(&mut progress, Some(DiscordState::Asking));
        open_after_failure(&mut progress, Some(DiscordState::SaidNo));
        assert_eq!(progress.at, CONNECT);
    }

    #[test]
    fn the_blue_key_is_lit_where_the_steps_own_condition_holds() {
        let mut progress = Progress::default();
        let id = "12345678901234567";
        let secret = "abcdefgh12345678abcdefgh12345678";
        let at =
            |at, progress: &Progress, id, secret, kept| lit(at, progress, id, secret, kept, None);
        for step in [0, 2, 3, 4] {
            assert!(at(step, &progress, "", "", false), "{step}");
        }
        for step in [OPEN_PAGE, ADDRESS, CLIENT_ID, CLIENT_SECRET, CONNECT] {
            assert!(!at(step, &progress, "", "", false), "{step}");
        }
        progress.opened = true;
        progress.copied = true;
        for step in 0..GUIDE.steps.len() {
            assert!(at(step, &progress, id, secret, false), "{step}");
        }
        assert!(at(CLIENT_SECRET, &progress, id, "", true));
        assert!(!lit(
            CONNECT,
            &progress,
            id,
            secret,
            false,
            Some(DiscordState::Asking)
        ));
    }

    #[test]
    fn connect_without_a_code_opens_that_codes_step() {
        let runtime = tokio::runtime::Runtime::new().expect("runtime");
        let _entered = runtime.enter();
        let mut view = ConnectionsView::default();
        let mut progress = Progress::default();
        connect(&|| Ok(()), None, &mut progress, &mut view, false);
        assert_eq!(progress.at, CLIENT_ID);
        view.discord_client_id = "12345678901234567".into();
        connect(&|| Ok(()), None, &mut progress, &mut view, false);
        assert_eq!(progress.at, CLIENT_SECRET);
        view.discord_secret = "fake-secret".into();
        connect(&|| Ok(()), None, &mut progress, &mut view, false);
        assert_eq!(view.note.as_deref(), Some(TEST_CONNECTS_NOTHING));
        assert!(view.discord_secret.is_empty(), "the secret left the window");
        assert!(!progress.connecting);
    }

    #[test]
    fn the_row_says_which_step_comes_next() {
        assert_eq!(
            row_line(None, 0),
            "Experimental. Needs a setup of 5 minutes, once"
        );
        assert_eq!(row_line(None, ADDRESS), "Step 5 of 8 is next");
        assert_eq!(
            GUIDE.said(ADDRESS),
            "Step 5 of 8, Tell Discord where to answer"
        );
        assert_eq!(GUIDE.said(0), "Discord wants to know who is asking");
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

    /// The last step with a real link and a pretended Discord that says no (a socket in a temp
    /// folder): Connect switches the connection on, so the page says how it goes.
    #[cfg(unix)]
    #[test]
    fn connect_switches_discord_on_and_the_last_step_says_what_discord_said() {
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
        let said = refusal(Some(link.state()), &link.said(), &link.account());
        assert_eq!(said.map(|r| r.words), Some(SAID_NO_TRY.to_string()));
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
    fn the_amber_words_name_what_was_pasted_instead() {
        assert_eq!(id_message(""), "");
        assert_eq!(id_message("123456789012345678"), "");
        assert_eq!(id_message("1234x"), ID_LETTERS);
        assert_eq!(id_message("12345"), ID_LENGTH);
        assert_eq!(secret_message(""), "");
        assert_eq!(secret_message("abcdefgh12345678abcdefgh12345678"), "");
        assert_eq!(secret_message("12345678901234567"), SECRET_IS_ID);
        assert_eq!(secret_message(&"a".repeat(64)), SECRET_IS_KEY);
        assert_eq!(secret_message("abc"), SECRET_LENGTH);
    }
}
