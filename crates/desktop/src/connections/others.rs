//! The rows of OBS, Docker and Steam in the Connections list: the line under each name, the
//! open part, and OBS' guide. OBS: its password is typed only in the guide and never shown again
//! once saved; the port is the one OBS has unless another is typed. Docker and Steam: what is
//! missing on this PC, as one plain sentence, else what they do. The links are read only while
//! the row or its sheet is open, or the connection is on, so nothing is asked of them while
//! nobody needs it.

use std::num::NonZeroU16;

use deck_host::apps::obs::ObsState;
use deck_host::apps::{AppLinks, AppName};
use deck_host::connections::handle::{HandleError, Listed};
use deck_host::connections::{DISCORD, DOCKER, OBS, STEAM};
use deck_host::watchers::WatcherGuard;
use eframe::egui::{self, Id, Rect, Ui};

use super::guide::{self, Act, Fact, Foot, Guide, Progress, START, STEP, Shows, Slot, Step, Which};
use super::guide_art::Art;
use super::{ConnectionsView, Go, column, words};
use crate::look::colors;
use crate::look::key::{self, Button, Width};

const OBS_OFF: &str = "Off. Scenes, recording and sound in OBS";
pub const OBS_NEEDS: &str = "Needs its password, once";
const DOCKER_WHAT: &str = "Start and stop containers. Stopping asks first.";
const STEAM_WHAT: &str = "DrawerDeck only reads Steam's list on this PC.";
const OBS_WHAT: &str = "Scenes, recording and sound in OBS.";
const PORT_LEFT: &str = "The port is a number from 1 to 65535.";
const PASSWORD_LEFT: &str = "Type the password first.";
const PASSWORD_FAILED: &str = "The password could not be saved.";
const PORT_FAILED: &str = "The port could not be saved.";
const TEST_SAVES_NOTHING: &str = "This test window saves nothing.";

const SWITCH_ON: usize = 2;
const PASSWORD: usize = 3;
const CONNECT: usize = 4;

/// OBS' guide, from "Before you start" to Connect.
pub const GUIDE: Guide = Guide {
    name: "Connect OBS",
    about: "About 1 minute, once",
    picture: "broadcast",
    tint: colors::SLATE,
    groups: &[("", 1), ("In OBS", 3), ("Connect", 1)],
    steps: &[
        Step {
            title: "Before you start",
            head: "OBS has to let DrawerDeck in",
            text: "OBS has a switch that lets other programs on this PC use it. It is off at first. You switch it on once and copy one password.",
            facts: &[
                Fact {
                    picture: "timer",
                    tint: colors::BLUE,
                    title: "4 small steps, about 1 minute",
                    words: "You do it once. After that OBS and DrawerDeck find each other.",
                },
                Fact {
                    picture: "broadcast",
                    tint: colors::SLATE,
                    title: "OBS open on this PC",
                    words: "Version 28 or newer. Older ones do not have the switch.",
                },
                Fact {
                    picture: "broadcast",
                    tint: colors::CORAL,
                    title: "Not while you are live",
                    words: "The password is on your screen for a moment.",
                },
            ],
            next: START,
            ..STEP
        },
        Step {
            title: "Find the setting",
            head: "Open the setting in OBS",
            list: &[
                "In OBS, press **Tools** at the top.",
                "Press **WebSocket Server Settings**.",
            ],
            art: Some(Art::ObsMenu),
            ..STEP
        },
        Step {
            title: "Switch it on",
            head: "Switch it on",
            list: &[
                "Tick **Enable WebSocket server**.",
                "Press **Apply**. Without it nothing changes. Leave the window open, you need it next.",
            ],
            art: Some(Art::ObsOn),
            side: true,
            ..STEP
        },
        Step {
            title: "Copy the password",
            head: "Copy the password",
            list: &[
                "Press **Show Connect Info**. A second window opens.",
                "Press **Copy** beside Server Password, and paste it here.",
            ],
            art: Some(Art::ObsPassword),
            ..STEP
        },
        Step {
            title: "Connect",
            head: "Connect",
            text: "Press Connect. OBS asks nothing more. Your deck can then do this:",
            art: Some(Art::ObsKeys),
            next: "Connect",
            ..STEP
        },
    ],
};

