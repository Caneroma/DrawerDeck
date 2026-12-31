//! What typing finds: the programs, websites, folders, things and keys that
//! match a query, in the order of `results()`, each with the
//! form or the page it leads to. Pure: the PC's programs are given, and the
//! person's folders are read by `person_folders` only. The results themselves
//! are made in `results`.

use std::path::PathBuf;

use deck_host::programs::Program;

use super::level::Inside;
use super::reach::Reach;
use super::results::Make;
use super::results::{
    self as r, AMBER, BLUE, COMMON_KEYS, CYAN, FOLDER_WORDS, GREEN, KEY_WORDS, SHOWN, SITES, SLATE,
    THINGS, VIOLET,
};
use super::sentence::address_text;
use super::{Page, Then};
use crate::buttons::choices::{self, Choice};
use crate::macros::address::stored_address;
use crate::macros::model::{MacroForm, url_problem};

/// Which results are offered: everything, or only what opens something (the
/// last page of "What should it open?").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    Everything,
    Openable,
}

/// The picture of a result: one of the picture set, or the picture of a program
/// of the list, by its place in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Picture {
    Symbol(&'static str),
    Program(usize),
}

/// What a result leads to: a button being made, or a page of the way.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Lead {
    Form(Box<MacroForm>),
    Page(Page),
    /// The Connections section: a connection that is off is switched on there.
    Connections,
    /// The tab "Files and scripts" of "What should it open?".
    Files,
}

/// One result: what to show, and what it leads to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub picture: Picture,
    pub colour: &'static str,
    pub title: String,
    pub line: String,
    pub lead: Lead,
    /// Said when the result is about the browser of a web app.
    pub inside: Option<Inside>,
}

/// A folder of the person, with the picture and colour it is found with. Its
/// name is the last part of its path, as the PC names it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PersonFolder {
    pub icon: &'static str,
    pub colour: &'static str,
    pub path: PathBuf,
}

/// The folders of the person that are on this PC, as the search reads them.
pub fn person_folders() -> Vec<PersonFolder> {
    let places = [
        (dirs::desktop_dir(), "desktop", BLUE),
        (dirs::document_dir(), "file-code", SLATE),
        (dirs::download_dir(), "folder-open", AMBER),
        (dirs::audio_dir(), "music-notes", GREEN),
        (dirs::picture_dir(), "camera", CYAN),
        (dirs::video_dir(), "film-strip", VIOLET),
    ];
    places
        .into_iter()
        .filter_map(|(path, icon, colour)| {
            let path = path?;
            path.is_dir().then_some(PersonFolder { icon, colour, path })
        })
        .collect()
}

/// One result, made when it is shown: results are sorted before they are made,
/// so only the ones shown are built.
type Build<'a> = Box<dyn FnOnce() -> Found + 'a>;

/// `find_counted` without the count: the tests of the search read it this way.
#[cfg(test)]
pub fn find_in(
    query: &str,
    programs: &[Program],
    folders: &[PersonFolder],
    scope: Scope,
    reach: Reach,
) -> Vec<Found> {
    find_counted(query, programs, folders, scope, reach).0
}

