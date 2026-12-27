//! A step of a button of several steps as the window makes it: what the page of a
//! step answers (a form and its kind) becomes a step, and a step is shown on the page
//! that changes it, with its answer marked "Now". Pure.

use std::path::Path;

use deck_host::macros::steps::{Action, Step};
use deck_host::programs::OPENER;

use crate::buttons::choices::{self, Choice};
use crate::buttons::edit_model::looks_like;
use crate::macros::address::stored_address;
use crate::macros::command_line::{join_line, split_line};
use crate::macros::model::MacroForm;
use deck_host::macros::registry::MacroKind;

/// The step a page's answer makes, or `None` when the answer is no step of a button:
/// a program, a folder, a website, keys, or a script. `program` is the name of the
/// program the keys go to, when the keys page has one.
pub fn step_of(form: &MacroForm, program: Option<&str>) -> Option<Step> {
    match form.kind {
        MacroKind::Command => {
            if let Some(path) = choices::folder_path(form) {
                let name = format!("Open {}", file_name(&path));
                return Some(Step {
                    name,
                    program: String::new(),
                    action: Action::Open {
                        command: OPENER.to_string(),
                        args: vec![path],
                    },
                });
            }
            let mut words = split_line(&form.program).ok()?.into_iter();
            let command = words.next().filter(|word| !word.is_empty())?;
            Some(Step {
                name: String::new(),
                program: form.label.trim().to_string(),
                action: Action::Open {
                    command,
                    args: words.collect(),
                },
            })
        }
        MacroKind::Url => Some(Step {
            name: String::new(),
            program: String::new(),
            action: Action::Url {
                url: stored_address(&form.url),
            },
        }),
        MacroKind::Hotkey => Some(Step {
            name: String::new(),
            program: program.unwrap_or_default().to_string(),
            action: Action::Keys {
                keys: form.chord.clone(),
                to: form.to.clone(),
            },
        }),
        MacroKind::Script => Some(Step {
            name: String::new(),
            program: String::new(),
            // A script's kind is what its text looks like, unless the form names one.
            action: Action::Script {
                interpreter: form.interpreter.unwrap_or_else(|| looks_like(&form.script)),
                script: form.script.clone(),
            },
        }),
        _ => None,
    }
}

/// The page's answer a step starts with: its choice and form, as the pages of the way
/// hold them. A volume or a wait is not a page's answer, so it gives no form.
pub fn form_of(step: &Step) -> Option<(Choice, MacroForm)> {
    let mut form = MacroForm::default();
    let choice = match &step.action {
        Action::Open { command, args } if command == OPENER => {
            form.kind = MacroKind::Command;
            form.program = join_line(OPENER, args);
            Choice::Folder
        }
        Action::Open { command, args } => {
            form.kind = MacroKind::Command;
            form.program = join_line(command, args);
            form.label.clone_from(&step.program);
            Choice::Program
        }
        Action::Url { url } => {
            form.kind = MacroKind::Url;
            form.url.clone_from(url);
            Choice::Website
        }
        Action::Keys { keys, to } => {
            form.kind = MacroKind::Hotkey;
            form.chord.clone_from(keys);
            form.to.clone_from(to);
            Choice::Keys
        }
        Action::Script {
            interpreter,
            script,
        } => {
            form.kind = MacroKind::Script;
            form.interpreter = Some(*interpreter);
            form.script.clone_from(script);
            Choice::Script
        }
        Action::Volume { .. } | Action::Wait { .. } => return None,
    };
    Some((choice, form))
}

/// The last part of a path, as a folder or a file is named.
fn file_name(path: &str) -> String {
    Path::new(path).file_name().map_or_else(
        || path.to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use deck_host::macros::KeysTo;

    #[test]
    fn a_program_and_a_folder_are_open_steps_with_their_names() {
        let program = MacroForm {
            kind: MacroKind::Command,
            label: "Calculator".into(),
            program: "calc --new".into(),
            ..MacroForm::default()
        };
        let step = step_of(&program, None).expect("a program is a step");
        assert_eq!(
            step.action,
            Action::Open {
                command: "calc".into(),
                args: vec!["--new".into()]
            }
        );
        assert_eq!(step.program, "Calculator");
        let folder = MacroForm {
            kind: MacroKind::Command,
            program: join_line(OPENER, &["/home/me/Downloads".to_string()]),
            ..MacroForm::default()
        };
        let step = step_of(&folder, None).expect("a folder is a step");
        assert_eq!(step.name, "Open Downloads");
        assert_eq!(
            choices::folder_path(&folder).as_deref(),
            Some("/home/me/Downloads")
        );
    }

    #[test]
    fn a_step_gives_back_the_answer_its_page_starts_with() {
        let step = Step {
            name: String::new(),
            program: "OBS".into(),
            action: Action::Keys {
                keys: vec!["ctrl".into(), "f9".into()],
                to: Some(KeysTo {
                    command: "obs".into(),
                    args: Vec::new(),
                }),
            },
        };
        let (choice, form) = form_of(&step).expect("keys have a page");
        assert_eq!(choice, Choice::Keys);
        assert_eq!(step_of(&form, Some("OBS")), Some(step));
        assert_eq!(
            form_of(&Step {
                name: String::new(),
                program: String::new(),
                action: Action::Wait { seconds: 3 },
            }),
            None
        );
    }
}
