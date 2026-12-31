//! At each start, the buttons that open a program get its logo as it is now. It
//! runs beside everything else and reads this PC only, never the internet.

use std::sync::Arc;

use super::registry::{DEFAULT_COLOR, LookFrom};
use super::{MacroDefinition, MacroKind, MacroStore};
use crate::programs::logo::{Logo, logo_of};
use crate::programs::{self, Program};

/// The colours a button that opens a program gets by itself: the window's choice
/// "Program", and the one of a button that names none.
const OWN_COLOURS: [&str; 2] = ["#52CDEB", DEFAULT_COLOR];

/// Whether nobody gave `definition` a look of its own. `program` is the one it
/// opens: the app gives a button the picture of that program's kind.
pub fn plain_look(definition: &MacroDefinition, program: Option<&Program>) -> bool {
    let colour = &definition.color;
    let icon = definition.icon.as_str();
    let by_kind = |program| icon.strip_prefix(':') == Some(programs::picture_of(program));
    (matches!(icon, "" | ":rocket-launch" | ":app-window") || program.is_some_and(by_kind))
        && definition.site_icon.is_none()
        && (colour.is_empty()
            || OWN_COLOURS
                .iter()
                .any(|own| own.eq_ignore_ascii_case(colour)))
}

fn takes_program_logo(definition: &MacroDefinition, program: &Program) -> bool {
    match definition.look_from {
        Some(from) => from == LookFrom::Program,
        None => plain_look(definition, Some(program)),
    }
}

/// The program of this PC that `definition` opens.
pub fn program_of<'a>(
    definition: &MacroDefinition,
    programs: &'a [Program],
) -> Option<&'a Program> {
    let (command, args) = (&definition.command, &definition.args);
    match definition.kind {
        MacroKind::Command if programs::is_program(command, args) => {
            programs::listed(programs, command, args)
                .or_else(|| programs::opened_by(programs, command).filter(|_| args.is_empty()))
        }
        MacroKind::Open => programs::opened_by(programs, &definition.file),
        _ => None,
    }
}

/// The logo of the program that `definition` opens. It reads and draws files and
/// can take seconds: call it from a thread that may wait.
pub fn logo_for(definition: &MacroDefinition, programs: &[Program]) -> Option<Logo> {
    logo_of(program_of(definition, programs)?)
}

/// Looks once, on a thread of its own, and returns at once.
pub fn start(store: Arc<MacroStore>) {
    std::thread::spawn(move || {
        let may_open = |d: &MacroDefinition| matches!(d.kind, MacroKind::Command | MacroKind::Open);
        if store.list().iter().any(may_open) {
            let programs = programs::list(&mut |_| {});
            refresh(&store, &programs, logo_of);
        }
    });
}

fn refresh(store: &MacroStore, programs: &[Program], logo: impl Fn(&Program) -> Option<Logo>) {
    let found: Vec<(MacroDefinition, Logo)> = store
        .list()
        .into_iter()
        .filter_map(|definition| {
            let program = program_of(&definition, programs)?;
            if !takes_program_logo(&definition, program) {
                return None;
            }
            let logo = logo(program)?;
            Some((definition, logo))
        })
        .collect();
    if found.is_empty() {
        return;
    }
    if let Err(error) = store.refresh_logos(&found) {
        tracing::warn!(%error, "couldn't save the program logos");
    }
}

#[cfg(test)]
#[path = "logo_refresh_tests.rs"]
mod tests;