/// The line under OBS' name. `stored` says whether a password is kept; without one, nothing
/// can be asked of OBS yet.
pub fn obs_line(on: bool, state: Option<ObsState>, stored: bool) -> String {
    if !stored {
        return OBS_NEEDS.to_string();
    }
    if !on {
        return OBS_OFF.to_string();
    }
    match state {
        Some(ObsState::Connected) => "Connected to OBS".to_string(),
        Some(ObsState::Closed) => "OBS is closed".to_string(),
        Some(ObsState::WrongPassword) => "The password is wrong".to_string(),
        Some(ObsState::LookingForIt) | Some(ObsState::Off) | None => "Looking for OBS".to_string(),
    }
}

/// The line under Docker's or Steam's name: off, what is missing, or what it does while on.
pub fn app_line(id: &str, on: bool, problem: Option<&str>) -> String {
    let (off, what) = match id {
        DOCKER => (
            "Off. Start and stop containers",
            "On. Start and stop containers",
        ),
        _ => ("Off. Start games", "On. Start games"),
    };
    if !on {
        return off.to_string();
    }
    problem.map_or_else(|| what.to_string(), str::to_string)
}

/// The line under the name of a row of this list; the links are read for it here.
pub fn line(id: &str, on: bool, apps: Option<&AppLinks>) -> String {
    match id {
        OBS => obs_line(
            on,
            apps.and_then(AppLinks::obs_state),
            password_stored(apps),
        ),
        _ => app_line(id, on, problem_of(id, apps).as_deref()),
    }
}

/// Whether OBS' password is kept. A dev host has no link: its pretended state says so.
pub fn password_stored(apps: Option<&AppLinks>) -> bool {
    apps.and_then(AppLinks::obs).map_or_else(
        || apps.and_then(AppLinks::obs_state).is_some(),
        |obs| obs.password_stored(),
    )
}

/// What the link of a program says is missing now, if anything.
pub fn problem_of(id: &str, apps: Option<&AppLinks>) -> Option<String> {
    let name = match id {
        DOCKER => AppName::Docker,
        STEAM => AppName::Steam,
        _ => return None,
    };
    apps?.get(name)?.problem().map(str::to_string)
}

/// The guards that keep the links of OBS, Docker, Steam and Discord reading while their rows or
/// sheets are open or they are switched on: the link connects, and the window can say so.
pub fn watching(
    apps: Option<&AppLinks>,
    listed: &[Listed],
    open: &[Option<&'static str>],
) -> Vec<WatcherGuard> {
    let Some(apps) = apps else {
        return Vec::new();
    };
    let wanted = |id: &'static str| {
        open.contains(&Some(id)) || listed.iter().any(|item| item.id == id && item.on)
    };
    [
        (OBS, AppName::Obs),
        (DOCKER, AppName::Docker),
        (STEAM, AppName::Steam),
        (DISCORD, AppName::Discord),
    ]
    .into_iter()
    .filter(|(id, _)| wanted(id))
    .filter_map(|(_, name)| apps.get(name))
    .map(|link| link.watch())
    .collect()
}

/// The open part of OBS, Docker or Steam.
pub fn show(ui: &mut Ui, apps: Option<&AppLinks>, id: &str, view: &mut ConnectionsView) {
    match id {
        OBS => {
            column::line(ui, OBS_WHAT, 15.0);
            ui.add_space(8.0);
            let stored = password_stored(apps);
            let set_up = Button {
                lit: !stored,
                tint: if stored { colors::SLATE } else { colors::BLUE },
                width: Width::Exact(ui.available_width(), 44.0),
                ..Button::new(
                    Id::NULL.with("connections-obs-guide"),
                    if stored { "Set it up again" } else { "Set up" },
                )
            };
            if key::button(ui, &set_up).acted {
                if stored {
                    view.obs_guide = Progress::default();
                }
                view.open_guide(Which::Obs);
            }
        }
        _ => {
            let what = if id == DOCKER {
                DOCKER_WHAT
            } else {
                STEAM_WHAT
            };
            column::line(ui, what, 15.0);
            if let Some(words) = problem_of(id, apps) {
                column::problem(ui, &words);
            }
        }
    }
    if let Some(note) = view.note.clone() {
        ui.add_space(6.0);
        column::problem(ui, &note);
    }
}

