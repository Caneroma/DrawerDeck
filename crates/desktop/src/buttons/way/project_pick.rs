//! "Which project?" and "Which one?": the pages of the connection cards that need a
//! project of GitHub. Release: the project, its name, then "Add to deck". Workflow:
//! the project, "Next", then the workflow and "Add to deck". Open a project: the
//! project, and a press makes a website button of its address. The projects and the
//! workflows come from the lists of `connections::lists`, asked on every frame.

use deck_host::connections::handle::valid_project;
use eframe::egui::{self, Color32, Id, Rect, Role, Sense, Ui, WidgetInfo, pos2, vec2};

use super::info_hero;
use super::info_page::{self, Pick as Info};
use super::nav;
use super::parts::{self, quiet};
use super::results;
use super::sheet::Step;
use super::what::FIELD_HEIGHT;
use super::what::flat_key;
use super::{Page, Way, last};
use crate::buttons::choices::Choice;
use crate::buttons::edit_parts::place;
use crate::buttons::overlay::Search as Field;
use crate::connections::lists::{self, Listing, Project, Workflow};
use crate::look::colors::{BLUE, SOFT, TEXT, TRAY};
use crate::look::key::{self, Button, Width};
use crate::look::{field, fonts};
use deck_host::macros::info::Shows;

pub const PROJECT_TITLE: &str = "Which project?";
pub const WORKFLOW_TITLE: &str = "Which one?";
const PROJECT_HINT: &str = "Search your projects";
const WORKFLOW_HINT: &str = "Search workflows";
const ONE_MOMENT: &str = "One moment";
const FAILED: &str = "GitHub did not answer. Try again";
const TRY_AGAIN: &str = "Try again";
const NONE_FOUND: &str = "No project matches.";
const NO_RELEASE: &str = "No release yet";
const EVERY_WORDS: &str = "Every workflow";
const EVERY_LINE: &str = "The newest run of all of them";
const NEXT_WORDS: &str = "Next";
const ADD_DECK: &str = "Add to deck";
const CHANGE_WORDS: &str = "Change";
const NAME_LABEL: &str = "Name";
const SUB_SIZE: f32 = 16.0;
const TITLE_GAP: f32 = 16.0;
const SUB_GAP: f32 = 6.0;
const ROW_HEIGHT: f32 = 58.0;
const ROW_GAP: f32 = 4.0;
const NAME_HEIGHT: f32 = 74.0;
const NAME_LABEL_HEIGHT: f32 = 22.0;
const LIST_GAP: f32 = 14.0;
const CHANGE_WIDTH: f32 = 84.0;
const CHANGE_HEIGHT: f32 = 30.0;
/// Change stands this far after the project's name.
const CHANGE_GAP: f32 = 12.0;
const CORNER: f32 = 14.0;
const CHOSEN_FACE: Color32 = Color32::from_rgb(0x27, 0x34, 0x4F);
const HOVER_FACE: Color32 = Color32::from_rgb(0x1E, 0x2A, 0x42);
const CHECK: f32 = 20.0;

/// Which of the project pages a card leads to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum For {
    Release,
    Workflow,
    Open,
}

/// The workflow chosen on "Which one?": every one of the project, or one of them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Chosen {
    Every,
    One(Workflow),
}

/// What the project pages have chosen. It starts empty with each card that leads to them.
#[derive(Debug, Default)]
pub struct Pick {
    /// The search of the projects, and the project chosen (`owner/name`).
    pub field: Field,
    pub chosen: Option<String>,
    /// The name of the button, as typed on the release page or set by the workflow chosen.
    pub name: String,
    /// The search of the workflows, and the workflow chosen.
    pub workflow_field: Field,
    pub workflow: Option<Chosen>,
}

/// The card leads to its project page: what was chosen before is cleared.
pub fn start(way: &mut Way, kind: For) -> Step {
    way.projects = Pick::default();
    Step::Forward(Page::Project(kind))
}

/// The rows of the list a page shows: the project's name and its line, or a workflow's.
struct Row {
    name: String,
    line: String,
}

