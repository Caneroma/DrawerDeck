//! The notices on top of the open section: which one shows, what it says and what
//! its buttons do. One notice shows at
//! a time, in the order of `ORDER`. "Later" hides a notice until the next start; a
//! notice goes by itself when its reason is gone.

use std::path::Path;
use std::process::{Command, Stdio};

use deck_host::health::{HealthCheck, HealthFix, HealthStatus};

use crate::checks::FixState;
use crate::host::HostInfo;
use crate::look::colors::{AMBER, BLUE, CORAL, GREEN, SLATE};
use crate::look::notice::{Action, Notice};
use crate::update_ui::UiAction;
use crate::update_words::BarView;

/// The notices, most important first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Closing the window only hides it: shown once, the first time it happens.
    KeptRunning,
    NoNetwork,
    OnlyThisPc,
    Firewall,
    Permission,
    /// A newer version, or its download, install or failure.
    Update,
    /// An AI chat program's chats can be answered from a device, and none can yet: once, after the rest.
    AnswerOffer,
}

pub const ORDER: [Kind; 7] = [
    Kind::KeptRunning,
    Kind::NoNetwork,
    Kind::OnlyThisPc,
    Kind::Firewall,
    Kind::Permission,
    Kind::Update,
    Kind::AnswerOffer,
];

/// The AI chat programs a device can answer, in the order the answer offer looks at them.
pub const ANSWER_PROGRAMS: [&str; 3] = ["Claude Code", "OpenCode", "Codex"];

/// The program the answer offer is for: the first of `ANSWER_PROGRAMS` that `is_on` says is on, or None.
pub fn offer_program(is_on: impl Fn(&str) -> bool) -> Option<&'static str> {
    ANSWER_PROGRAMS.into_iter().find(|name| is_on(name))
}

/// The offer to let a device answer an AI chat: whether only tablets are paired (the words then
/// say "tablet"), and the program that Show me opens (the first of Claude Code, OpenCode and Codex that is on).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AnswerOffer {
    pub tablets_only: bool,
    pub program: &'static str,
}

/// What is wrong right now.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Facts {
    /// The window was hidden by its close button and the notice was not read yet.
    pub kept_running: bool,
    pub no_network: bool,
    pub only_this_pc: bool,
    /// The firewall command to copy, when a firewall may block phones.
    pub firewall: Option<String>,
    /// The touchpad and keyboard need the permission.
    pub permission: bool,
    /// The update bar, for the states that have one.
    pub update: Option<BarView>,
    /// The offer to let a device answer an AI chat, when it is due.
    pub answer_offer: Option<AnswerOffer>,
}

/// The first notice in `ORDER` that is wrong and not hidden by "Later".
pub fn shown(facts: &Facts, later: &[Kind]) -> Option<Kind> {
    ORDER.into_iter().find(|kind| {
        !later.contains(kind)
            && match kind {
                Kind::KeptRunning => facts.kept_running,
                Kind::NoNetwork => facts.no_network,
                Kind::OnlyThisPc => facts.only_this_pc,
                Kind::Firewall => facts.firewall.is_some(),
                Kind::Permission => facts.permission,
                Kind::Update => facts.update.is_some(),
                Kind::AnswerOffer => facts.answer_offer.is_some(),
            }
    })
}

/// The buttons of a notice, in the order they are drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    Later,
    OpenFolder,
    Allow,
    TryAgain,
    /// OK on the notice that closing only hides the window.
    Ok,
    /// The offer to answer from a device: not now, or show the switch in the window.
    NotNow,
    ShowMe,
    /// One of the update's buttons.
    Update(UiAction),
}