/// Whether the step's own condition holds: its blue key is lit. `kept` is a password that is
/// kept and not being changed.
fn lit(at: usize, typed: &str, kept: bool, looking: bool) -> bool {
    match at {
        PASSWORD => kept || typed.trim().chars().count() > 5,
        CONNECT => !looking,
        _ => true,
    }
}

/// What the last step says of a try: the box of what is wrong, with the step where it is put
/// right.
fn refusal(state: Option<ObsState>) -> Option<(&'static str, &'static str, usize)> {
    match state? {
        ObsState::Closed => Some((
            "OBS does not answer",
            "Is OBS open? Is **Enable WebSocket server** ticked, and did you press **Apply**?",
            SWITCH_ON,
        )),
        ObsState::WrongPassword => Some((
            "The password is wrong",
            "OBS answered, but it has another one. Copy it again.",
            PASSWORD,
        )),
        _ => None,
    }
}

/// The guide's sheet, and its end once OBS let the window in.
pub fn guide(
    ctx: &egui::Context,
    area: Rect,
    switch_on: &dyn Fn() -> Result<(), HandleError>,
    apps: Option<&AppLinks>,
    view: &mut ConnectionsView,
) -> Option<Go> {
    let link = apps.and_then(AppLinks::obs);
    let state = apps.and_then(AppLinks::obs_state);
    if view.obs_guide.connecting && state == Some(ObsState::Connected) {
        let end = guide::done(
            ctx,
            area,
            &GUIDE,
            "OBS is connected",
            "Make an OBS button",
            "A good first button is Scenes: up to four side by side, and the live one is lit.",
        );
        return view.end(end, None);
    }
    // The saved port is in the field once; a port typed stays in it.
    if !view.obs_port_loaded {
        view.obs_port_loaded = true;
        if let Some(obs) = &link {
            view.obs_port = obs.port().to_string();
        }
    }
    let stored = password_stored(apps);
    let mut progress = std::mem::take(&mut view.obs_guide);
    let at = progress.at;
    let looking =
        progress.connecting && matches!(state, Some(ObsState::LookingForIt | ObsState::Off) | None);
    let foot = Foot {
        lit: lit(
            at,
            &view.obs_password,
            stored && !view.obs_changing,
            looking,
        ),
        label: None,
        again: None,
    };
    let mut note = view.note.clone();
    let act = guide::sheet(
        ctx,
        area,
        &GUIDE,
        &mut progress,
        &foot,
        &mut |ui, slot, p| {
            if slot != Slot::Extra {
                return;
            }
            match at {
                1 => guide::note(
                    ui,
                    "Not in the list? Then OBS is older than version 28. Update it first.",
                ),
                PASSWORD => password_field(ui, p, view, stored),
                CONNECT if looking => {
                    if guide::waiting(ui, "Looking for OBS", true) {
                        p.connecting = false;
                    }
                }
                // A wrong password is known also before Connect is pressed again.
                CONNECT if p.connecting || state == Some(ObsState::WrongPassword) => {
                    if let Some((title, words, step)) = refusal(state)
                        && guide::refused(ui, title, words, &format!("Go to step {step}"))
                    {
                        p.go(step);
                        // A wrong password is typed anew: its field, not "Saved".
                        view.obs_changing |= step == PASSWORD;
                    }
                }
                _ => {}
            }
            if let Some(note) = &note {
                guide::say(ui, note);
            }
        },
    );
    match act {
        Act::Stay | Act::Again => {}
        Act::Close => view.guide = None,
        Act::Go(step) => progress.go(step),
        Act::Back => progress.go(at.saturating_sub(1)),
        Act::Next if at == CONNECT => {
            if !looking {
                connect(switch_on, apps, &mut progress, view);
                note = view.note.clone();
            }
        }
        Act::Next => progress.next(GUIDE.steps.len()),
    }
    view.note = if progress.at == at || at == CONNECT {
        note
    } else {
        None
    };
    view.obs_guide = progress;
    None
}

