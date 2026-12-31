//! The programs of a Windows PC: the shortcuts of the two start menu folders.
//! A button starts the shortcut itself, so nothing inside it is read.

use std::path::{Path, PathBuf};

use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System};

use super::shortcut::{self, short_name as short};
use super::{OPENER, Program, RunsAs, clean_name, order_key, sorted};

const MOST_SHORTCUTS: usize = 4000;
const DEEPEST: usize = 6;

pub fn list(partly: &mut dyn FnMut(&[Program])) -> Vec<Program> {
    let _ = partly;
    let folders: Vec<PathBuf> = ["APPDATA", "PROGRAMDATA"]
        .iter()
        .filter_map(std::env::var_os)
        .map(|base| Path::new(&base).join(r"Microsoft\Windows\Start Menu\Programs"))
        .collect();
    let mut programs: Vec<Program> = Vec::new();
    for folder in &folders {
        walk(folder, 0, &mut programs);
    }
    // The person's own folder comes first: of two with one name, theirs counts.
    let mut seen = std::collections::HashSet::new();
    programs.retain(|program| seen.insert(order_key(&program.name)));
    sorted(programs)
}

fn walk(folder: &Path, depth: usize, out: &mut Vec<Program>) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if depth < DEEPEST {
                walk(&path, depth + 1, out);
            }
            continue;
        }
        let shortcut = path
            .extension()
            .is_some_and(|end| end.eq_ignore_ascii_case("lnk"));
        let name = path
            .file_stem()
            .map(|stem| clean_name(&stem.to_string_lossy()))
            .unwrap_or_default();
        let Some(text) = path.to_str() else {
            continue;
        };
        if !shortcut || name.is_empty() || name.to_ascii_lowercase().starts_with("uninstall") {
            continue;
        }
        if out.len() >= MOST_SHORTCUTS {
            return;
        }
        let shortcut = shortcut::of_file(&path);
        out.push(Program {
            runs_as: RunsAs {
                names: shortcut::names_for(shortcut.as_ref(), &short(&name)),
                ..RunsAs::default()
            },
            name,
            command: OPENER.to_string(),
            args: vec![text.to_string()],
            picture: Some(path.clone()),
            ..Program::default()
        });
    }
}

/// The programs whose name a running process file carries, the last started first.
pub fn running(programs: &[Program]) -> Vec<usize> {
    let mut system = System::new();
    system.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing());
    let mut open: Vec<(u64, usize)> = programs
        .iter()
        .enumerate()
        .filter_map(|(index, program)| {
            system
                .processes()
                .values()
                .filter(|process| {
                    let file = process.name().to_string_lossy();
                    let file = short(file.strip_suffix(".exe").unwrap_or(&file));
                    program.runs_as.names.contains(&file)
                })
                .map(|process| process.start_time())
                .min()
                .map(|started| (started, index))
        })
        .collect();
    open.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    open.into_iter().map(|(_, index)| index).collect()
}
