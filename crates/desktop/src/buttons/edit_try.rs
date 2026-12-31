//! Try it for real, the way a press on the phone does it. Stored changes are written first. A
//! button that asks first asks here too. The result shows above Try it: Running
//! with its time, "It worked." with how long it took, or "It did not work." with
//! the reason and what to do. What it said opens the last 20 lines.

use deck_host::macros::MacroError;
use deck_host::macros::registry::MacroKind;
use deck_protocol::MacroRunState;
use eframe::egui::{self, Align2, Id, Rect, RichText, Ui, UiBuilder, pos2};
use tokio::runtime::Handle;

use super::choices::Choice;
use super::edit::EditState;
use super::edit_model::{
    Outcome, fault_of, folder_outcome, heading, last_lines, named_failure, outcome_of, sentence,
};
use super::edit_save::{not_ready_of, stored_form};
use super::model::Item;
use super::steps_start;
use super::{ButtonsView, Snapshot};
use crate::host::MacroHandles;
use crate::look::colors::{BLUE, CORAL, DONE, PANEL, RUNNING, SLATE, SOFT, TEXT, TRAY};
use crate::look::fonts;
use crate::look::key::{self, Button, Width};
use crate::macros::ops::describe;

/// Between Try it and Delete, which are equally wide.
const FOOT_BUTTON_GAP: f32 = 10.0;
/// The room a result box keeps inside, and the text sizes in it.
const INSET: f32 = 16.0;
/// How often a running result is drawn again, in seconds.
const TICK: std::time::Duration = std::time::Duration::from_millis(200);
/// The last lines of output that What it said shows.
const SAID_LINES: usize = 20;

/// What the card's Try it or Stop did.
pub enum Foot {
    Try,
    Stop,
    Nothing,
}

/// What the question's buttons did.
pub enum Asked {
    Yes,
    No,
    Nothing,
}

pub fn try_id() -> Id {
    Id::NULL.with("buttons-edit-try")
}

/// Try it, or Stop while the button's script runs, in the card of the column.
/// Stop keeps the place of Try it.
pub fn try_stop(ui: &mut Ui, running: bool, starting: bool) -> Foot {
    let button = if running {
        Button {
            picture: Some("stop-circle"),
            words: Some("Stop"),
            width: Width::Fit,
            ..Button::new(try_id(), "Stop")
        }
    } else if starting {
        Button {
            picture: Some("play"),
            words: Some("One moment"),
            width: Width::Fit,
            ..Button::new(try_id(), "One moment")
        }
    } else {
        Button {
            picture: Some("play"),
            words: Some("Try it"),
            width: Width::Fit,
            ..Button::new(try_id(), "Try it")
        }
    };
    if key::button(ui, &button).acted {
        if running {
            Foot::Stop
        } else if starting {
            Foot::Nothing
        } else {
            Foot::Try
        }
    } else {
        Foot::Nothing
    }
}

/// The question a button that asks first shows: "Turn off the PC?" with "Yes, do
/// it" and "No". When it appears the keyboard is on "No"; Esc says no.
pub fn ask(ui: &mut Ui, rect: Rect, name: &str, appeared: bool) -> Asked {
    let mut asked = Asked::Nothing;
    ui.painter().rect_filled(rect, key::corners(14.0), PANEL);
    let inner = rect.shrink(INSET);
    ui.painter().text(
        pos2(inner.left(), inner.top()),
        Align2::LEFT_TOP,
        format!("{name}?"),
        fonts::medium(17.0),
        TEXT,
    );
    let row = Rect::from_min_max(pos2(inner.left(), inner.bottom() - 44.0), inner.max);
    let yes_id = Id::NULL.with("buttons-edit-ask-yes");
    let no_id = Id::NULL.with("buttons-edit-ask-no");
    ui.scope_builder(UiBuilder::new().max_rect(row), |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = FOOT_BUTTON_GAP;
            let yes = Button {
                words: Some("Yes, do it"),
                lit: true,
                tint: CORAL,
                width: Width::Exact(row.width() - 120.0 - FOOT_BUTTON_GAP, 44.0),
                ..Button::new(yes_id, "Yes, do it")
            };
            if key::button(ui, &yes).acted {
                asked = Asked::Yes;
            }
            let no = Button {
                words: Some("No"),
                tint: SLATE,
                width: Width::Exact(120.0, 44.0),
                ..Button::new(no_id, "No")
            };
            if key::button(ui, &no).acted {
                asked = Asked::No;
            }
        });
    });
    key::answers(ui, &[yes_id, no_id], appeared.then_some(1));
    if ui.input(|i| i.key_pressed(eframe::egui::Key::Escape)) {
        asked = Asked::No;
    }
    asked
}