/// Step 3: the password, or "Saved" with Change while one is kept; and the port.
fn password_field(ui: &mut Ui, progress: &mut Progress, view: &mut ConnectionsView, stored: bool) {
    if stored && !view.obs_changing {
        ui.horizontal(|ui| {
            guide::note(ui, "Saved. It is never shown again.");
            if guide::button(ui, "obs-change", "Change", None, false) {
                view.obs_changing = true;
            }
        });
    } else {
        let typed = view.obs_password.trim().chars().count();
        let input = guide::Input {
            id: Id::NULL.with("connections-obs-password"),
            name: "Server Password",
            example: "Paste it here",
            right: typed > 5,
            wrong: if typed > 0 && typed <= 5 {
                "That is too short. OBS uses 6 letters or more."
            } else {
                ""
            },
        };
        let response = guide::field(ui, &input, &mut view.obs_password, Shows::Dots);
        if std::mem::take(&mut progress.focus) {
            response.request_focus();
        }
    }
    if view.obs_port_open {
        let input = guide::Input {
            id: Id::NULL.with("connections-obs-port"),
            name: "Server Port",
            example: "4455",
            right: false,
            wrong: "",
        };
        guide::field(ui, &input, &mut view.obs_port, Shows::All);
    } else {
        let port = match view.obs_port.trim() {
            "" => "4455",
            typed => typed,
        };
        let words = format!("Server Port: **{port}**. Does OBS show another number?");
        let words = |ui: &mut Ui| guide::note(ui, &words);
        if guide::line_with_button(ui, words, "obs-port", "Change it", None, false) {
            view.obs_port_open = true;
        }
    }
}

