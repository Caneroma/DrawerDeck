//! The rows of OBS, Docker and Steam in the Connections list: the line under each name, and the
//! open part. OBS: the port (a field; empty keeps the one OBS has), the password, which is never
//! shown again once saved ("Saved", then Change), and the sentence where to switch OBS' server on.
//! Docker and Steam: what is missing on this PC, as one plain sentence, else what they do.
//! The links are read only while the row is open or switched on, so nothing is asked of them
//! while nobody needs it.

use std::num::NonZeroU16;

use deck_host::apps::obs::ObsState;
use deck_host::apps::{AppLinks, AppName};
use deck_host::connections::handle::Listed;
use deck_host::connections::{DISCORD, DOCKER, OBS, STEAM};
use deck_host::watchers::WatcherGuard;
use eframe::egui::{Id, Ui};

use super::ConnectionsView;
use super::column;
use crate::look::colors;
use crate::look::field;
use crate::look::key::{self, Button, Width};

/// The sentence where OBS' own server is switched on.
const OBS_SWITCH: &str = "In OBS: Tools, WebSocket Server Settings, switch it on.";
const OBS_OFF: &str = "Off. Scenes, recording and sound in OBS";
const DOCKER_WHAT: &str = "Start and stop containers. Stopping asks first.";
const STEAM_WHAT: &str = "DrawerDeck only reads Steam's list on this PC.";
const PORT_LEFT: &str = "The port is a number from 1 to 65535.";
const PASSWORD_LEFT: &str = "Type the password first.";
const PASSWORD_FAILED: &str = "The password could not be saved.";
const TEST_SAVES_NOTHING: &str = "This test window saves nothing.";

/// The line under OBS' name. `stored` says whether a password is kept; without one, nothing
/// can be asked of OBS yet.
pub fn obs_line(on: bool, state: Option<ObsState>, stored: bool) -> String {
    if !on {
        return OBS_OFF.to_string();
    }
    if !stored {
        return "Not connected. OBS needs its password.".to_string();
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
        OBS => {
            let state = apps.and_then(AppLinks::obs_state);
            let stored = apps
                .and_then(AppLinks::obs)
                .map_or(state.is_some(), |obs| obs.password_stored());
            obs_line(on, state, stored)
        }
        _ => app_line(id, on, problem_of(id, apps).as_deref()),
    }
}

/// What the link of a program says is missing now, if anything.
fn problem_of(id: &str, apps: Option<&AppLinks>) -> Option<String> {
    let name = match id {
        DOCKER => AppName::Docker,
        STEAM => AppName::Steam,
        _ => return None,
    };
    apps?.get(name)?.problem().map(str::to_string)
}

/// The guards that keep the links of OBS, Docker, Steam and Discord reading while their rows are
/// open or switched on: the link connects, and the row can say so.
pub fn watching(
    apps: Option<&AppLinks>,
    listed: &[Listed],
    open: Option<&'static str>,
) -> Vec<WatcherGuard> {
    let Some(apps) = apps else {
        return Vec::new();
    };
    let wanted =
        |id: &'static str| open == Some(id) || listed.iter().any(|item| item.id == id && item.on);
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
        OBS => obs(ui, apps, view),
        DOCKER => {
            column::line(ui, DOCKER_WHAT, 13.0);
            if let Some(words) = problem_of(id, apps) {
                column::problem(ui, &words);
            }
        }
        _ => {
            column::line(ui, STEAM_WHAT, 13.0);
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

/// OBS' part: the switch sentence, the port, and the password (never shown; Saved and Change).
/// On a dev host there is no OBS link: the form is drawn, and nothing is saved.
fn obs(ui: &mut Ui, apps: Option<&AppLinks>, view: &mut ConnectionsView) {
    column::line(ui, OBS_SWITCH, 13.0);
    let link = apps.and_then(AppLinks::obs);
    // The saved port is in the field once; a port typed and saved stays in it.
    if !view.obs_port_loaded {
        view.obs_port_loaded = true;
        if let Some(obs) = &link {
            view.obs_port = obs.port().to_string();
        }
    }
    let stored = link.as_ref().map_or_else(
        || apps.and_then(AppLinks::obs_state).is_some(),
        |obs| obs.password_stored(),
    );
    column::heading(ui, "Port");
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        field::field_on_part(
            ui,
            Id::NULL.with("connections-obs-port"),
            &mut view.obs_port,
            "4455",
            "Port, 4455 unless OBS says another",
            ui.available_width() - 100.0,
        );
        let save = Button {
            width: Width::Exact(92.0, 48.0),
            ..Button::new(Id::NULL.with("connections-obs-port-save"), "Save")
        };
        if key::button(ui, &save).acted {
            let typed = view.obs_port.trim().to_string();
            view.note = match typed.parse::<NonZeroU16>() {
                Ok(port) => {
                    view.obs_port = port.to_string();
                    match &link {
                        Some(obs) => obs
                            .set_port(port)
                            .err()
                            .map(|_| "The port could not be saved.".to_string()),
                        None => Some(TEST_SAVES_NOTHING.to_string()),
                    }
                }
                Err(_) if typed.is_empty() => None,
                Err(_) => Some(PORT_LEFT.to_string()),
            };
        }
    });
    column::heading(ui, "Password");
    if stored && !view.obs_changing {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            column::line(ui, "Saved. It is never shown again.", 13.0);
            let change = Button {
                width: Width::Exact(92.0, 40.0),
                ..Button::new(Id::NULL.with("connections-obs-change"), "Change")
            };
            if key::button(ui, &change).acted {
                view.obs_changing = true;
            }
        });
        return;
    }
    field::secret_field_on_part(
        ui,
        Id::NULL.with("connections-obs-password"),
        &mut view.obs_password,
        "Paste the password",
        "Paste the password",
        ui.available_width(),
        true,
    );
    ui.add_space(8.0);
    let connect = Button {
        lit: true,
        tint: colors::BLUE,
        width: Width::Exact(ui.available_width(), 44.0),
        ..Button::new(Id::NULL.with("connections-obs-connect"), "Save password")
    };
    if key::button(ui, &connect).acted {
        // The password leaves the window's memory whatever the answer is.
        let typed = std::mem::take(&mut view.obs_password);
        view.note = if typed.trim().is_empty() {
            Some(PASSWORD_LEFT.to_string())
        } else {
            match &link {
                None => Some(TEST_SAVES_NOTHING.to_string()),
                Some(obs) => match obs.set_password(typed.trim()) {
                    Ok(()) => {
                        view.obs_changing = false;
                        None
                    }
                    Err(_) => Some(PASSWORD_FAILED.to_string()),
                },
            }
        };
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
            view.watch = watching(Some(&apps), &[], Some(OBS));
            assert_eq!(obs.watchers(), 1);
        }
        view.watch = watching(Some(&apps), &[], Some(DOCKER));
        assert_eq!(obs.watchers(), 0, "another section is shown");
        view.watch = watching(Some(&apps), &[], None);
        assert_eq!(obs.watchers(), 0, "no row is open");
        assert!(view.watch.is_empty());
    }

    #[test]
    fn obs_says_off_then_what_is_missing_then_its_state() {
        assert_eq!(obs_line(false, None, false), OBS_OFF);
        assert_eq!(
            obs_line(true, None, false),
            "Not connected. OBS needs its password."
        );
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
}