/// The result above Try it. Returns true when What it said is pressed.
/// `next` is the line a try adds after "It worked." (`edit_model::next_call_line`).
pub fn result(
    ui: &mut Ui,
    rect: Rect,
    outcome: &Outcome,
    can_say: bool,
    next: Option<&str>,
) -> bool {
    if matches!(outcome, Outcome::Running { .. }) {
        ui.ctx().request_repaint_after(TICK);
    }
    let mut said = false;
    ui.painter().rect_filled(rect, key::corners(14.0), TRAY);
    let inner = rect.shrink(INSET);
    let colour = match outcome {
        Outcome::Running { .. } | Outcome::Open { .. } => RUNNING,
        Outcome::Worked { .. } => DONE,
        Outcome::Failed { .. } => CORAL_WORDS,
        Outcome::NotReady { .. } | Outcome::Stopped => SOFT,
    };
    ui.scope_builder(UiBuilder::new().max_rect(inner), |ui| {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(heading(outcome))
                    .font(fonts::medium(17.0))
                    .color(colour),
            );
            if can_say {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let said_button = Button {
                        words: Some("What it said"),
                        tint: SLATE,
                        width: Width::Exact(140.0, 36.0),
                        ..Button::new(Id::NULL.with("buttons-edit-said"), "What it said")
                    };
                    said = key::button(ui, &said_button).acted;
                });
            }
        });
        let (first, second) = match outcome {
            Outcome::Running { elapsed } | Outcome::Open { elapsed } => {
                (elapsed.to_string(), String::new())
            }
            Outcome::Worked { took } => (took.clone(), next.unwrap_or("").to_string()),
            Outcome::Stopped => (String::new(), String::new()),
            Outcome::Failed { reason, help } => (reason.clone(), help.clone()),
            Outcome::NotReady { reason } => (reason.clone(), String::new()),
        };
        if !first.is_empty() {
            ui.label(RichText::new(first).font(fonts::text(15.0)).color(TEXT));
        }
        if !second.is_empty() {
            ui.label(RichText::new(second).font(fonts::text(13.0)).color(SOFT));
        }
    });
    said
}

/// What it said: the last lines the run printed, in the fixed-width font. Returns
/// true when Done is pressed.
pub fn what_said(ui: &mut Ui, edit: &EditState, snap: &Snapshot) -> bool {
    let output = edit
        .run_id
        .as_ref()
        .and_then(|run_id| snap.runs.iter().find(|run| run.run_id == *run_id))
        .map(|run| run.output_tail.clone())
        .unwrap_or_default();
    ui.spacing_mut().item_spacing.y = 8.0;
    ui.label(
        RichText::new("What it said")
            .font(fonts::medium(20.0))
            .color(TEXT),
    );
    let text = last_lines(&output, SAID_LINES);
    let shown = if text.is_empty() {
        "Nothing was printed.".to_string()
    } else {
        text
    };
    egui::Frame::NONE
        .fill(TRAY)
        .corner_radius(key::corners(14.0))
        .inner_margin(egui::Margin::symmetric(12, 10))
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("buttons-edit-said-text")
                .max_height((ui.available_height() - 60.0).max(60.0))
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.label(RichText::new(shown).font(fonts::fixed(13.0)).color(TEXT));
                });
        });
    let done = Button {
        words: Some("Done"),
        lit: true,
        tint: BLUE,
        width: Width::Exact(120.0, 44.0),
        ..Button::new(Id::NULL.with("buttons-edit-said-done"), "Done")
    };
    key::button(ui, &done).acted
}

/// The failed words: the coral of the deck's failed buttons, lighter than the failed face.
const CORAL_WORDS: egui::Color32 = egui::Color32::from_rgb(0xFF, 0x7A, 0x66);