/// The page "Which project?" in `ask`, with its foot in `foot`. Returns the step of a press.
pub fn show_project(ui: &mut Ui, ask: Rect, foot: Rect, way: &mut Way, kind: For) -> Step {
    let painter = ui.painter().clone();
    let title = parts::title(ui, ask, PROJECT_TITLE);
    let search = Rect::from_min_size(
        pos2(ask.left(), ask.top() + title + TITLE_GAP),
        vec2(ask.width(), FIELD_HEIGHT),
    );
    parts::search(
        ui,
        search,
        &mut way.projects.field,
        Id::NULL.with("way-project-search"),
        PROJECT_HINT,
    );
    let name_room = if kind == For::Release {
        NAME_HEIGHT + LIST_GAP
    } else {
        0.0
    };
    let list = Rect::from_min_max(
        pos2(ask.left(), search.bottom() + LIST_GAP),
        pos2(ask.right(), foot.top() - 8.0 - parts::ROOM - name_room),
    );
    let mut step = match lists::source().project_list() {
        Listing::Waiting => {
            quiet(&painter, list.left_top(), ONE_MOMENT, list.width());
            Step::Stay
        }
        Listing::Failed => failed(ui, list, FAILED, || lists::source().ask_projects()),
        Listing::Got(all) => {
            let typed = way.projects.field.query.trim().to_string();
            let mut shown = lists::matching(&all, &typed);
            if valid_project(&typed) && !all.iter().any(|project| project.name == typed) {
                shown.insert(
                    0,
                    Project {
                        name: typed.clone(),
                        last: None,
                    },
                );
            }
            if shown.is_empty() {
                quiet(&painter, list.left_top(), NONE_FOUND, list.width());
                Step::Stay
            } else {
                let rows: Vec<Row> = shown
                    .iter()
                    .map(|project| Row {
                        name: project.name.clone(),
                        line: match &project.last {
                            Some(release) if release.when.is_empty() => {
                                format!("Last release {}", release.version)
                            }
                            Some(release) => {
                                format!("Last release {}, {}", release.version, release.when)
                            }
                            None => NO_RELEASE.to_string(),
                        },
                    })
                    .collect();
                let chosen = way.projects.chosen.clone();
                parts::scrolled(ui, list, |ui| {
                    let mut step = Step::Stay;
                    for (index, row) in rows.iter().enumerate() {
                        let id = Id::NULL.with(("way-project-row", index));
                        let here = chosen.as_deref() == Some(row.name.as_str());
                        if row_ui(ui, id, row, here) {
                            step = pick_project(way, kind, &row.name);
                        }
                    }
                    step
                })
            }
        }
    };
    let add = last::add_rect(ui, foot);
    match kind {
        For::Release => {
            let name_at = Rect::from_min_size(
                pos2(ask.left(), list.bottom() + LIST_GAP),
                vec2(ask.width(), NAME_HEIGHT),
            );
            name_field(ui, name_at, way, "way-project-name");
            if step == Step::Stay {
                step = if way.projects.chosen.is_some() {
                    foot_add(ui, add, way, release_form)
                } else {
                    disabled(ui, add, ADD_DECK);
                    Step::Stay
                };
            }
        }
        For::Workflow => {
            let ready = way.projects.chosen.is_some();
            if step == Step::Stay {
                step = if ready {
                    if add_button(ui, add, NEXT_WORDS) {
                        Step::Forward(Page::Workflow)
                    } else {
                        Step::Stay
                    }
                } else {
                    disabled(ui, add, NEXT_WORDS);
                    Step::Stay
                };
            }
        }
        For::Open => {}
    }
    step
}