/// `find_in`, and how many results were made. Only the ones shown are made, so
/// the number made is never more than `SHOWN`, however many names match.
pub fn find_counted(
    query: &str,
    programs: &[Program],
    folders: &[PersonFolder],
    scope: Scope,
    reach: Reach,
) -> (Vec<Found>, usize) {
    let query = query.trim();
    if query.is_empty() {
        return (Vec::new(), 0);
    }
    // Rank 0 is a whole address; a name that fits is 2 times its fit plus 1, so a
    // program found by the start of its name (rank 1) comes before the words of
    // another (rank 3). The mic and the keys of that program come in between (rank 2).
    let mut hits: Vec<(u8, Build<'_>)> = Vec::new();
    if let Some(found) = whole_address(query) {
        hits.push((0, Box::new(move || found)));
    }
    for (index, program) in programs.iter().enumerate() {
        if let Some(fit) = choices::fit(query, &program.name, &program.also) {
            hits.push((
                rank(fit),
                Box::new(move || r::program_found(index, program)),
            ));
        }
    }
    for site in &SITES {
        if let Some(fit) = choices::fit(query, site.name, site.words) {
            hits.push((rank(fit), Box::new(move || r::site_found(site))));
        }
    }
    for folder in folders {
        let name = r::folder_name(&folder.path);
        if let Some(fit) = choices::fit(query, &name, FOLDER_WORDS) {
            hits.push((rank(fit), Box::new(move || r::folder_found(folder, &name))));
        }
    }
    if let Some(fit) = choices::fit(query, r::FILES_TITLE, r::FILES_WORDS) {
        hits.push((rank(fit), Box::new(r::files_found)));
    }
    if scope == Scope::Everything {
        // An answer from the connections comes after the general ones that fit as well (one step
        // behind), so "mute" offers "Mute my mic" before "OBS: Mute a source"; a better fit still wins.
        for (fit, found) in super::connection::found(query, &super::connection::active_now()) {
            hits.push((rank(fit) + 1, Box::new(move || found)));
        }
        for thing in &THINGS {
            // "Speakers or headset" is offered only where the PC lists outputs to choose from.
            if thing.make == Make::Few && !reach.levels.few {
                continue;
            }
            // A level is offered only where this PC offers its kind: nothing that is not there.
            if let Make::Level(of) = thing.make
                && !super::level::offered(of, reach.levels)
            {
                continue;
            }
            if let Some(fit) = choices::fit(query, thing.title, thing.words) {
                hits.push((rank(fit), Box::new(move || r::thing_found(thing))));
            }
        }
        for (name, chord) in COMMON_KEYS {
            if let Some(fit) = choices::fit(query, name, KEY_WORDS) {
                hits.push((rank(fit), Box::new(move || r::key_found(name, &chord))));
            }
        }
        let keys = |then| Page::Keys { only: None, then };
        let pages = [
            (
                "Press keys",
                "shortcut keyboard hotkey ctrl macro one key",
                "Any shortcut",
                keys(None),
            ),
            (
                "Press keys, on and off",
                "toggle switch dictation vpn record recording",
                "The button shows which",
                keys(Some(Then::OnOff)),
            ),
            (
                "Run a script",
                "code command shell python",
                "If you write your own",
                Page::Script,
            ),
        ];
        // A wheel of keys is offered only where this PC can press keys for it.
        let wheel = reach.levels.keys.then_some((
            "Press keys as a wheel",
            "knob turn zoom scroll dial",
            "Two shortcuts, one each way",
            keys(Some(Then::Wheel)),
        ));
        for (title, words, line, page) in pages.into_iter().chain(wheel) {
            if let Some(fit) = choices::fit(query, title, words) {
                hits.push((
                    rank(fit),
                    Box::new(move || r::page_found(title, line, page)),
                ));
            }
        }
        if query.chars().count() > 1 {
            let first = programs
                .iter()
                .find(|program| choices::fit(query, &program.name, "") == Some(0));
            if let Some(program) = first {
                if reach.levels.program {
                    let index = programs
                        .iter()
                        .position(|other| std::ptr::eq(other, program))
                        .unwrap_or(0);
                    hits.push((
                        2,
                        Box::new(move || r::volume_of_found(index, program, programs)),
                    ));
                }
                if reach.mic {
                    hits.push((2, Box::new(move || r::mic_in_found(program, programs))));
                }
                if reach.keys {
                    hits.push((2, Box::new(move || r::keys_in_found(program))));
                }
            }
        }
    }
    hits.sort_by_key(|(rank, _)| *rank);
    let mut made = 0;
    let found = hits
        .into_iter()
        .take(SHOWN)
        .map(|(_, build)| {
            made += 1;
            build()
        })
        .collect();
    (found, made)
}

fn rank(fit: u8) -> u8 {
    2 * fit + 1
}

/// Whether `query` names a website the way the search takes it: a name with a
/// dot and a top level part of two or more letters, with or without a scheme,
/// and a path after it if wanted. No spaces are looked at here.
fn names_a_site(query: &str) -> bool {
    let lower = query.to_ascii_lowercase();
    let rest = ["https://", "http://"]
        .iter()
        .find_map(|scheme| lower.strip_prefix(scheme))
        .unwrap_or(lower.as_str());
    let host = rest.split('/').next().unwrap_or("");
    match host.rsplit_once('.') {
        Some((name, top)) => {
            !name.is_empty() && top.len() >= 2 && top.bytes().all(|byte| byte.is_ascii_alphabetic())
        }
        None => false,
    }
}

/// The website a whole address opens, when the host takes it.
fn whole_address(query: &str) -> Option<Found> {
    if query.chars().any(char::is_whitespace) || !names_a_site(query) {
        return None;
    }
    let stored = stored_address(query);
    if url_problem(&stored).is_some() {
        return None;
    }
    let shown = address_text(&stored);
    let (name, picture, colour) = match SITES.iter().find(|site| site.address == shown) {
        Some(site) => (site.name.to_string(), site.picture, site.colour),
        None => (choices::website_name_of(&stored), "globe", BLUE),
    };
    let mut form = r::blank_form(Choice::Website);
    form.url = stored;
    r::look(&mut form, &name, picture, colour);
    Some(Found {
        picture: Picture::Symbol("globe"),
        colour: BLUE,
        title: format!("Open {query}"),
        line: "In your browser".into(),
        lead: Lead::Form(Box::new(form)),
        inside: None,
    })
}

#[cfg(test)]
mod tests;
