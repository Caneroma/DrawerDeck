//! Waiting for the PC's own file window. It is asked from a thread of its own,
//! so that the window here goes on; closing the file window changes nothing.
//! Where there is no file window, a field for the path stands in its place.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::thread;

use deck_host::programs::{self, NoFileWindow};
use eframe::egui::Context;

use super::model::Item;
use super::way::sheet::Find;

/// What the file window answers: nothing when the person closed it.
type Answered = Result<Option<PathBuf>, NoFileWindow>;
/// How the PC is asked for a file, or a folder when true.
pub type Asker = Arc<dyn Fn(bool, &str) -> Answered + Send + Sync>;

/// What the chosen file is for, and for which button.
use super::switch_form::ProgramFor;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Purpose {
    /// A program that is not in the list, for the part of the button `ProgramFor` names.
    Program(Item, ProgramFor),
    /// A program that is not in the list, for a deck that shows itself when it is in front.
    Follow(String),
    /// A program that is not in the list, for a row of "Add this deck?".
    Another(usize),
    /// A deck file, for "New deck: From a file".
    NewDeck,
    /// The folder or file a button opens.
    /// A program or a folder found by its file for the way of making a button,
    /// which stays open until its file is chosen.
    Way(Find),
    /// The file of the button in the column: chosen again, or a script's link to it.
    ButtonFile(Item),
}

pub struct Files {
    /// None: this PC has no file window.
    ask: Option<Asker>,
    coming: Option<(Purpose, Receiver<Answered>)>,
    /// The file window has just turned out not to be there, and what it was for.
    lost: Option<Purpose>,
}

impl Default for Files {
    fn default() -> Self {
        let ask = programs::has_file_window().then(|| Arc::new(programs::choose_file) as Asker);
        Self {
            ask,
            coming: None,
            lost: None,
        }
    }
}

impl Files {
    /// A file window that answers as `ask` does, or none: tests open no real one.
    #[cfg(test)]
    pub fn answering(ask: Option<Asker>) -> Self {
        Self {
            ask,
            coming: None,
            lost: None,
        }
    }

    pub fn there_is_a_window(&self) -> bool {
        self.ask.is_some()
    }

    /// The file window is open and its answer is awaited.
    pub fn waiting(&self) -> bool {
        self.coming.is_some()
    }

    /// Opens the file window, unless one is already awaited.
    pub fn start(&mut self, ctx: &Context, purpose: Purpose, folder: bool, title: &'static str) {
        let Some(ask) = self.ask.clone() else {
            return;
        };
        if self.coming.is_some() {
            return;
        }
        let (send, coming) = channel();
        let ctx = ctx.clone();
        let started = thread::Builder::new()
            .name("deck-file-window".to_string())
            .spawn(move || {
                let _ = send.send(ask(folder, title));
                ctx.request_repaint();
            });
        if started.is_ok() {
            self.coming = Some((purpose, coming));
        }
    }

    /// No longer waits: what the file window answers later is not taken.
    pub fn stop(&mut self) {
        self.coming = None;
    }

    /// The answer of the file window, once it has one: the file chosen, or None
    /// when the person closed the window without a file. A file window that
    /// cannot be had is not asked again: the field stands in its place.
    pub fn answer(&mut self) -> Option<(Purpose, Option<PathBuf>)> {
        let (_, coming) = self.coming.as_ref()?;
        let answer = match coming.try_recv() {
            Ok(answer) => answer,
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => Err(NoFileWindow),
        };
        let (purpose, _) = self.coming.take()?;
        match answer {
            Ok(path) => Some((purpose, path)),
            Err(NoFileWindow) => {
                self.ask = None;
                self.lost = Some(purpose);
                None
            }
        }
    }

    /// Once, when the file window has just turned out not to be there: what it
    /// was for. The field that takes its place is wanted for it.
    pub fn just_lost(&mut self) -> Option<Purpose> {
        self.lost.take()
    }
}

/// What a file chosen as a program stands for, or why it cannot be started.
pub fn program_of_file(path: &std::path::Path) -> Result<programs::Program, &'static str> {
    let text = path.to_str().ok_or("This file's name cannot be used.")?;
    let meta = std::fs::metadata(path).map_err(|_| "This file is not on this PC.")?;
    if !meta.is_file() {
        return Err("That is a folder. Choose a program.");
    }
    let lower = text.to_ascii_lowercase();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if meta.permissions().mode() & 0o111 == 0 {
            return Err(if lower.ends_with(".appimage") {
                "This AppImage is not allowed to run yet. In its properties, allow it to run as a program. Then choose it again."
            } else {
                "This file is not allowed to run as a program. Choose a program, or allow it in the file's properties."
            });
        }
    }
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let ending = [".appimage", ".exe", ".sh", ".bin", ".run"]
        .iter()
        .find(|ending| lower.ends_with(*ending))
        .map_or(0, |ending| ending.len());
    let name = name.get(..name.len() - ending).unwrap_or(&name);
    let name = programs::clean_name(name);
    Ok(programs::Program {
        name: if name.is_empty() {
            "Program".to_string()
        } else {
            name
        },
        command: text.to_string(),
        ..programs::Program::default()
    })
}

#[cfg(test)]
mod tests {
    #[cfg(unix)]
    use super::*;

    #[cfg(unix)]
    #[test]
    fn a_file_is_a_program_only_when_it_may_be_run_and_says_why_when_not() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().expect("temp dir");
        let app = dir.path().join("Notes-1.2.AppImage");
        std::fs::write(&app, b"x").expect("write");
        let refused = program_of_file(&app).expect_err("no right to run");
        assert!(refused.contains("AppImage") && refused.contains("allow it to run"));
        std::fs::set_permissions(&app, std::fs::Permissions::from_mode(0o755)).expect("mode");
        let program = program_of_file(&app).expect("a program");
        assert_eq!(program.name, "Notes-1.2");
        assert_eq!(program.command, app.to_str().expect("text"));
        assert!(program.args.is_empty());

        let text = dir.path().join("letter.txt");
        std::fs::write(&text, b"x").expect("write");
        assert!(program_of_file(&text).is_err());
        assert!(program_of_file(dir.path()).is_err());
        assert!(program_of_file(&dir.path().join("gone")).is_err());
    }
}
