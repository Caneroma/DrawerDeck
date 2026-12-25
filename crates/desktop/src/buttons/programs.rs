//! The PC's programs as the window holds them: read in a thread, searched, and
//! their icons loaded one by one when they come into sight. Which programs
//! there are stays in this window: it is not sent or written anywhere.

use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::thread;

use deck_host::programs::{self, Program};
use eframe::egui::{ColorImage, Context, TextureHandle, TextureOptions};

use super::choices;

/// The most programs "Open right now" holds.
pub const OPEN_NOW: usize = 4;
/// The largest icon file read, the widest picture taken, and the side of the
/// one kept: twice the 34 points it is drawn in.
const ICON_BYTES: u64 = 2 * 1024 * 1024;
const ICON_WIDEST: u32 = 1024;
const ICON_SIDE: u32 = 68;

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
    icons: Icons,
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
        // The thread that reads them ends with its channel.
        self.icons = Icons::default();
    }

    /// The icon of the file at `path`, once it has been loaded.
    pub fn icon(&mut self, ctx: &Context, path: &Path) -> Option<&TextureHandle> {
        self.icons.get(ctx, path)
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

#[derive(Default)]
struct Icons {
    /// None: asked for and not there yet, or not to be had.
    loaded: HashMap<PathBuf, Option<TextureHandle>>,
    wanted: Option<Sender<PathBuf>>,
    coming: Option<Receiver<(PathBuf, Option<ColorImage>)>>,
}

impl Icons {
    fn get(&mut self, ctx: &Context, path: &Path) -> Option<&TextureHandle> {
        while let Some((path, image)) = self.coming.as_ref().and_then(|c| c.try_recv().ok()) {
            let texture = image.map(|image| {
                ctx.load_texture(path.to_string_lossy(), image, TextureOptions::LINEAR)
            });
            self.loaded.insert(path, texture);
        }
        if !self.loaded.contains_key(path) {
            self.loaded.insert(path.to_path_buf(), None);
            let _ = self.loader(ctx).send(path.to_path_buf());
        }
        self.loaded.get(path).and_then(Option::as_ref)
    }

    /// The thread that reads icon files, started at the first one.
    fn loader(&mut self, ctx: &Context) -> &Sender<PathBuf> {
        let ctx = ctx.clone();
        let coming = &mut self.coming;
        self.wanted.get_or_insert_with(|| {
            let (wanted, asked) = channel::<PathBuf>();
            let (send, received) = channel();
            *coming = Some(received);
            // It ends when the window that asks is gone.
            let _ = thread::Builder::new()
                .name("deck-icons".to_string())
                .spawn(move || {
                    for path in asked {
                        let image = picture_of_file(&path);
                        if send.send((path, image)).is_err() {
                            break;
                        }
                        ctx.request_repaint();
                    }
                });
            wanted
        })
    }
}

/// The PNG at `path`, small. None for anything that is not a picture of a
/// sensible size.
fn picture_of_file(path: &Path) -> Option<ColorImage> {
    // Only an ordinary file: a pipe would never end.
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > ICON_BYTES {
        return None;
    }
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .ok()?
        .take(ICON_BYTES)
        .read_to_end(&mut bytes)
        .ok()?;
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes));
    reader.set_format(image::ImageFormat::Png);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(ICON_WIDEST);
    limits.max_image_height = Some(ICON_WIDEST);
    reader.limits(limits);
    let mut picture = reader.decode().ok()?.to_rgba8();
    let longest = picture.width().max(picture.height());
    if longest > ICON_SIDE {
        let side = |of: u32| (of * ICON_SIDE / longest).max(1);
        let (width, height) = (side(picture.width()), side(picture.height()));
        let smaller = image::imageops::FilterType::Triangle;
        picture = image::imageops::resize(&picture, width, height, smaller);
    }
    let size = [picture.width() as usize, picture.height() as usize];
    Some(ColorImage::from_rgba_unmultiplied(size, picture.as_raw()))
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

    #[test]
    fn icons_loaded_for_a_window_that_is_gone_are_not_used_in_the_next() {
        let dir = tempfile::tempdir().expect("temp dir");
        let file = dir.path().join("a.png");
        image::RgbaImage::from_pixel(8, 8, image::Rgba([1, 2, 3, 255]))
            .save(&file)
            .expect("written");
        let mut programs = Programs::fixed(Vec::new(), Vec::new());
        let first = Context::default();
        for _ in 0..200 {
            if programs.icon(&first, &file).is_some() {
                break;
            }
            thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(programs.icon(&first, &file).is_some());
        programs.window_closed();
        let next = Context::default();
        assert!(programs.icon(&next, &file).is_none(), "asked for anew");
    }

    #[test]
    fn an_icon_is_read_small_and_a_file_that_is_no_picture_is_passed_over() {
        let dir = tempfile::tempdir().expect("temp dir");
        let large = dir.path().join("large.png");
        image::RgbaImage::from_pixel(256, 128, image::Rgba([10, 20, 30, 255]))
            .save(&large)
            .expect("written");
        let small = picture_of_file(&large).expect("a picture");
        assert_eq!(small.resolution(), [68, 34]);
        let tiny = dir.path().join("tiny.png");
        image::RgbaImage::from_pixel(32, 32, image::Rgba([10, 20, 30, 255]))
            .save(&tiny)
            .expect("written");
        assert_eq!(
            picture_of_file(&tiny).expect("a picture").resolution(),
            [32, 32]
        );
        let junk = dir.path().join("junk.png");
        std::fs::write(&junk, b"\x89PNG\r\n\x1a\nnot really").expect("written");
        assert!(picture_of_file(&junk).is_none());
        let wide = dir.path().join("wide.png");
        image::RgbaImage::new(1500, 2).save(&wide).expect("written");
        assert!(picture_of_file(&wide).is_none());
        assert!(picture_of_file(dir.path()).is_none());
        assert!(picture_of_file(&dir.path().join("missing.png")).is_none());
    }
}