/// Connect: with the password missing it opens its step; else the port and the password are
/// saved, OBS is switched on and tried at once.
fn connect(
    switch_on: &dyn Fn() -> Result<(), HandleError>,
    apps: Option<&AppLinks>,
    progress: &mut Progress,
    view: &mut ConnectionsView,
) {
    let kept = password_stored(apps) && !view.obs_changing;
    let port = match view.obs_port.trim() {
        "" => None,
        typed => match typed.parse::<NonZeroU16>() {
            Ok(port) => Some(port),
            Err(_) => {
                view.note = Some(PORT_LEFT.to_string());
                view.obs_port_open = true;
                return progress.go(PASSWORD);
            }
        },
    };
    if view.obs_password.trim().is_empty() && !kept {
        view.note = Some(PASSWORD_LEFT.to_string());
        return progress.go(PASSWORD);
    }
    // The password leaves the window's memory whatever the answer is.
    let typed = std::mem::take(&mut view.obs_password);
    view.note = match apps.and_then(AppLinks::obs) {
        None => Some(TEST_SAVES_NOTHING.to_string()),
        Some(obs) => {
            let saved = port
                .filter(|port| port.get() != obs.port())
                .map_or(Ok(()), |port| obs.set_port(port).map_err(|_| PORT_FAILED))
                .and_then(|()| match typed.trim() {
                    "" => Ok(()),
                    typed => obs.set_password(typed).map_err(|_| PASSWORD_FAILED),
                });
            match saved {
                Err(words) => Some(words.to_string()),
                Ok(()) => switch_on()
                    .err()
                    .map(|error| words::change_error(&error).to_string()),
            }
        }
    };
    if view.note.is_none() {
        view.obs_changing = false;
        progress.connecting = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use deck_host::apps::pretend::PretendApp;
    use std::sync::Arc;

    #[test]
    fn a_wanted_link_is_watched_once_over_frames_and_let_go_when_not() {
        let mut apps = AppLinks::default();
        let obs = Arc::new(PretendApp::new(AppName::Obs));
        apps.register(AppName::Obs, obs.clone());
        let mut view = ConnectionsView::default();
        for _ in 0..5 {
            view.watch = watching(Some(&apps), &[], &[Some(OBS), None]);
            assert_eq!(obs.watchers(), 1);
        }
        view.watch = watching(Some(&apps), &[], &[Some(DOCKER)]);
        assert_eq!(obs.watchers(), 0, "another section is shown");
        view.watch = watching(Some(&apps), &[], &[None]);
        assert_eq!(obs.watchers(), 0, "no row is open");
        assert!(view.watch.is_empty());
    }

    #[test]
    fn obs_says_off_then_what_is_missing_then_its_state() {
        assert_eq!(obs_line(false, None, false), OBS_NEEDS);
        assert_eq!(obs_line(true, None, false), OBS_NEEDS);
        assert_eq!(obs_line(false, None, true), OBS_OFF);
        assert_eq!(
            obs_line(true, Some(ObsState::Closed), true),
            "OBS is closed"
        );
        assert_eq!(
            obs_line(true, Some(ObsState::WrongPassword), true),
            "The password is wrong"
        );
        assert_eq!(
            obs_line(true, Some(ObsState::Connected), true),
            "Connected to OBS"
        );
        assert_eq!(
            obs_line(true, Some(ObsState::LookingForIt), true),
            "Looking for OBS"
        );
    }

    #[test]
    fn docker_and_steam_say_what_they_do_or_what_is_missing() {
        assert_eq!(
            app_line(DOCKER, false, None),
            "Off. Start and stop containers"
        );
        assert_eq!(
            app_line(DOCKER, true, None),
            "On. Start and stop containers"
        );
        assert_eq!(
            app_line(DOCKER, true, Some("Docker is not running.")),
            "Docker is not running."
        );
        assert_eq!(app_line(STEAM, false, None), "Off. Start games");
        assert_eq!(
            app_line(STEAM, true, Some("Steam is not installed.")),
            "Steam is not installed."
        );
    }

    #[test]
    fn each_refusal_of_obs_leads_to_the_step_where_it_is_put_right() {
        assert_eq!(
            refusal(Some(ObsState::Closed)).map(|r| r.2),
            Some(SWITCH_ON)
        );
        assert_eq!(
            refusal(Some(ObsState::WrongPassword)).map(|r| r.2),
            Some(PASSWORD)
        );
        assert_eq!(refusal(Some(ObsState::Connected)), None);
        assert_eq!(refusal(Some(ObsState::LookingForIt)), None);
    }

    #[test]
    fn the_password_step_is_lit_with_six_letters_or_a_kept_password() {
        assert!(!lit(PASSWORD, "12345", false, false));
        assert!(lit(PASSWORD, "123456", false, false));
        assert!(lit(PASSWORD, "", true, false));
        assert!(lit(1, "", false, false));
        assert!(!lit(CONNECT, "", true, true));
    }

    #[test]
    fn connect_without_a_password_or_with_a_wrong_port_opens_that_step() {
        let mut view = ConnectionsView::default();
        let mut progress = Progress::default();
        connect(&|| Ok(()), None, &mut progress, &mut view);
        assert_eq!(progress.at, PASSWORD);
        assert_eq!(view.note.as_deref(), Some(PASSWORD_LEFT));
        view.obs_password = "fake-password".into();
        view.obs_port = "70000".into();
        connect(&|| Ok(()), None, &mut progress, &mut view);
        assert_eq!(view.note.as_deref(), Some(PORT_LEFT));
        assert_eq!(view.obs_password, "fake-password", "nothing was saved");
        view.obs_port = "4455".into();
        connect(&|| Ok(()), None, &mut progress, &mut view);
        assert_eq!(view.note.as_deref(), Some(TEST_SAVES_NOTHING));
        assert!(view.obs_password.is_empty(), "the password left the window");
    }
}
