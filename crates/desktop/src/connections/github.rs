//! The column of GitHub: Sign in (or the state when signed in), "Tell me when" for a review,
//! a failed build and a mention, "From" (all projects, or a list with a cross and "Add a
//! project"), the line that it only reads, and "Show on".

use deck_host::connections::GITHUB;
use deck_host::connections::github::state::{SIGN_OUT_LINE, Status};
use deck_host::connections::handle::{Handle, Listed};
use eframe::egui::{self, Align2, Id, Rect, Sense, Stroke, Ui, pos2, vec2};

use crate::look::colors::{DASHED, SOFT};
use crate::look::fonts;

use super::column;
use super::guide::{self, Act, Foot, Guide, STEP, Slot, Step};
use super::sign_in::open_address;
use super::words;
use super::{ConnectionsView, Go};
use crate::look::colors::{self, BLUE};
use crate::look::key::{self, Button, Width};
use crate::look::seg::{self, Seg};

/// The "Tell me when" switches of GitHub, in the order the page shows them.
const TELL_ME_WHEN: [&str; 4] = ["review", "build_failed", "mention", "approval"];

/// The "From" choice's two names.
const FROM: [&str; 2] = ["All my projects", "Only these"];

const DOWNLOAD: &str = "https://cli.github.com";
const SIGN_IN: usize = 1;

/// The guide where the tool is missing: get it, then sign in.
pub const GUIDE: Guide = Guide {
    name: "Connect GitHub",
    about: "About 2 minutes, once",
    picture: "github-logo",
    tint: colors::SLATE,
    groups: &[("", 2)],
    steps: &[
        Step {
            title: "Get GitHub's tool",
            head: "Get GitHub's own tool",
            text: "DrawerDeck asks GitHub through its small tool **gh**, so your password never comes here. The tool is not on this PC yet.",
            ..STEP
        },
        Step {
            title: "Sign in",
            head: "Sign in",
            text: "Press Sign in. DrawerDeck then shows a code: type it on GitHub's page.",
            next: "Sign in",
            ..STEP
        },
    ],
};

/// Whether `gh` was found: it is neither missing nor not looked for yet.
fn found(status: &Status) -> bool {
    !matches!(status, Status::NoGh | Status::Unknown)
}

/// The guide's sheet. It goes on by itself once the tool is there; the sign-in is the one of
/// the sign-in sheet.
pub fn guide(ctx: &egui::Context, area: Rect, handle: &Handle, view: &mut ConnectionsView) {
    let status = handle.github_status();
    let mut progress = std::mem::take(&mut view.github_guide);
    if progress.at == 0 && !progress.is_done(0) && found(&status) {
        progress.next(GUIDE.steps.len());
    }
    let at = progress.at;
    let signed = matches!(status, Status::SignedIn(_));
    let foot = Foot {
        lit: true,
        label: (at == SIGN_IN && signed).then_some("Done"),
        again: None,
    };
    let note = view.note.clone();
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
            if at == 0 {
                get_the_tool(ui, p);
            } else if signed {
                guide::note(ui, &handle.github_sentence());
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
        Act::Next if at == 0 => progress.next(GUIDE.steps.len()),
        Act::Next if signed => view.guide = None,
        Act::Next if status == Status::NoGh => progress.go(0),
        Act::Next => match handle.github_sign_in() {
            Ok(()) => {
                view.guide = None;
                view.sign_in_open = true;
            }
            Err(line) => view.note = Some(line.to_string()),
        },
    }
    view.github_guide = progress;
}

fn get_the_tool(ui: &mut Ui, progress: &mut guide::Progress) {
    let heading = |ui: &mut Ui, words: &str| {
        ui.label(
            egui::RichText::new(words)
                .font(fonts::medium(guide::SIZE))
                .color(SOFT),
        );
    };
    heading(ui, "The easy way");
    if guide::offer(
        ui,
        "Download it from GitHub and install it like any program.",
        "Open the download page",
    ) {
        open_address(DOWNLOAD);
    }
    heading(ui, "Or in a terminal");
    if cfg!(windows) {
        let line = "winget install --id GitHub.cli";
        if guide::copy_box(ui, "gh-line", line, progress.copied) {
            progress.copied = true;
        }
    } else {
        guide::note(ui, "Your system's program list has it as gh or github-cli.");
    }
    guide::waiting(
        ui,
        "DrawerDeck looks for it by itself and goes on when it is there.",
        false,
    );
}

pub fn show(
    ui: &mut Ui,
    handle: &Handle,
    listed: &Listed,
    view: &mut ConnectionsView,
) -> Option<Go> {
    let status = handle.github_status();
    let signed = matches!(status, Status::SignedIn(_));
    let (_, go) = column::split(
        ui,
        view,
        |ui, view| {
            if !signed {
                column::line(ui, &handle.github_sentence(), 15.0);
                ui.add_space(8.0);
                let sign_in = Button {
                    lit: true,
                    tint: BLUE,
                    width: Width::Exact(ui.available_width(), 44.0),
                    ..Button::new(Id::NULL.with("connections-sign-in"), "Sign in")
                };
                if key::button(ui, &sign_in).acted {
                    match handle.github_sign_in() {
                        Ok(()) => view.sign_in_open = true,
                        Err(line) => view.note = Some(line.to_string()),
                    }
                }
            } else {
                column::heading(ui, "From");
                from(ui, handle, listed, view);
                ui.add_space(6.0);
                column::line(ui, SIGN_OUT_LINE, 13.0);
            }
        },
        |ui, view| {
            if signed {
                column::heading(ui, "Tell me when");
                for choice in TELL_ME_WHEN {
                    let mut on = listed
                        .choices
                        .iter()
                        .find(|(name, _)| name == choice)
                        .is_some_and(|(_, on)| *on);
                    let id = Id::NULL.with(("connections-choice", choice));
                    if column::switch_row(ui, id, None, words::github_choice_words(choice), &mut on)
                    {
                        view.tell(handle.set_choice(GITHUB, choice, on));
                    }
                }
            }
            if let Some(note) = view.note.clone() {
                ui.add_space(6.0);
                column::problem(ui, &note);
            }
            column::show_on_column(ui, handle, view, GITHUB, "Show on", None, &listed.devices)
        },
    );
    go
}