impl ButtonsView {
    /// Try it: writes the stored changes, says why it cannot run yet, asks first
    /// when the button asks, and otherwise runs it.
    pub(crate) fn try_edit(
        &mut self,
        handles: &MacroHandles,
        snap: &Snapshot,
        runtime: Option<&Handle>,
        ctx: &egui::Context,
    ) {
        let store = handles.store.as_ref();
        self.flush_before_leaving(store, snap);
        self.edit.run_id = None;
        self.edit.refused = None;
        self.edit.what_said = false;
        let choice = self.edit.choice;
        let Some(Item::Stored(id)) = self.edit.item.clone() else {
            let reason = not_ready_of(choice, &stored_form(&self.edit.form), &snap.defs)
                .unwrap_or_else(|| "it is not saved yet.".to_string());
            let reason = sentence(&reason);
            self.edit.refused = Some(Outcome::NotReady { reason });
            return;
        };
        let others: Vec<_> = snap
            .defs
            .iter()
            .filter(|definition| definition.id != id)
            .cloned()
            .collect();
        if let Some(reason) = not_ready_of(choice, &stored_form(&self.edit.form), &others) {
            self.edit.refused = Some(Outcome::NotReady {
                reason: sentence(&reason),
            });
            return;
        }
        if self.edit.form.confirm {
            self.edit.asking = true;
            self.edit.ask_fresh = true;
            return;
        }
        self.run_edit(handles, runtime, ctx);
    }

    /// Starts the chosen button's run through the service, as a phone's press does.
    pub(crate) fn run_edit(
        &mut self,
        handles: &MacroHandles,
        runtime: Option<&Handle>,
        ctx: &egui::Context,
    ) {
        let Some(Item::Stored(id)) = self.edit.item.clone() else {
            return;
        };
        // A button of several steps is tried as its steps are, from the stored button, on the runtime:
        // the answer is taken in a later frame, and nothing waits here.
        if self.edit.choice == Choice::Steps {
            if self.edit.starting.is_some() {
                return;
            }
            let Some(definition) = handles.service.definition(&id) else {
                self.edit.refused = Some(refused_outcome(MacroError::NotFound(id)));
                return;
            };
            match runtime {
                Some(runtime) => {
                    self.edit.run_id = None;
                    self.edit.refused = None;
                    self.edit.starting = Some(steps_start::begin(
                        runtime,
                        handles.service.clone(),
                        definition,
                        true,
                        ctx.clone(),
                    ));
                }
                None => {
                    self.edit.refused = Some(refused_outcome(MacroError::Internal(
                        "the steps cannot start without the runtime".to_string(),
                    )));
                }
            }
            return;
        }
        // Runs spawn tasks on the host runtime, so it must be entered here.
        let _entered = runtime.map(Handle::enter);
        match handles.service.run(&id, true) {
            Ok(ack) => {
                self.edit.run_id = Some(ack.run_id);
                self.edit.refused = None;
            }
            Err(error) => {
                // The program from before is still open: its run is the answer.
                let open = (self.is_program() && matches!(error, MacroError::Busy))
                    .then(|| handles.service.catalog().runs)
                    .and_then(|runs| {
                        runs.into_iter().find(|run| {
                            run.macro_id == id && run.state == MacroRunState::Running as i32
                        })
                    });
                self.edit.refused = open.is_none().then(|| refused_outcome(error));
                self.edit.run_id = open.map(|run| run.run_id);
            }
        }
    }

    /// Whether the button in the column opens a program.
    pub(crate) fn is_program(&self) -> bool {
        self.edit.form.kind == MacroKind::Command
            || (self.edit.form.kind == MacroKind::Open && !self.edit.form.quiet)
    }

    /// What the result box shows now: the run that was started, or why it did not start.
    pub(crate) fn current_outcome(&self, snap: &Snapshot) -> Option<Outcome> {
        if let Some(refused) = &self.edit.refused {
            return Some(refused.clone());
        }
        let run_id = self.edit.run_id.as_ref()?;
        match snap.runs.iter().find(|run| run.run_id == *run_id) {
            Some(run) => Some(folder_outcome(
                named_failure(
                    outcome_of(run, snap.now, self.is_program()),
                    self.edit.form.to.as_ref(),
                    self.programs.list(),
                ),
                self.edit.choice == Choice::Folder && fault_of(run).is_none(),
            )),
            None => Some(Outcome::Running {
                elapsed: "0:00".to_string(),
            }),
        }
    }
}

/// A run that could not start, in plain words.
pub(crate) fn refused_outcome(error: MacroError) -> Outcome {
    match error {
        MacroError::Busy => Outcome::Failed {
            reason: "This button is already running.".to_string(),
            help: "Wait for it to finish, then try again.".to_string(),
        },
        other => Outcome::Failed {
            reason: describe(other),
            help: String::new(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_busy_button_says_so_and_what_to_do() {
        assert_eq!(
            refused_outcome(MacroError::Busy),
            Outcome::Failed {
                reason: "This button is already running.".into(),
                help: "Wait for it to finish, then try again.".into(),
            }
        );
    }
}