pub fn choices(kind: Kind, facts: &Facts, fix: &FixState) -> Vec<Choice> {
    match (kind, fix) {
        (Kind::KeptRunning, _) => vec![Choice::Ok],
        (Kind::NoNetwork, _) => vec![],
        (Kind::OnlyThisPc, _) => vec![Choice::OpenFolder],
        (Kind::Firewall, _) => vec![Choice::Later],
        (Kind::Permission, FixState::Idle) => vec![Choice::Later, Choice::Allow],
        (Kind::Permission, FixState::Cancelled) => vec![Choice::Later, Choice::TryAgain],
        (Kind::Permission, FixState::Failed(_)) => vec![Choice::Later],
        (Kind::Permission, _) => vec![],
        (Kind::AnswerOffer, _) => vec![Choice::NotNow, Choice::ShowMe],
        (Kind::Update, _) => facts.update.as_ref().map_or_else(Vec::new, |bar| {
            let later = bar.later.then_some(Choice::Later);
            later
                .into_iter()
                .chain(bar.steps.iter().map(|step| Choice::Update(step.action)))
                .collect()
        }),
    }
}

/// The line to paste in a terminal when the PC cannot ask for the permission. It
/// writes the same two files as `FIXED_SCRIPT` in `deck_host::health`, and asks for
/// a restart instead of loading the driver itself.
pub const MANUAL_COMMAND: &str = "echo 'KERNEL==\"uinput\", SUBSYSTEM==\"misc\", TAG+=\"uaccess\", OPTIONS+=\"static_node=uinput\"' | sudo tee /etc/udev/rules.d/70-deck-uinput.rules && echo 'uinput' | sudo tee /etc/modules-load.d/deck-uinput.conf";

/// Builds what `kind` shows now. `copied` is true for a moment after Copy.
pub fn build(kind: Kind, facts: &Facts, fix: &FixState, copied: bool) -> Notice {
    match kind {
        Kind::Update => return update_notice(facts.update.as_ref()),
        Kind::AnswerOffer => {
            let offer = facts.answer_offer.unwrap_or(AnswerOffer {
                tablets_only: false,
                program: "Claude Code",
            });
            return Notice {
                logo: Some(offer.program),
                picture: "asterisk",
                colour: CORAL.bright,
                title: if offer.tablets_only {
                    "You can answer your AI chats from your tablet".to_string()
                } else {
                    "You can answer your AI chats from your phone".to_string()
                },
                line: "It is off. You choose which devices may do it.".to_string(),
                command: None,
                meter: None,
                copied: false,
                buttons: choices(kind, facts, fix).into_iter().map(action).collect(),
            };
        }
        Kind::KeptRunning => {
            return Notice {
                logo: None,
                picture: "desktop-tower",
                colour: BLUE.bright,
                title: "DrawerDeck kept running".to_string(),
                line: "Closing the window only hides it. Quit is at the bottom left.".to_string(),
                command: None,
                meter: None,
                copied: false,
                buttons: vec![action(Choice::Ok)],
            };
        }
        _ => {}
    }
    let (picture, title, line, command) = match kind {
        Kind::NoNetwork => (
            "wifi-slash",
            "This PC is not on a network".to_string(),
            "Connect it to your Wi-Fi or a cable.".to_string(),
            None,
        ),
        Kind::OnlyThisPc => (
            "warning",
            "Only this PC can connect".to_string(),
            "It is set that way in the file config.toml. Take out the line that starts with \"bind\", then start DrawerDeck again.".to_string(),
            None,
        ),
        Kind::Firewall => (
            "warning",
            "The firewall may keep your phone out".to_string(),
            "Open a terminal, paste this line and press Enter. You do this once.".to_string(),
            facts.firewall.clone(),
        ),
        Kind::KeptRunning | Kind::Update | Kind::AnswerOffer => unreachable!("built above"),
        Kind::Permission => match fix {
            FixState::WaitingForPermission => (
                "cursor-click",
                "Now type your password on this PC".to_string(),
                "The question may be behind this window.".to_string(),
                None,
            ),
            FixState::Cancelled => (
                "cursor-click",
                "Nothing was changed".to_string(),
                "The touchpad and keyboard still need your permission.".to_string(),
                None,
            ),
            FixState::Failed(_) => (
                "cursor-click",
                "This PC cannot ask you by itself".to_string(),
                "Open a terminal, paste this line and press Enter. Then restart the PC.".to_string(),
                Some(MANUAL_COMMAND.to_string()),
            ),
            _ => (
                "cursor-click",
                "The touchpad and keyboard need your permission".to_string(),
                "Your PC asks for your password once. Then DrawerDeck starts again by itself.".to_string(),
                None,
            ),
        },
    };
    let buttons = choices(kind, facts, fix).into_iter().map(action).collect();
    Notice {
        logo: None,
        picture,
        colour: AMBER.bright,
        title,
        line,
        copied: copied && command.is_some(),
        command,
        meter: None,
        buttons,
    }
}

