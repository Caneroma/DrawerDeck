//! The PC's programs as the window holds them: read in a thread, searched, and
//! their icons loaded one by one when they come into sight. Which programs
//! there are stays in this window: it is not sent or written anywhere.

use std::collections::HashMap;
use std::path::Path;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::thread;

use deck_host::macros::MacroDefinition;
use deck_host::macros::logo_refresh::program_of;
use deck_host::programs::{self, Program};
use eframe::egui::{Context, TextureHandle};

use super::choices;
use super::logos::{Logos, Source, State};

/// The most programs "Open right now" holds.
pub const OPEN_NOW: usize = 4;
enum Found {
    /// What has been read so far, while the rest is still being read.
    Partly(Vec<Program>),
    All(Vec<Program>, Vec<usize>),
}

/// Which programs use a microphone now, or play sound now, for a way that is
/// chosen. Read in a thread of its own; unknown when this PC cannot tell.
#[derive(Default)]
enum Mic {
    #[default]
    Unasked,
    Reading(Receiver<Option<Vec<Program>>>),
    Known(Vec<Program>),
    Unknown,
}

impl Mic {
    /// Takes in what the thread has sent, when it has.
    fn take_in(&mut self) {
        let Mic::Reading(coming) = self else {
            return;
        };
        match coming.try_recv() {
            Ok(found) => *self = found.map_or(Mic::Unknown, Mic::Known),
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => *self = Mic::Unknown,
        }
    }
}

/// The programs, and what is on its way.
#[derive(Default)]
pub struct Programs {
    list: Vec<Program>,
    /// The places in `list` of those open now.
    open: Vec<usize>,
    /// The whole list has been read once.
    read: bool,
    coming: Option<Receiver<Found>>,
    /// A list given once, never read from the PC.
    fixed: bool,
    mic: Mic,
    playing: Mic,
    pub logos: Logos,
    /// Counts every change of `list`, so that a search over it can be kept until it changes.
    version: u64,
}

impl Programs {
    /// A list of its own, with `open` of them open: nothing is read from the PC.
    #[cfg(test)]
    pub fn fixed(list: Vec<Program>, open: Vec<usize>) -> Self {
        Self {
            list,
            open,
            read: true,
            fixed: true,
            ..Self::default()
        }
    }

    /// The program that the button `definition` opens.
    pub fn of_definition(&self, definition: &MacroDefinition) -> Option<&Program> {
        program_of(definition, &self.list)
    }

    /// Reads the list again in a thread of its own. The one that is there stays
    /// until the new one has come.
    pub fn refresh(&mut self, ctx: &Context) {
        if self.fixed || self.coming.is_some() {
            return;
        }
        let (send, coming) = channel();
        let ctx = ctx.clone();
        let started = thread::Builder::new()
            .name("deck-programs".to_string())
            .spawn(move || {
                let list = programs::list(&mut |partly| {
                    let _ = send.send(Found::Partly(partly.to_vec()));
                    ctx.request_repaint();
                });
                let open = programs::running(&list);
                let _ = send.send(Found::All(list, open));
                ctx.request_repaint();
            });
        if started.is_ok() {
            self.coming = Some(coming);
        }
    }

    /// Reads the list if it has not been read and is not being read.
    pub fn refresh_once(&mut self, ctx: &Context) {
        if !self.asked() {
            self.refresh(ctx);
        }
    }

    /// Reads which programs of the list use a microphone now, in a thread of its
    /// own. Nothing is started again while the reading goes on.
    pub fn refresh_mic(&mut self, ctx: &Context) {
        if matches!(self.mic, Mic::Reading(_)) {
            return;
        }
        let (send, coming) = channel();
        let ctx = ctx.clone();
        let list = self.list.clone();
        let started = thread::Builder::new()
            .name("deck-mic-users".to_string())
            .spawn(move || {
                let users = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .ok()
                    .and_then(|runtime| runtime.block_on(programs::mic_users(&list)));
                let found = users.map(|users| {
                    users
                        .iter()
                        .filter_map(|user| user.program.and_then(|at| list.get(at).cloned()))
                        .collect()
                });
                let _ = send.send(found);
                ctx.request_repaint();
            });
        if started.is_ok() {
            self.mic = Mic::Reading(coming);
        }
    }

    /// Reads which programs use a microphone, once, when it is first wanted.
    pub fn ensure_mic(&mut self, ctx: &Context) {
        if matches!(self.mic, Mic::Unasked) {
            self.refresh_mic(ctx);
        }
    }

    /// Reads which programs play sound now, in a thread of its own.
    pub fn refresh_playing(&mut self, ctx: &Context) {
        if self.fixed || matches!(self.playing, Mic::Reading(_)) {
            return;
        }
        let (send, coming) = channel();
        let ctx = ctx.clone();
        let list = self.list.clone();
        let started = thread::Builder::new()
            .name("deck-playing".to_string())
            .spawn(move || {
                let found = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .ok()
                    .and_then(|runtime| runtime.block_on(programs::playing(&list)));
                let _ = send.send(found);
                ctx.request_repaint();
            });
        if started.is_ok() {
            self.playing = Mic::Reading(coming);
        }
    }

    /// The programs that play sound now, as they were read; none while unknown.
    pub fn playing(&self) -> Vec<Program> {
        match &self.playing {
            Mic::Known(found) => found.clone(),
            _ => Vec::new(),
        }
    }

