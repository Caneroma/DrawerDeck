//! The Checks banner on Connect. It appears only when a check needs action:
//! one calm banner with a plain sentence per problem and at most one button.
//! The host's own check text names commands and flags, so the sentences shown
//! here are written for people. The rules are pure and tested; `show` draws them.

use deck_host::health::{HealthCheck, HealthFix, HealthStatus};
use eframe::egui::{self, Color32, CornerRadius, Margin, RichText, Stroke, vec2};

use crate::theme::{self, amber_edge, amber_wash, body, warning};
use crate::widgets::{
    Tone, pill_button, remaining_column, status_dot, status_text, well_text_selectable,
};

const HEADLINE_SIZE: f32 = 16.0;
const BANNER_RADIUS: u8 = 16;

const NETWORK_LOOPBACK: &str =
    "Open Deck is only listening on this PC, so phones can't connect yet.";
const NETWORK_OFFLINE: &str =
    "This PC isn't on a network. Connect it to Wi-Fi or a network cable, then check again.";
const INPUT_NEEDS_PERMISSION: &str = "Open Deck needs permission to move the mouse and type. The fix asks once and restarts Open Deck.";
const INPUT_UNAVAILABLE: &str = "Mouse and keyboard control is not available on this system yet.";
const FIREWALL_SENTENCE: &str =
    "A firewall may block phones. Run this command once in a terminal to let them connect.";

/// One thing the banner says, with the button it offers, if any.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    pub headline: String,
    pub sentence: String,
    /// A command to copy, shown in a well above the button.
    pub command: Option<String>,
    /// True when the Fix button applies to this problem.
    pub can_fix: bool,
}

/// What the banner's one button asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BannerAction {
    StartFix,
    CopyCommand(String),
}

/// The problems in `checks`, the ones that need action first. Checks that are
/// fine are left out; equal severities keep their order.
/// Headline of the network problem, shown only when no LAN address is known.
pub const NETWORK_HEADLINE: &str = "Other devices can't reach Open Deck yet";

pub fn problems(checks: &[HealthCheck], loopback: bool) -> Vec<Problem> {
    let mut open: Vec<&HealthCheck> = checks
        .iter()
        .filter(|check| check.status != HealthStatus::Ok)
        .collect();
    open.sort_by_key(|check| std::cmp::Reverse(severity(check.status)));
    open.into_iter()
        .map(|check| problem_for(check, loopback))
        .collect()
}

/// Higher is worse: a check that needs action outranks one with a warning.
fn severity(status: HealthStatus) -> u8 {
    match status {
        HealthStatus::Ok => 0,
        HealthStatus::Warn => 1,
        HealthStatus::Action => 2,
    }
}

fn problem_for(check: &HealthCheck, loopback: bool) -> Problem {
    let can_fix = matches!(check.fix, Some(HealthFix::EnableLinuxInput));
    let (headline, sentence, command) = match check.id {
        "network" => (
            NETWORK_HEADLINE,
            if loopback {
                NETWORK_LOOPBACK
            } else {
                NETWORK_OFFLINE
            },
            None,
        ),
        "input" if check.status == HealthStatus::Action => (
            "Mouse and keyboard control needs one step",
            INPUT_NEEDS_PERMISSION,
            None,
        ),
        "input" => (
            "Mouse and keyboard control is unavailable",
            INPUT_UNAVAILABLE,
            None,
        ),
        "firewall" => (
            "A firewall may block phones",
            FIREWALL_SENTENCE,
            match &check.fix {
                Some(HealthFix::CopyCommand(command)) => Some(command.clone()),
                _ => None,
            },
        ),
        _ => (check.title.as_str(), check.detail.as_str(), None),
    };
    Problem {
        headline: headline.to_string(),
        sentence: sentence.to_string(),
        command,
        can_fix,
    }
}

/// The one button the banner shows: Fix when a problem can be fixed in the
/// window, otherwise Copy command for the first problem with a command.
pub fn primary_action(problems: &[Problem]) -> Option<BannerAction> {
    if problems.iter().any(|problem| problem.can_fix) {
        return Some(BannerAction::StartFix);
    }
    problems
        .iter()
        .find_map(|problem| problem.command.clone())
        .map(BannerAction::CopyCommand)
}

/// Label of the banner's button for an action.
pub fn action_label(action: &BannerAction, copied: bool) -> &'static str {
    match action {
        BannerAction::StartFix => "Fix",
        BannerAction::CopyCommand(_) if copied => "Copied",
        BannerAction::CopyCommand(_) => "Copy command",
    }
}