/// The update's notice: its picture and words, Later when offered, and its buttons.
fn update_notice(bar: Option<&BarView>) -> Notice {
    let Some(bar) = bar else {
        return Notice {
            logo: None,
            picture: "sparkle",
            colour: BLUE.bright,
            title: String::new(),
            line: String::new(),
            command: None,
            meter: None,
            copied: false,
            buttons: Vec::new(),
        };
    };
    let later = bar.later.then(|| action(Choice::Later));
    let steps = bar.steps.iter().map(|step| Action {
        words: step.words,
        tint: step.tint,
        lit: step.lit,
    });
    Notice {
        logo: None,
        picture: bar.picture,
        colour: bar.tint.bright,
        title: bar.title.clone(),
        line: bar.line.clone(),
        command: None,
        meter: bar.meter,
        copied: false,
        buttons: later.into_iter().chain(steps).collect(),
    }
}

/// The button on the notice for a choice. The update's buttons are built from their steps.
fn action(choice: Choice) -> Action {
    match choice {
        Choice::Ok => Action {
            words: "OK",
            tint: BLUE,
            lit: true,
        },
        Choice::Update(_) => unreachable!("update buttons come from their steps"),
        Choice::Later => Action {
            words: "Later",
            tint: SLATE,
            lit: false,
        },
        Choice::NotNow => Action {
            words: "Not now",
            tint: SLATE,
            lit: false,
        },
        Choice::ShowMe => Action {
            words: "Show me",
            tint: BLUE,
            lit: true,
        },
        Choice::OpenFolder => Action {
            words: "Open the folder",
            tint: SLATE,
            lit: false,
        },
        Choice::Allow => Action {
            words: "Allow",
            tint: GREEN,
            lit: true,
        },
        Choice::TryAgain => Action {
            words: "Try again",
            tint: GREEN,
            lit: true,
        },
    }
}

/// The facts of the window: from the host's start, the health checks, the
/// permission step and whether a phone is paired. In a debug build
/// `OPEN_DECK_NOTICES_FAKE` lists the notices to show (`no-network`, `only-this-pc`,
/// `firewall`, `permission`, `kept-running`), so each can be looked at on a PC that
/// has none of them.
pub fn facts(info: &HostInfo, checks: &[HealthCheck], fix: &FixState, has_device: bool) -> Facts {
    let mut facts = facts_of(
        info.addresses.is_empty(),
        info.bind_is_loopback,
        info.dev,
        checks,
        fix,
        has_device,
    );
    apply_fake(&mut facts);
    facts
}

/// The facts from what the window knows: no LAN address, a loopback listener,
/// development mode, the checks, the permission step and whether a phone is paired.
fn facts_of(
    no_address: bool,
    loopback: bool,
    dev: bool,
    checks: &[HealthCheck],
    fix: &FixState,
    has_device: bool,
) -> Facts {
    // A paired phone has reached the PC through the firewall, so the warning is moot.
    let firewall = if has_device {
        None
    } else {
        checks
            .iter()
            .find_map(|check| match (check.id, check.status, &check.fix) {
                ("firewall", HealthStatus::Warn, Some(HealthFix::CopyCommand(command))) => {
                    Some(command.clone())
                }
                _ => None,
            })
    };
    let input_action = checks
        .iter()
        .any(|check| check.id == "input" && check.status == HealthStatus::Action);
    let restarting = matches!(fix, FixState::Restarting | FixState::Succeeded);
    Facts {
        no_network: no_address && !loopback && !dev,
        only_this_pc: loopback && !dev,
        firewall,
        permission: input_action && !restarting,
        ..Facts::default()
    }
}