/// "All my projects" or "Only these": the list of projects with a cross for each, and the
/// field "Add a project". The host reads no list as all projects, so "Only these" with no
/// project opens the field first and is chosen when one is added.
fn from(ui: &mut Ui, handle: &Handle, listed: &Listed, view: &mut ConnectionsView) {
    let chosen = if view.adding.is_some() {
        0
    } else {
        words::from_index(&listed.projects)
    };
    let picked = seg::seg_small(
        ui,
        &Seg {
            id: Id::NULL.with("connections-from"),
            items: &FROM,
            chosen,
            enabled: true,
            width: ui.available_width(),
            beside: 12.0,
        },
    );
    match picked {
        Some(0) => {
            view.adding = None;
            view.tell(handle.set_projects(GITHUB, Vec::new()));
        }
        Some(_) if listed.projects.is_empty() => {
            view.adding = Some(String::new());
            view.add_focus = true;
        }
        _ => {}
    }
    for project in &listed.projects {
        egui::Frame::NONE
            .fill(crate::look::colors::TRAY)
            .corner_radius(egui::CornerRadius::same(14))
            .inner_margin(egui::Margin::symmetric(12, 0))
            .show(ui, |ui| {
                ui.set_width(ui.available_width() - 24.0);
                ui.horizontal(|ui| {
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(project)
                                .font(crate::look::fonts::text(14.0))
                                .color(crate::look::colors::TEXT),
                        )
                        .truncate(),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let id = Id::NULL.with(("connections-take", project.as_str()));
                        if column::icon_button(ui, id, "x", "Take away") {
                            let rest: Vec<String> = listed
                                .projects
                                .iter()
                                .filter(|other| *other != project)
                                .cloned()
                                .collect();
                            view.tell(handle.set_projects(GITHUB, rest));
                        }
                    });
                });
            });
        ui.add_space(4.0);
    }
    if let Some(text) = view.adding.clone() {
        add_field(ui, handle, listed, view, text);
    } else {
        if add_button(ui) {
            view.adding = Some(String::new());
            view.add_focus = true;
        }
    }
}

/// "Add a project" as the mock draws it: a dashed outline, a plus and the words, soft.
/// Returns true when it is pressed.
fn add_button(ui: &mut Ui) -> bool {
    let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::hover());
    let id = Id::NULL.with("connections-add-project");
    let response = ui.interact(area, id, Sense::click());
    let (acted, _) = key::press(ui, id, true, &response);
    let painter = ui.painter();
    let edge = area.shrink(1.0);
    let outline = [
        edge.left_top(),
        edge.right_top(),
        edge.right_bottom(),
        edge.left_bottom(),
        edge.left_top(),
    ];
    painter.extend(egui::Shape::dashed_line(
        &outline,
        Stroke::new(2.0, DASHED),
        8.0,
        6.0,
    ));
    if response.has_focus() && key::keyboard_in_use(ui) {
        key::outline(painter, area, 15.0);
    }
    painter.text(
        area.center() + vec2(12.0, 0.0),
        Align2::CENTER_CENTER,
        "Add a project",
        fonts::text(14.0),
        SOFT,
    );
    key::picture(
        painter,
        pos2(area.center().x - 52.0, area.center().y),
        "plus",
        16.0,
        SOFT,
    );
    acted
}

/// The field for a project as `owner/name`: Enter adds it, Esc gives up.
fn add_field(
    ui: &mut Ui,
    handle: &Handle,
    listed: &Listed,
    view: &mut ConnectionsView,
    mut text: String,
) {
    let id = Id::NULL.with("connections-project");
    let response = crate::look::field::field_on_part(
        ui,
        id,
        &mut text,
        "owner/name",
        "Project",
        ui.available_width(),
    );
    if std::mem::take(&mut view.add_focus) {
        response.request_focus();
    }
    let (enter, escape) = ui.input(|i| {
        (
            i.key_pressed(egui::Key::Enter),
            i.key_pressed(egui::Key::Escape),
        )
    });
    if escape {
        view.adding = None;
        return;
    }
    // A single-line field gives up the keyboard when Enter is pressed: that is the commit.
    if enter && response.lost_focus() {
        match words::with_project(&listed.projects, &text) {
            Ok(list) => {
                view.adding = None;
                view.note = None;
                view.tell(handle.set_projects(GITHUB, list));
            }
            Err(error) => {
                view.adding = Some(text);
                view.note = Some(words::change_error(&error).to_string());
            }
        }
        return;
    }
    view.adding = Some(text);
    if listed.projects.is_empty() {
        column::line(ui, "Until you add one, all of your projects count.", 13.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tell_me_when_list_has_the_approval_switch_with_its_words() {
        assert!(TELL_ME_WHEN.contains(&"approval"));
        assert_eq!(
            words::github_choice_words("approval"),
            "A release waits for my approval"
        );
    }

    #[test]
    fn the_guide_goes_on_only_once_the_tool_is_there() {
        assert!(!found(&Status::NoGh));
        assert!(!found(&Status::Unknown));
        assert!(found(&Status::NotSignedIn));
        assert!(found(&Status::SignedIn("river-dev".into())));
    }
}