/// Draws the banner. Returns the button press, if any.
pub fn show(
    ui: &mut egui::Ui,
    problems: &[Problem],
    fix_status: Option<(String, Color32)>,
    copied: bool,
) -> Option<BannerAction> {
    let action = primary_action(problems);
    let mut pressed = None;
    egui::Frame::NONE
        .fill(amber_wash())
        .stroke(Stroke::new(1.0, amber_edge()))
        .corner_radius(CornerRadius::same(BANNER_RADIUS))
        .inner_margin(Margin::same(16))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 8.0;
            for problem in problems {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    ui.vertical(|ui| {
                        ui.add_space(7.0);
                        status_dot(ui, warning(), 3.5);
                    });
                    remaining_column(ui, |ui| {
                        ui.label(
                            RichText::new(&problem.headline)
                                .font(theme::display_medium(HEADLINE_SIZE))
                                .color(theme::text()),
                        );
                        ui.add(
                            egui::Label::new(
                                RichText::new(&problem.sentence).size(13.5).color(body()),
                            )
                            .wrap(),
                        );
                    });
                });
            }
            if let Some(BannerAction::CopyCommand(command)) = &action {
                ui.add_space(4.0);
                well_text_selectable(ui, command, body());
            }
            if let Some(action) = action.as_ref() {
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    let tone = match action {
                        BannerAction::StartFix => Tone::Primary,
                        BannerAction::CopyCommand(_) => Tone::Quiet,
                    };
                    if pill_button(ui, action_label(action, copied), tone, vec2(160.0, 40.0))
                        .clicked()
                    {
                        pressed = Some(action.clone());
                    }
                    if let Some((text, color)) = &fix_status {
                        status_text(ui, text, *color);
                    }
                });
            } else if let Some((text, color)) = &fix_status {
                status_text(ui, text, *color);
            }
        });
    pressed
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(id: &'static str, status: HealthStatus, fix: Option<HealthFix>) -> HealthCheck {
        HealthCheck {
            id,
            status,
            title: id.to_string(),
            detail: "host detail".to_string(),
            fix,
        }
    }

    #[test]
    fn ok_checks_are_not_problems() {
        let checks = [check("network", HealthStatus::Ok, None)];
        assert!(problems(&checks, false).is_empty());
    }

    #[test]
    fn problems_needing_action_come_first() {
        let checks = [
            check("firewall", HealthStatus::Warn, None),
            check(
                "input",
                HealthStatus::Action,
                Some(HealthFix::EnableLinuxInput),
            ),
        ];
        let found = problems(&checks, false);
        assert_eq!(
            found[0].headline,
            "Mouse and keyboard control needs one step"
        );
        assert_eq!(found[1].headline, "A firewall may block phones");
    }

    #[test]
    fn loopback_and_offline_network_problems_have_their_own_sentence() {
        let checks = [check("network", HealthStatus::Warn, None)];
        assert_eq!(problems(&checks, true)[0].sentence, NETWORK_LOOPBACK);
        assert_eq!(problems(&checks, false)[0].sentence, NETWORK_OFFLINE);
    }

    #[test]
    fn firewall_problem_carries_its_command_and_gets_a_copy_button() {
        let checks = [check(
            "firewall",
            HealthStatus::Warn,
            Some(HealthFix::CopyCommand(
                "sudo ufw allow 47653/tcp".to_string(),
            )),
        )];
        let found = problems(&checks, false);
        assert_eq!(
            found[0].command.as_deref(),
            Some("sudo ufw allow 47653/tcp")
        );
        assert_eq!(
            primary_action(&found),
            Some(BannerAction::CopyCommand(
                "sudo ufw allow 47653/tcp".to_string()
            ))
        );
    }

    #[test]
    fn a_fixable_input_problem_gets_the_fix_button_before_any_command() {
        let checks = [
            check(
                "firewall",
                HealthStatus::Warn,
                Some(HealthFix::CopyCommand(
                    "sudo ufw allow 47653/tcp".to_string(),
                )),
            ),
            check(
                "input",
                HealthStatus::Action,
                Some(HealthFix::EnableLinuxInput),
            ),
        ];
        let found = problems(&checks, false);
        assert_eq!(
            found[0].headline,
            "Mouse and keyboard control needs one step"
        );
        assert_eq!(primary_action(&found), Some(BannerAction::StartFix));
    }

    #[test]
    fn the_banner_offers_at_most_one_button() {
        assert_eq!(primary_action(&[]), None);
        let checks = [check("network", HealthStatus::Warn, None)];
        assert_eq!(primary_action(&problems(&checks, true)), None);
        assert_eq!(action_label(&BannerAction::StartFix, false), "Fix");
        assert_eq!(
            action_label(&BannerAction::CopyCommand(String::new()), true),
            "Copied"
        );
    }

    #[test]
    fn the_sentences_avoid_technical_words() {
        for text in [
            NETWORK_LOOPBACK,
            NETWORK_OFFLINE,
            INPUT_NEEDS_PERMISSION,
            INPUT_UNAVAILABLE,
            FIREWALL_SENTENCE,
        ] {
            for word in [
                "TLS", "port", "bind", "loopback", "scope", "stream", "uinput", "--", "!", "—",
            ] {
                assert!(!text.contains(word), "{word} in {text}");
            }
        }
    }
}