#[cfg(debug_assertions)]
fn apply_fake(facts: &mut Facts) {
    let Some(list) = std::env::var("OPEN_DECK_NOTICES_FAKE").ok() else {
        return;
    };
    for name in list.split(',').map(str::trim) {
        match name {
            "no-network" => facts.no_network = true,
            "only-this-pc" => facts.only_this_pc = true,
            "firewall" => {
                facts.firewall = Some("sudo ufw allow 47653/tcp".to_string());
            }
            "permission" => facts.permission = true,
            "kept-running" => facts.kept_running = true,
            _ => {}
        }
    }
}

#[cfg(not(debug_assertions))]
fn apply_fake(_facts: &mut Facts) {}

/// In a debug build the permission step that `OPEN_DECK_NOTICES_FAKE` names
/// (`permission-waiting`, `permission-cancelled`, `permission-cannot-ask`), so each
/// picture of the step can be looked at. Otherwise the step is the real one.
#[cfg(debug_assertions)]
pub fn fake_step(actual: FixState) -> FixState {
    let Some(list) = std::env::var("OPEN_DECK_NOTICES_FAKE").ok() else {
        return actual;
    };
    for name in list.split(',').map(str::trim) {
        match name {
            "permission-waiting" => return FixState::WaitingForPermission,
            "permission-cancelled" => return FixState::Cancelled,
            #[cfg(target_os = "linux")]
            "permission-cannot-ask" => {
                return FixState::Failed(deck_host::health::NO_POLKIT_MESSAGE.to_string());
            }
            _ => {}
        }
    }
    actual
}

#[cfg(not(debug_assertions))]
pub fn fake_step(actual: FixState) -> FixState {
    actual
}