/// The page "Which one?": the workflows of the project chosen, with "Every workflow" first,
/// the name of the button and "Add to deck". Returns the step, and whether Change was pressed.
pub fn show_workflow(ui: &mut Ui, ask: Rect, foot: Rect, way: &mut Way) -> (Step, bool) {
    let painter = ui.painter().clone();
    let title = parts::title(ui, ask, WORKFLOW_TITLE);
    let project = way.projects.chosen.clone().unwrap_or_default();
    let line_top = ask.top() + title + SUB_GAP;
    let line = painter.layout_no_wrap(format!("In {project}"), fonts::text(SUB_SIZE), SOFT);
    painter.galley(pos2(ask.left(), line_top), line.clone(), SOFT);
    // Change is a flat key right after the project's name, on the same line.
    let change = Rect::from_min_size(
        pos2(
            ask.left() + line.size().x + CHANGE_GAP,
            line_top + line.size().y / 2.0 - CHANGE_HEIGHT / 2.0,
        ),
        vec2(CHANGE_WIDTH, CHANGE_HEIGHT),
    );
    let back = flat_key(
        ui,
        change,
        Id::NULL.with("way-workflow-change"),
        CHANGE_WORDS,
        None,
    );
    let search = Rect::from_min_size(
        pos2(ask.left(), line_top + line.size().y + 14.0),
        vec2(ask.width(), FIELD_HEIGHT),
    );
    parts::search(
        ui,
        search,
        &mut way.projects.workflow_field,
        Id::NULL.with("way-workflow-search"),
        WORKFLOW_HINT,
    );
    let list = Rect::from_min_max(
        pos2(ask.left(), search.bottom() + LIST_GAP),
        pos2(
            ask.right(),
            foot.top() - 8.0 - parts::ROOM - NAME_HEIGHT - LIST_GAP,
        ),
    );
    let mut step = Step::Stay;
    match lists::source().workflow_list(&project) {
        Listing::Waiting => {
            quiet(&painter, list.left_top(), ONE_MOMENT, list.width());
        }
        Listing::Failed => {
            step = failed(ui, list, FAILED, || lists::source().ask_workflows(&project));
        }
        Listing::Got(all) => {
            let typed = way.projects.workflow_field.query.trim().to_lowercase();
            let mut rows = vec![Row {
                name: EVERY_WORDS.to_string(),
                line: EVERY_LINE.to_string(),
            }];
            let fits = |workflow: &&Workflow| {
                typed.is_empty()
                    || workflow.name.to_lowercase().contains(&typed)
                    || workflow.file.to_lowercase().contains(&typed)
            };
            rows.extend(all.iter().filter(fits).map(|workflow| Row {
                name: workflow.name.clone(),
                line: workflow.state.clone(),
            }));
            let chosen = way.projects.workflow.clone();
            let all_ref = &all;
            step = parts::scrolled(ui, list, |ui| {
                for (index, row) in rows.iter().enumerate() {
                    let id = Id::NULL.with(("way-workflow-row", index));
                    let here = match (&chosen, index) {
                        (Some(Chosen::Every), 0) => true,
                        (Some(Chosen::One(one)), _) => one.name == row.name && index > 0,
                        _ => false,
                    };
                    if row_ui(ui, id, row, here) {
                        way.projects.workflow = Some(if index == 0 {
                            way.projects.name = lists::short_name(&project).to_string();
                            Chosen::Every
                        } else {
                            let one = all_ref
                                .iter()
                                .find(|workflow| workflow.name == row.name)
                                .cloned()
                                .expect("a row is one of the list");
                            way.projects.name = one.name.clone();
                            Chosen::One(one)
                        });
                    }
                }
                Step::Stay
            });
        }
    }
    let name_at = Rect::from_min_size(
        pos2(ask.left(), foot.top() - 8.0 - parts::ROOM - NAME_HEIGHT),
        vec2(ask.width(), NAME_HEIGHT),
    );
    name_field(ui, name_at, way, "way-workflow-name");
    let add = last::add_rect(ui, foot);
    if step == Step::Stay {
        step = if way.projects.workflow.is_some() {
            foot_add(ui, add, way, workflow_form)
        } else {
            disabled(ui, add, ADD_DECK);
            Step::Stay
        };
    }
    (step, back)
}

/// What a press on a project's row does: a release or a workflow takes the project and
/// its name; "Open a project" makes the website button of the project's address.
fn pick_project(way: &mut Way, kind: For, name: &str) -> Step {
    match kind {
        For::Open => {
            let mut form = results::blank_form(Choice::Website);
            form.url = format!("https://github.com/{name}");
            results::look(
                &mut form,
                lists::short_name(name),
                "github-logo",
                results::SLATE,
            );
            Step::Take(Choice::Website, Box::new(form))
        }
        For::Release | For::Workflow => {
            way.projects.chosen = Some(name.to_string());
            way.projects.name = lists::short_name(name).to_string();
            way.projects.workflow = None;
            Step::Stay
        }
    }
}

