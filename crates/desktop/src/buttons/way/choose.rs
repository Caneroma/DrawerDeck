//! What the pages of "What should it open?" and "What should your button do?"
//! decide when a result is taken, and the lists the program tab shows. Pure.

use std::path::Path;

use deck_host::programs::Program;

use super::Page;
use super::find::{Found, Lead, PersonFolder};
use super::results;
use crate::buttons::choices::{self, Choice};
use crate::buttons::files;
use crate::macros::model::MacroForm;

/// What taking a result does: a button that the way makes itself (a program, a
/// website or a folder, with its form), or a page of the way.
#[derive(Clone, Debug, PartialEq)]
pub enum Taken {
    Here(Choice, Box<MacroForm>),
    /// A page of the way that the result leads to.
    Page(Page),
    /// The Connections section: the way closes and the window goes there.
    Connections,
    /// The tab for files and scripts.
    Files,
}

/// A result taken: the way makes the button itself, or goes on to the page the
/// result leads to.
pub fn took(found: Found) -> Taken {
    match found.lead {
        Lead::Form(form) => Taken::Here(choices::of_form(&form), form),
        Lead::Page(page) => Taken::Page(page),
        Lead::Connections => Taken::Connections,
        Lead::Files => Taken::Files,
    }
}

/// The button of the program at `index` of the list.
pub fn listed(index: usize, program: &Program) -> Result<(Choice, Box<MacroForm>), &'static str> {
    match took(results::program_found(index, program)) {
        Taken::Here(choice, form) => Ok((choice, form)),
        _ => Err("This file cannot be a program button yet."),
    }
}

/// The program a file is, chosen in the PC's file window, as the way makes it: a
/// program button of it, or why the file cannot be one.
pub fn program_file(path: &Path) -> Result<(Choice, Box<MacroForm>), &'static str> {
    let program = files::program_of_file(path)?;
    listed(0, &program)
}

/// The folder or the file chosen in the PC's file window, as a button that opens
/// it. A file's picture is an article, a folder's a folder.
pub fn folder_file(path: &Path) -> Result<(Choice, Box<MacroForm>), &'static str> {
    if path.to_str().is_none() {
        return Err("This file's name cannot be used.");
    }
    let file = path.is_file();
    let folder = PersonFolder {
        icon: if file { "article" } else { "folder-open" },
        colour: if file { results::SLATE } else { results::AMBER },
        path: path.to_path_buf(),
    };
    let name = results::folder_name(path);
    match took(results::folder_found(&folder, &name)) {
        Taken::Here(choice, form) => Ok((choice, form)),
        _ => Err("This file cannot be a button yet."),
    }
}

/// The address a name stands for when "Is it a website?" is taken: the name in
/// small letters with no spaces, and ".com" after it.
pub fn guess_address(query: &str) -> String {
    let name: String = query.trim().to_lowercase().split_whitespace().collect();
    format!("{name}.com")
}

/// The programs of the program tab: the ones open now, in the order given, then
/// all the others from A to Z without capitals. Each is a place in `list`, and
/// an open one is listed only once.
pub fn open_lists(list: &[Program], open: &[usize]) -> (Vec<usize>, Vec<usize>) {
    let now: Vec<usize> = open.iter().copied().filter(|at| *at < list.len()).collect();
    let mut all: Vec<usize> = (0..list.len()).filter(|at| !now.contains(at)).collect();
    all.sort_by_cached_key(|at| list[*at].name.to_lowercase());
    (now, all)
}

#[cfg(test)]
#[path = "choose_tests.rs"]
mod tests;