    /// The places in the list of the programs that use a microphone now, as they
    /// were read; none while they are unknown.
    pub fn mic_places(&self) -> Vec<usize> {
        let Mic::Known(found) = &self.mic else {
            return Vec::new();
        };
        let mut places: Vec<usize> = found
            .iter()
            .filter_map(|program| self.list.iter().position(|listed| listed == program))
            .collect();
        places.dedup();
        places
    }

    /// Whether this PC cannot tell which programs use a microphone.
    pub fn mic_unknown(&self) -> bool {
        matches!(self.mic, Mic::Unknown)
    }

    /// Takes in what the thread has sent.
    pub fn poll(&mut self) {
        self.mic.take_in();
        self.playing.take_in();
        let Some(coming) = &self.coming else {
            return;
        };
        loop {
            match coming.try_recv() {
                // A list that is read again is not replaced by part of the new one.
                Ok(Found::Partly(list)) if !self.read => {
                    self.list = list;
                    self.version += 1;
                }
                Ok(Found::Partly(_)) => {}
                Ok(Found::All(list, open)) => {
                    self.list = list;
                    self.open = open;
                    self.read = true;
                    self.version += 1;
                    self.logos.forget_changed();
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => return,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => break,
            }
        }
        self.coming = None;
    }

    /// Whether the list has been asked for at least once.
    pub fn asked(&self) -> bool {
        self.read || self.coming.is_some()
    }

    pub fn loading(&self) -> bool {
        !self.read && self.coming.is_some()
    }

    pub fn list(&self) -> &[Program] {
        &self.list
    }

    /// Changes whenever `list` changes.
    pub fn version(&self) -> u64 {
        self.version
    }

    /// The places of the programs open now, A to Z, at most `OPEN_NOW`: the
    /// last started ones.
    pub fn open_now(&self) -> Vec<usize> {
        let mut open: Vec<usize> = self.open.iter().copied().take(OPEN_NOW).collect();
        open.sort_unstable();
        open
    }

    /// The program a button with `command` and `args` starts, and how many of
    /// the arguments are the program's own.
    pub fn of(&self, command: &str, args: &[String]) -> Option<(&Program, usize)> {
        choices::match_program(&self.list, command, args)
            .map(|(index, own)| (&self.list[index], own))
    }

    /// The pictures belong to the window they were made for, and go with it.
    pub fn window_closed(&mut self) {
        self.logos.window_closed();
    }

    /// The logo of the picture file at `path`, once it has been read.
    pub fn icon(&mut self, ctx: &Context, path: &Path) -> Option<TextureHandle> {
        match self.logos.state(ctx, &Source::File(path.to_path_buf())) {
            State::Got(got) => Some(got.texture.clone()),
            State::Waiting | State::No => None,
        }
    }
}

/// The places in `list` of the programs `query` finds, A to Z, and the place
/// among them of the one that fits best.
pub fn search(list: &[Program], query: &str) -> (Vec<usize>, Option<usize>) {
    let found: Vec<(usize, u8)> = list
        .iter()
        .enumerate()
        .filter_map(|(index, p)| Some((index, choices::fit(query, &p.name, &p.also)?)))
        .collect();
    let best = (0..found.len()).min_by_key(|&at| found[at].1);
    (found.into_iter().map(|(index, _)| index).collect(), best)
}

/// Those of `list` that have a name another one has too: they are told apart by
/// their program's file.
pub fn shared_names(list: &[Program]) -> Vec<bool> {
    let mut count: HashMap<String, usize> = HashMap::new();
    let key = |p: &Program| programs::order_key(&p.name);
    for program in list {
        *count.entry(key(program)).or_default() += 1;
    }
    list.iter().map(|p| count[&key(p)] > 1).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn program(name: &str, also: &str, command: &str) -> Program {
        Program {
            name: name.into(),
            also: also.into(),
            command: command.into(),
            ..Program::default()
        }
    }

    #[test]
    fn programs_are_found_by_their_name_first_and_by_other_words_for_them() {
        let list = [
            program("Calculator", "math sums", "calc"),
            program("Chromium", "web browser", "chromium"),
            program("Éditeur de texte", "Text Editor", "edit"),
            program("Web camera", "video", "cam"),
        ];
        let found = |query: &str| {
            let (shown, best) = search(&list, query);
            let names: Vec<&str> = shown.iter().map(|&i| list[i].name.as_str()).collect();
            (names, best.map(|at| list[shown[at]].name.as_str()))
        };
        assert_eq!(found("").0.len(), 4);
        assert_eq!(found("").1, Some("Calculator"));
        assert_eq!(
            found("web"),
            (vec!["Chromium", "Web camera"], Some("Web camera"))
        );
        assert_eq!(
            found("editeur"),
            (vec!["Éditeur de texte"], Some("Éditeur de texte"))
        );
        assert_eq!(found("sums").1, Some("Calculator"));
        assert_eq!(found("calc").1, Some("Calculator"));
        assert_eq!(found("nothing"), (vec![], None));
    }

    #[test]
    fn programs_with_one_name_are_told_apart() {
        let list = [
            program("Files", "", "files"),
            program("files", "", "other"),
            program("Music", "", "music"),
        ];
        assert_eq!(shared_names(&list), [true, true, false]);
    }

    #[test]
    fn open_right_now_holds_the_four_last_started_from_a_to_z() {
        let list = (0..9).map(|n| program(&format!("p{n}"), "", "x")).collect();
        let programs = Programs::fixed(list, vec![7, 2, 8, 0, 5, 1]);
        assert_eq!(programs.open_now(), [0, 2, 7, 8]);
    }
}