/// The left side of a project page: the tile of the project's newest release, or of the
/// workflow's newest run, and the sentence under it. Empty until something is chosen.
pub fn paint_hero(ui: &mut Ui, hero: Rect, page: &Page, way: &mut Way) {
    let Some(project) = way.projects.chosen.clone() else {
        info_hero::draw_tile(ui, hero, "", None, None, Some(""));
        return;
    };
    // The tile's value is the host's preview of its kind, as a tile on the deck reads it; until
    // the host answers, the list's own answer stands in (the release) or nothing (the run).
    let kind = match page {
        Page::Workflow => Some(Shows::Workflow),
        Page::Project(For::Release | For::Workflow) => Some(Shows::Release),
        _ => None,
    };
    let previewed = kind.and_then(|kind| {
        way.info = Info {
            shows: Some(kind),
            project: Some(project.clone()),
            workflow: match &way.projects.workflow {
                Some(Chosen::One(one)) => Some(one.file.clone()),
                _ => None,
            },
            ..Info::default()
        };
        let now = ui.input(|input| input.time);
        way.info_look.tick(now, info_page::spec(&way.info, "").ok());
        if let Some(delay) = way.info_look.next_look(now) {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_secs_f64(delay));
        }
        way.info_look.shown().cloned()
    });
    match page {
        Page::Workflow => {
            let (name, state) = match &way.projects.workflow {
                Some(Chosen::One(one)) => (one.name.clone(), one.state.clone()),
                _ => (EVERY_WORDS.to_string(), String::new()),
            };
            let value = previewed.unwrap_or(deck_protocol::InfoValue {
                value: state,
                ..Default::default()
            });
            info_hero::draw_tile(
                ui,
                hero,
                &name,
                Some(Shows::Workflow),
                Some(&value),
                Some(""),
            );
            info_hero::draw_sentence_pieces(
                ui,
                hero,
                &[
                    (false, "It shows ".into()),
                    (true, "the newest run".into()),
                    (false, ".".into()),
                ],
            );
        }
        Page::Project(For::Open) => {
            info_hero::draw_tile(
                ui,
                hero,
                lists::short_name(&project),
                Some(Shows::Release),
                None,
                Some(""),
            );
            info_hero::draw_sentence_pieces(
                ui,
                hero,
                &[
                    (false, "It opens ".into()),
                    (true, "the project".into()),
                    (false, " in your browser.".into()),
                ],
            );
        }
        _ => {
            let release = match lists::source().project_list() {
                Listing::Got(all) => all
                    .into_iter()
                    .find(|listed| listed.name == project)
                    .and_then(|listed| listed.last),
                _ => None,
            };
            let value = previewed.unwrap_or(match &release {
                Some(release) => deck_protocol::InfoValue {
                    value: release.version.clone(),
                    line: format!("Last release, {}", release.when),
                    ..Default::default()
                },
                None => deck_protocol::InfoValue {
                    value: NO_RELEASE.to_string(),
                    ..Default::default()
                },
            });
            info_hero::draw_tile(
                ui,
                hero,
                lists::short_name(&project),
                Some(Shows::Release),
                Some(&value),
                Some(""),
            );
            info_hero::draw_sentence_pieces(
                ui,
                hero,
                &[
                    (false, "It shows ".into()),
                    (true, "the newest release".into()),
                    (false, ".".into()),
                ],
            );
        }
    }
}

/// The name of the button, under the list: its label above the field.
fn name_field(ui: &mut Ui, at: Rect, way: &mut Way, id: &'static str) {
    let label = ui
        .painter()
        .layout_no_wrap(NAME_LABEL.to_owned(), fonts::text(14.0), SOFT);
    ui.painter().galley(at.left_top(), label, SOFT);
    let field_at = Rect::from_min_max(pos2(at.left(), at.top() + NAME_LABEL_HEIGHT), at.max);
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(field_at));
    let width = field_at.width();
    field::field(
        &mut child,
        Id::NULL.with(id),
        &mut way.projects.name,
        "",
        "",
        width,
    );
}

/// The tile of a project's row or a workflow's row: its name, its line, and a check when chosen.
fn row_ui(ui: &mut Ui, id: Id, row: &Row, chosen: bool) -> bool {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_HEIGHT), Sense::hover());
    let rect = rect.shrink2(vec2(0.0, ROW_GAP / 2.0));
    let response = ui
        .interact(rect, id, Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    nav::register(ui.ctx(), id, rect);
    let name = row.name.clone();
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, name.clone()));
    let painter = ui.painter();
    if chosen {
        painter.rect_filled(rect, key::corners(CORNER), CHOSEN_FACE);
    } else if response.hovered() {
        painter.rect_filled(rect, key::corners(CORNER), HOVER_FACE);
    }
    if response.has_focus() {
        key::outline(painter, rect, CORNER);
    }
    painter.text(
        pos2(rect.left() + 16.0, rect.top() + 12.0),
        egui::Align2::LEFT_TOP,
        &row.name,
        fonts::medium(16.0),
        TEXT,
    );
    painter.text(
        pos2(rect.left() + 16.0, rect.top() + 34.0),
        egui::Align2::LEFT_TOP,
        &row.line,
        fonts::text(14.0),
        SOFT,
    );
    if chosen {
        key::picture(
            painter,
            pos2(rect.right() - 24.0, rect.center().y),
            "check",
            CHECK,
            TEXT,
        );
    }
    response.clicked()
}

