//! The one-page sheets of a program that is not on this PC, or does not answer: what it is for
//! in one sentence, its download page, and "I have it now". The page goes once the row lacks
//! nothing; its address is opened only by a press.

use deck_host::apps::AppLinks;
use deck_host::apps::{docker, steam};
use deck_host::connections::handle::Handle;
use deck_host::connections::{DOCKER, STEAM};
use eframe::egui::{self, Rect};

use super::guide::{self, Act, Foot, Get, Guide, Progress, STEP, Slot, Step, Which};
use super::sign_in::open_address;
use super::{ConnectionsView, others};
use crate::look::colors;

const LOOKING: &str = "DrawerDeck looks again. This can take half a minute.";
const BROWSER_FAILED: &str = "The browser did not open.";
const OFFER: &str = "Download it from its own page and install it like any program.";
const PAGE_BUTTON: &str = "Open the download page";
const HAVE_IT: &str = "I have it now";
const LOOK_AGAIN: &str = "Look again";

#[cfg(windows)]
const START_DOCKER: &str = "Docker is not running. Start Docker Desktop.";
#[cfg(not(windows))]
const START_DOCKER: &str = docker::NOT_RUNNING;

macro_rules! one_page {
    ($name:literal, $about:literal, $picture:literal, $tint:ident, $title:literal, $head:literal, $text:expr, $next:ident) => {
        Guide {
            name: $name,
            about: $about,
            picture: $picture,
            tint: colors::$tint,
            groups: &[("", 1)],
            steps: &[Step {
                title: $title,
                head: $head,
                text: $text,
                next: $next,
                ..STEP
            }],
        }
    };
}

const DOCKER_PAGE: Guide = one_page!(
    "Docker",
    "Not on this PC",
    "cube",
    BLUE,
    "Get Docker",
    "Get Docker",
    "Docker runs programs in containers, and DrawerDeck starts and stops them from your deck.",
    HAVE_IT
);
const DOCKER_STOPPED: Guide = one_page!(
    "Docker",
    "Not running",
    "cube",
    BLUE,
    "Start Docker",
    "Start Docker",
    START_DOCKER,
    LOOK_AGAIN
);
const DOCKER_RIGHTS: Guide = one_page!(
    "Docker",
    "Not allowed yet",
    "cube",
    BLUE,
    "Get the right",
    "You may not use Docker yet",
    "Docker answers only to users who have the right to use it. Docker's own pages say how to get it.",
    LOOK_AGAIN
);
const STEAM_PAGE: Guide = one_page!(
    "Steam",
    "Not on this PC",
    "steam-logo",
    CYAN_TINT,
    "Get Steam",
    "Get Steam",
    "Steam holds your games, and DrawerDeck starts them from your deck.",
    HAVE_IT
);
const CLAUDE_PAGE: Guide = one_page!(
    "Claude Code",
    "Not on this PC",
    "asterisk",
    CORAL,
    "Get Claude Code",
    "Get Claude Code",
    "Claude Code is an AI program for code: your devices hear when it is done, and can answer it.",
    HAVE_IT
);
const CODEX_PAGE: Guide = one_page!(
    "Codex",
    "Not on this PC",
    "brain",
    GREEN,
    "Get Codex",
    "Get Codex",
    "Codex is an AI program for code: your devices hear when it is done, and can answer it.",
    HAVE_IT
);
const OPENCODE_PAGE: Guide = one_page!(
    "OpenCode",
    "Not on this PC",
    "code",
    CYAN_TINT,
    "Get OpenCode",
    "Get OpenCode",
    "OpenCode is an AI program for code: your devices hear when it is done, and can answer it.",
    HAVE_IT
);
const ANTIGRAVITY_PAGE: Guide = one_page!(
    "Antigravity",
    "Not on this PC",
    "planet",
    VIOLET,
    "Get Antigravity",
    "Get Antigravity",
    "Antigravity is an AI program for code: your devices hear when a chat is done.",
    HAVE_IT
);

pub fn page(get: Get) -> &'static Guide {
    match get {
        Get::Docker => &DOCKER_PAGE,
        Get::DockerStopped => &DOCKER_STOPPED,
        Get::DockerRights => &DOCKER_RIGHTS,
        Get::Steam => &STEAM_PAGE,
        Get::Claude => &CLAUDE_PAGE,
        Get::Codex => &CODEX_PAGE,
        Get::OpenCode => &OPENCODE_PAGE,
        Get::Antigravity => &ANTIGRAVITY_PAGE,
    }
}