/// Opens the data folder in the file manager. The path is passed as one argument.
pub fn open_folder(path: &Path) -> bool {
    let mut command = if cfg!(windows) {
        Command::new("explorer")
    } else {
        Command::new("xdg-open")
    };
    command
        .arg(path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::look::colors::BLUE;
    use crate::update_words::{BarView, Step};

    fn all_facts() -> Facts {
        Facts {
            answer_offer: Some(AnswerOffer {
                tablets_only: false,
                program: "Claude Code",
            }),
            kept_running: true,
            no_network: true,
            only_this_pc: true,
            firewall: Some("sudo ufw allow 47653/tcp".to_string()),
            permission: true,
            update: Some(BarView {
                picture: "sparkle",
                tint: BLUE,
                title: "Version 0.3.0 alpha is here".to_string(),
                line: "Nothing is installed without your click.".to_string(),
                meter: None,
                later: true,
                steps: vec![Step {
                    words: "Install",
                    picture: None,
                    action: UiAction::Download,
                    tint: BLUE,
                    lit: true,
                    enabled: true,
                }],
            }),
        }
    }

    fn title(kind: Kind, fix: &FixState) -> String {
        build(kind, &all_facts(), fix, false).title
    }

    /// Lists the notices in the order they show, Later pressed on each in turn.
    fn in_turn(facts: &Facts) -> Vec<Kind> {
        let mut later = Vec::new();
        let mut shown_in_turn = Vec::new();
        while let Some(kind) = shown(facts, &later) {
            shown_in_turn.push(kind);
            later.push(kind);
        }
        shown_in_turn
    }

    #[test]
    fn the_order_is_kept_running_no_network_only_this_pc_firewall_permission_update_then_the_answer_offer()
     {
        assert_eq!(
            in_turn(&all_facts()),
            [
                Kind::KeptRunning,
                Kind::NoNetwork,
                Kind::OnlyThisPc,
                Kind::Firewall,
                Kind::Permission,
                Kind::Update,
                Kind::AnswerOffer,
            ]
        );
    }

    #[test]
    fn the_offer_is_for_the_first_of_claude_code_opencode_and_codex_that_is_on() {
        assert_eq!(offer_program(|_| true), Some("Claude Code"));
        assert_eq!(offer_program(|name| name == "Codex"), Some("Codex"));
        assert_eq!(
            offer_program(|name| name == "Codex" || name == "OpenCode"),
            Some("OpenCode")
        );
        assert_eq!(
            offer_program(|name| name == "Antigravity"),
            None,
            "Antigravity cannot be answered"
        );
    }

    #[test]
    fn the_answer_offer_comes_last_after_every_other_notice() {
        let offer = AnswerOffer {
            tablets_only: false,
            program: "Claude Code",
        };
        let facts = Facts {
            answer_offer: Some(offer),
            permission: true,
            ..Facts::default()
        };
        assert_eq!(in_turn(&facts), [Kind::Permission, Kind::AnswerOffer]);
        assert_eq!(
            shown(
                &Facts {
                    answer_offer: Some(offer),
                    ..Facts::default()
                },
                &[]
            ),
            Some(Kind::AnswerOffer)
        );
    }

    #[test]
    fn the_answer_offer_says_phone_or_tablet_and_offers_not_now_and_show_me() {
        let phone = Facts {
            answer_offer: Some(AnswerOffer {
                tablets_only: false,
                program: "Claude Code",
            }),
            ..Facts::default()
        };
        let notice = build(Kind::AnswerOffer, &phone, &FixState::Idle, false);
        assert_eq!(notice.title, "You can answer your AI chats from your phone");
        assert_eq!(
            notice.line,
            "It is off. You choose which devices may do it."
        );
        let words: Vec<&str> = notice.buttons.iter().map(|b| b.words).collect();
        assert_eq!(words, ["Not now", "Show me"]);
        let tablet = Facts {
            answer_offer: Some(AnswerOffer {
                tablets_only: true,
                program: "Claude Code",
            }),
            ..Facts::default()
        };
        assert_eq!(
            build(Kind::AnswerOffer, &tablet, &FixState::Idle, false).title,
            "You can answer your AI chats from your tablet"
        );
    }

    #[test]
    fn the_kept_running_notice_is_read_with_ok_and_then_gone() {
        let facts = Facts {
            kept_running: true,
            ..Facts::default()
        };
        assert_eq!(shown(&facts, &[]), Some(Kind::KeptRunning));
        let notice = build(Kind::KeptRunning, &facts, &FixState::Idle, false);
        assert_eq!(notice.title, "DrawerDeck kept running");
        assert_eq!(
            notice.line,
            "Closing the window only hides it. Quit is at the bottom left."
        );
        assert_eq!(notice.buttons.len(), 1);
        assert_eq!(notice.buttons[0].words, "OK");
        assert_eq!(
            choices(Kind::KeptRunning, &facts, &FixState::Idle),
            [Choice::Ok]
        );
        assert_eq!(shown(&Facts::default(), &[]), None);
    }

    #[test]
    fn the_update_notice_takes_its_words_and_buttons_from_its_bar() {
        let facts = all_facts();
        let notice = build(Kind::Update, &facts, &FixState::Idle, false);
        assert_eq!(notice.title, "Version 0.3.0 alpha is here");
        assert_eq!(notice.line, "Nothing is installed without your click.");
        let words: Vec<&str> = notice.buttons.iter().map(|b| b.words).collect();
        assert_eq!(words, ["Later", "Install"]);
        assert_eq!(
            choices(Kind::Update, &facts, &FixState::Idle),
            [Choice::Later, Choice::Update(UiAction::Download)]
        );
    }

    #[test]
    fn the_update_notice_goes_when_there_is_no_bar() {
        let facts = Facts::default();
        assert_eq!(shown(&facts, &[]), None);
    }

    #[test]
    fn only_one_notice_shows_at_a_time_and_it_is_the_first_wrong_one() {
        let facts = Facts {
            permission: true,
            firewall: Some("sudo ufw allow 47653/tcp".to_string()),
            ..Facts::default()
        };
        assert_eq!(shown(&facts, &[]), Some(Kind::Firewall));
    }

    #[test]
    fn later_hides_that_notice_and_the_next_one_takes_its_place() {
        let facts = all_facts();
        let read = [Kind::KeptRunning];
        assert_eq!(shown(&facts, &read), Some(Kind::NoNetwork));
        assert_eq!(
            shown(&facts, &[Kind::KeptRunning, Kind::NoNetwork]),
            Some(Kind::OnlyThisPc)
        );
    }

    #[test]
    fn a_notice_hidden_by_later_stays_hidden_when_its_reason_comes_and_goes() {
        let mut facts = Facts {
            permission: true,
            ..Facts::default()
        };
        let later = [Kind::Permission];
        assert_eq!(shown(&facts, &later), None);
        facts.permission = false;
        assert_eq!(shown(&facts, &later), None);
        facts.permission = true;
        assert_eq!(shown(&facts, &later), None, "hidden until the next start");
        assert_eq!(
            shown(&facts, &[]),
            Some(Kind::Permission),
            "a new start shows it"
        );
    }

    #[test]
    fn a_notice_goes_by_itself_when_its_reason_is_gone() {
        assert_eq!(shown(&Facts::default(), &[]), None);
        let facts = Facts {
            firewall: Some("sudo ufw allow 47653/tcp".to_string()),
            ..Facts::default()
        };
        assert_eq!(shown(&facts, &[]), Some(Kind::Firewall));
        assert_eq!(shown(&Facts::default(), &[]), None);
    }

    #[test]
    fn the_permission_notice_words_follow_the_step() {
        assert_eq!(
            title(Kind::Permission, &FixState::Idle),
            "The touchpad and keyboard need your permission"
        );
        assert_eq!(
            title(Kind::Permission, &FixState::WaitingForPermission),
            "Now type your password on this PC"
        );
        assert_eq!(
            title(Kind::Permission, &FixState::Cancelled),
            "Nothing was changed"
        );
        assert_eq!(
            title(Kind::Permission, &FixState::Failed("boom".to_string())),
            "This PC cannot ask you by itself"
        );
    }

    #[test]
    fn the_permission_buttons_follow_the_step() {
        assert_eq!(
            choices(Kind::Permission, &Facts::default(), &FixState::Idle),
            [Choice::Later, Choice::Allow]
        );
        assert_eq!(
            choices(Kind::Permission, &Facts::default(), &FixState::Cancelled),
            [Choice::Later, Choice::TryAgain]
        );
        assert_eq!(
            choices(
                Kind::Permission,
                &Facts::default(),
                &FixState::WaitingForPermission
            ),
            []
        );
        assert_eq!(
            choices(
                Kind::Permission,
                &Facts::default(),
                &FixState::Failed(String::new())
            ),
            [Choice::Later]
        );
    }

    #[test]
    fn the_other_notices_have_the_buttons_of_their_pictures() {
        assert_eq!(
            choices(Kind::NoNetwork, &Facts::default(), &FixState::Idle),
            []
        );
        assert_eq!(
            choices(Kind::OnlyThisPc, &Facts::default(), &FixState::Idle),
            [Choice::OpenFolder]
        );
        assert_eq!(
            choices(Kind::Firewall, &Facts::default(), &FixState::Idle),
            [Choice::Later]
        );
    }

    #[test]
    fn the_permission_is_not_asked_again_while_the_fix_restarts_the_host() {
        let facts = facts_for_input(HealthStatus::Action, &FixState::Restarting);
        assert!(!facts.permission);
        let facts = facts_for_input(HealthStatus::Action, &FixState::Idle);
        assert!(facts.permission);
        let facts = facts_for_input(HealthStatus::Ok, &FixState::Idle);
        assert!(!facts.permission);
    }

    fn facts_for_input(status: HealthStatus, fix: &FixState) -> Facts {
        let checks = [HealthCheck {
            id: "input",
            status,
            title: String::new(),
            detail: String::new(),
            fix: Some(HealthFix::EnableLinuxInput),
        }];
        facts_from_checks(&checks, fix)
    }

    fn facts_from_checks(checks: &[HealthCheck], fix: &FixState) -> Facts {
        facts_of(false, false, false, checks, fix, false)
    }

    fn firewall_warning() -> HealthCheck {
        HealthCheck {
            id: "firewall",
            status: HealthStatus::Warn,
            title: String::new(),
            detail: String::new(),
            fix: Some(HealthFix::CopyCommand(
                "sudo ufw allow 47653/tcp".to_string(),
            )),
        }
    }

    /// A paired phone has got through the firewall already, so the firewall notice
    /// is left out from then on; with no phone paired it shows as before.
    #[test]
    fn the_firewall_notice_is_left_out_once_a_device_is_paired() {
        let checks = [firewall_warning()];
        let alone = facts_of(false, false, false, &checks, &FixState::Idle, false);
        assert_eq!(shown(&alone, &[]), Some(Kind::Firewall));
        let paired = facts_of(false, false, false, &checks, &FixState::Idle, true);
        assert_eq!(paired.firewall, None);
        assert_eq!(shown(&paired, &[]), None);
    }

    /// The `printf` lines of `FIXED_SCRIPT`, as (text written, file written).
    fn fixed_script_writes() -> Vec<(String, String)> {
        deck_host::health::FIXED_SCRIPT
            .lines()
            .filter_map(|line| line.strip_prefix("printf '%s\\n' '"))
            .filter_map(|rest| rest.split_once("' > "))
            .map(|(text, path)| (text.to_string(), path.to_string()))
            .collect()
    }

    #[test]
    fn the_manual_line_writes_what_the_fixed_script_writes() {
        let writes = fixed_script_writes();
        assert_eq!(writes.len(), 2, "the script writes two files");
        for (text, path) in writes {
            let expected = format!("echo '{text}' | sudo tee {path}");
            assert!(MANUAL_COMMAND.contains(&expected), "{expected} missing");
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn the_manual_line_is_used_only_when_the_pc_cannot_ask() {
        let failed = FixState::Failed(deck_host::health::NO_POLKIT_MESSAGE.to_string());
        let notice = build(Kind::Permission, &all_facts(), &failed, false);
        assert_eq!(notice.command.as_deref(), Some(MANUAL_COMMAND));
        let idle = build(Kind::Permission, &all_facts(), &FixState::Idle, false);
        assert_eq!(idle.command, None);
    }

    #[test]
    fn the_firewall_notice_carries_its_command_and_says_copied_after_a_copy() {
        let notice = build(Kind::Firewall, &all_facts(), &FixState::Idle, true);
        assert_eq!(notice.command.as_deref(), Some("sudo ufw allow 47653/tcp"));
        assert!(notice.copied);
    }

    /// The words of every notice, in each step, avoid technical words. The only
    /// notice that names a setting is the one about the file config.toml; commands
    /// are not words and are left out.
    #[test]
    fn the_words_avoid_technical_words_outside_the_commands() {
        let mut texts = Vec::new();
        for kind in ORDER {
            for fix in [
                FixState::Idle,
                FixState::WaitingForPermission,
                FixState::Cancelled,
                FixState::Failed(String::new()),
            ] {
                let notice = build(kind, &all_facts(), &fix, false);
                texts.push(format!("{} {}", notice.title, notice.line));
            }
        }
        for text in texts {
            for word in ["port", "bind", "uinput", "polkit", "TLS", "!", "—"] {
                if text.contains("config.toml") && word == "bind" {
                    continue;
                }
                assert!(!text.contains(word), "{word} in {text}");
            }
        }
    }
}