/// The page's answer when GitHub did not answer: the words, and "Try again".
/// A list that failed: its words, and "Try again" under them.
pub fn failed(ui: &mut Ui, list: Rect, words: &str, again: impl FnOnce()) -> Step {
    let painter = ui.painter().clone();
    let height = quiet(&painter, list.left_top(), words, list.width());
    let at = Rect::from_min_size(
        pos2(list.left(), list.top() + height + 12.0),
        vec2(150.0, 40.0),
    );
    if parts::button(ui, at, Id::NULL.with("way-project-again"), TRY_AGAIN, None) {
        again();
    }
    Step::Stay
}

/// "Add to deck" on a page that has its answers: the tile is made and added at once.
fn foot_add(
    ui: &mut Ui,
    add: Rect,
    way: &mut Way,
    form: fn(&Way) -> Option<crate::macros::model::MacroForm>,
) -> Step {
    if !add_button(ui, add, ADD_DECK) {
        return Step::Stay;
    }
    match form(way) {
        // A stored tile being changed is saved as the change, as the other pages save theirs.
        Some(made) if way.change.is_some() => Step::Take(Choice::Info, Box::new(made)),
        Some(made) => {
            way.choose(Choice::Info, made);
            Step::Add
        }
        None => Step::Stay,
    }
}

/// "Add to deck" and "Next": the blue key at the bottom right, as the mock-up draws them.
pub(super) fn add_button(ui: &mut Ui, at: Rect, words: &str) -> bool {
    let id = Id::NULL.with("way-project-add");
    nav::register(ui.ctx(), id, at);
    let button = Button {
        lit: true,
        tint: BLUE,
        width: Width::Exact(at.width(), at.height()),
        ..Button::new(id, words)
    };
    key::button(&mut place(ui, at), &button).acted
}

/// The disabled "Add to deck" or "Next": a dark key with its words, which press nothing.
pub(super) fn disabled(ui: &mut Ui, at: Rect, words: &str) {
    let painter = ui.painter();
    painter.rect_filled(at, key::corners(CORNER), TRAY);
    painter.text(
        at.center(),
        egui::Align2::CENTER_CENTER,
        words,
        fonts::medium(15.0),
        SOFT,
    );
}

/// The tile of a release: the project, its name and the release page's kind.
fn release_form(way: &Way) -> Option<crate::macros::model::MacroForm> {
    let project = way.projects.chosen.clone()?;
    let name = way.projects.name.trim().to_string();
    if name.is_empty() {
        return None;
    }
    let pick = Info {
        shows: Some(deck_host::macros::info::Shows::Release),
        project: Some(project),
        ..Info::default()
    };
    named(&pick, &name)
}

/// The tile of a workflow: its project, its file, and the name typed.
fn workflow_form(way: &Way) -> Option<crate::macros::model::MacroForm> {
    let project = way.projects.chosen.clone()?;
    let name = way.projects.name.trim().to_string();
    if name.is_empty() {
        return None;
    }
    let file = match &way.projects.workflow {
        Some(Chosen::One(one)) => Some(one.file.clone()),
        _ => None,
    };
    let pick = Info {
        shows: Some(deck_host::macros::info::Shows::Workflow),
        project: Some(project),
        workflow: file,
        ..Info::default()
    };
    named(&pick, &name)
}

/// The made form of a pick, named as the person named it.
fn named(pick: &Info, name: &str) -> Option<crate::macros::model::MacroForm> {
    let mut form = info_page::form(pick, "").ok()?;
    let shows = pick.shows?;
    results::look(
        &mut form,
        name,
        info_page::ready(shows).picture,
        results::BLUE,
    );
    Some(form)
}