/// The page its button opens; None where there is nothing to download.
pub fn address(get: Get) -> Option<&'static str> {
    Some(match get {
        Get::Docker | Get::DockerRights => "https://docs.docker.com/get-started/get-docker",
        Get::Steam => "https://store.steampowered.com/about",
        Get::Claude => "https://claude.com/product/claude-code",
        Get::Codex => "https://openai.com/codex",
        Get::OpenCode => "https://opencode.ai",
        Get::Antigravity => "https://antigravity.google",
        Get::DockerStopped => return None,
    })
}

/// What the row `id` lacks before it can work: `found` is whether an AI program is on this PC,
/// `problem` what an app's link says is missing.
pub fn missing(id: &str, found: Option<bool>, problem: Option<&str>) -> Option<Get> {
    let ai = match id {
        "Claude Code" => Some(Get::Claude),
        "Codex" => Some(Get::Codex),
        "OpenCode" => Some(Get::OpenCode),
        "Antigravity" => Some(Get::Antigravity),
        _ => None,
    };
    if ai.is_some() {
        return ai.filter(|_| found == Some(false));
    }
    match (id, problem?) {
        (DOCKER, docker::NOT_INSTALLED) => Some(Get::Docker),
        (DOCKER, docker::NOT_RUNNING) => Some(Get::DockerStopped),
        (DOCKER, docker::NO_RIGHT) => Some(Get::DockerRights),
        (STEAM, steam::NOT_INSTALLED) => Some(Get::Steam),
        _ => None,
    }
}

/// The row a page belongs to.
pub fn row(get: Get) -> &'static str {
    match get {
        Get::Docker | Get::DockerStopped | Get::DockerRights => DOCKER,
        Get::Steam => STEAM,
        Get::Claude => "Claude Code",
        Get::Codex => "Codex",
        Get::OpenCode => "OpenCode",
        Get::Antigravity => "Antigravity",
    }
}

/// The sheet of `get`. It follows what the row lacks, and closes when it lacks nothing.
pub fn show(
    ctx: &egui::Context,
    area: Rect,
    handle: &Handle,
    apps: Option<&AppLinks>,
    get: Get,
    view: &mut ConnectionsView,
) {
    let id = row(get);
    let found = handle
        .programs()
        .into_iter()
        .find(|program| program.name == id)
        .and_then(|program| program.found);
    let problem = others::problem_of(id, apps);
    let now = missing(id, found, problem.as_deref());
    if now != Some(get) {
        view.guide = now.map(Which::Get);
        view.get_looking = false;
        ctx.request_repaint();
        return;
    }
    let guide = page(get);
    let mut progress = Progress {
        focus: std::mem::take(&mut view.get_focus),
        ..Default::default()
    };
    let foot = Foot {
        lit: true,
        label: None,
        again: None,
    };
    let looking = view.get_looking;
    let mut note = view.note.clone();
    let act = guide::sheet(
        ctx,
        area,
        guide,
        &mut progress,
        &foot,
        &mut |ui, slot, _| {
            if slot != Slot::Extra {
                return;
            }
            if let Some(address) = address(get) {
                let (words, button) = if get == Get::DockerRights {
                    ("Then log out and in again.", "Open Docker's pages")
                } else {
                    (OFFER, PAGE_BUTTON)
                };
                if guide::offer(ui, words, button) {
                    note = (!open_address(address)).then(|| BROWSER_FAILED.to_string());
                }
            }
            if looking {
                guide::waiting(ui, LOOKING, false);
            }
            if let Some(note) = &note {
                guide::say(ui, note);
            }
        },
    );
    view.note = note;
    match act {
        Act::Close => view.guide = None,
        Act::Next => view.get_looking = true,
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Get; 8] = [
        Get::Docker,
        Get::DockerStopped,
        Get::DockerRights,
        Get::Steam,
        Get::Claude,
        Get::Codex,
        Get::OpenCode,
        Get::Antigravity,
    ];

    #[test]
    fn each_page_belongs_to_a_row_and_is_what_that_row_lacks() {
        for get in ALL {
            let id = row(get);
            let problem = match get {
                Get::Docker => Some(docker::NOT_INSTALLED),
                Get::DockerStopped => Some(docker::NOT_RUNNING),
                Get::DockerRights => Some(docker::NO_RIGHT),
                Get::Steam => Some(steam::NOT_INSTALLED),
                _ => None,
            };
            assert_eq!(missing(id, Some(false), problem), Some(get));
        }
        assert_eq!(missing("Codex", Some(true), None), None);
        assert_eq!(missing("Codex", None, None), None);
        assert_eq!(missing(DOCKER, None, None), None);
    }

    #[test]
    fn the_download_pages_are_the_programs_own_and_start_docker_has_none() {
        for get in ALL {
            match address(get) {
                Some(address) => assert!(address.starts_with("https://"), "{address}"),
                None => assert_eq!(get, Get::DockerStopped),
            }
        }
    }
}
