//! The logos buttons take from their program or website: read or fetched beside the window,
//! kept, and given to a button that is to have one.

use std::collections::HashMap;
use std::io::Cursor;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;
use std::time::SystemTime;

use deck_host::macros::logo_refresh::program_of;
use deck_host::macros::registry::{LookFrom, MacroKind};
use deck_host::macros::{MacroDefinition, MacroService, MacroStore};
use deck_host::programs::Program;
use deck_host::programs::logo::{Logo, logo_of_file};
use eframe::egui::{ColorImage, Context, TextureHandle, TextureOptions};

use super::ButtonsView;
use super::edit_save;
use super::model::Item;
use super::programs::Programs;
use super::way::Made;
use super::way::made::takes_logo;

/// The side a logo is kept at: twice the largest it is drawn in.
const SIDE: u32 = 68;

/// Where a logo comes from.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Source {
    /// The picture file of a program of this PC.
    File(PathBuf),
    /// A website's address.
    Site(String),
}

pub struct Got {
    pub logo: Logo,
    pub texture: TextureHandle,
}

#[derive(Clone)]
pub enum State {
    Waiting,
    /// There is none to be had.
    No,
    Got(Rc<Got>),
}

/// The source of the logo of the button `definition`: its website, or the program it opens.
pub fn source_of(definition: &MacroDefinition, programs: &[Program]) -> Option<(Source, LookFrom)> {
    if definition.kind == MacroKind::Url {
        let url = definition.url.trim();
        return (!url.is_empty()).then(|| (Source::Site(url.to_string()), LookFrom::Site));
    }
    let picture = program_of(definition, programs)?.picture.clone()?;
    Some((Source::File(picture), LookFrom::Program))
}

/// What a logo's note calls where it comes from: the website's host or the program's name.
pub fn name_of(definition: &MacroDefinition, programs: &[Program]) -> Option<String> {
    if definition.kind == MacroKind::Url {
        return Some(super::adding::host_of(&definition.url));
    }
    Some(program_of(definition, programs)?.name.clone())
}

/// The logo a button being made will take, with whether it takes its colour too. Asking for it
/// reads the program's file or, for a website, asks the website.
pub fn of_made(ctx: &Context, programs: &mut Programs, made: &Made) -> Option<(Rc<Got>, bool)> {
    let colour = takes_logo(made)?;
    let (source, _) = source_of(&made.form.to_definition(&[]), programs.list())?;
    match programs.logos.state(ctx, &source) {
        State::Got(got) => Some((got, colour)),
        State::Waiting | State::No => None,
    }
}

type Fetch = Arc<dyn Fn(&str) -> Option<Logo> + Send + Sync>;
type Answer = (Source, Option<(Logo, ColorImage)>);

/// The website's logo: the only request this window makes to the internet for one.
#[cfg(not(test))]
fn fetch_website(url: &str) -> Option<Logo> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .ok()?;
    runtime
        .block_on(deck_host::macros::icons::fetch_logo(url))
        .ok()
}

/// A test never goes to the internet.
#[cfg(test)]
fn fetch_website(_url: &str) -> Option<Logo> {
    None
}

/// A button that is to take the logo of `source` when it is there, unless it has changed since it
/// was `seen`.
struct Wanted {
    seen: MacroDefinition,
    source: Source,
    from: LookFrom,
    /// The person chose a colour: only the picture is taken.
    own_colour: bool,
}

pub struct Logos {
    /// What was asked for, and the time of change its file had then.
    asked: HashMap<Source, (Option<SystemTime>, State)>,
    send: Sender<Answer>,
    coming: Receiver<Answer>,
    /// The thread that reads program files, one after the other.
    files: Option<Sender<PathBuf>>,
    fetch: Fetch,
    wanted: Vec<Wanted>,
    /// The pictures the stored buttons show, by their hash.
    stored: HashMap<String, Option<TextureHandle>>,
}

impl Default for Logos {
    fn default() -> Self {
        let (send, coming) = channel();
        Self {
            asked: HashMap::new(),
            send,
            coming,
            files: None,
            fetch: Arc::new(fetch_website),
            wanted: Vec::new(),
            stored: HashMap::new(),
        }
    }
}

impl Logos {
    /// Uses `fetch` for websites.
    #[cfg(test)]
    pub fn with_fetch(fetch: impl Fn(&str) -> Option<Logo> + Send + Sync + 'static) -> Self {
        Self {
            fetch: Arc::new(fetch),
            ..Self::default()
        }
    }

    /// The logo of `source`; asked for once, when it is first wanted. Never blocks.
    pub fn state(&mut self, ctx: &Context, source: &Source) -> State {
        self.take_in(ctx);
        if let Some((_, state)) = self.asked.get(source) {
            return state.clone();
        }
        self.asked
            .insert(source.clone(), (time_of(source), State::Waiting));
        match source {
            Source::File(path) => {
                let _ = self.reader(ctx).send(path.clone());
            }
            Source::Site(url) => {
                let (url, fetch) = (url.clone(), Arc::clone(&self.fetch));
                let (send, ctx) = (self.send.clone(), ctx.clone());
                let _ = thread::Builder::new()
                    .name("deck-site-logo".to_string())
                    .spawn(move || {
                        let found = fetch(&url).and_then(shown);
                        let _ = send.send((Source::Site(url), found));
                        ctx.request_repaint();
                    });
            }
        }
        State::Waiting
    }

    /// Asks again the next time, whatever the last answer was.
    pub fn again(&mut self, source: &Source) {
        self.asked.remove(source);
    }

    /// Forgets the logos of files that have changed, when the programs are read again.
    pub fn forget_changed(&mut self) {
        self.asked
            .retain(|source, (changed, _)| *changed == time_of(source));
    }

    fn take_in(&mut self, ctx: &Context) {
        while let Ok((source, found)) = self.coming.try_recv() {
            let Some((_, state)) = self.asked.get_mut(&source) else {
                continue;
            };
            *state = match found {
                Some((logo, image)) => State::Got(Rc::new(Got {
                    logo,
                    texture: ctx.load_texture("button-logo", image, TextureOptions::LINEAR),
                })),
                None => State::No,
            };
        }
    }

    /// The thread that reads program files, started at the first one. It ends when the window
    /// that asks is gone.
    fn reader(&mut self, ctx: &Context) -> &Sender<PathBuf> {
        let (answer, ctx) = (self.send.clone(), ctx.clone());
        self.files.get_or_insert_with(|| {
            let (files, asked) = channel::<PathBuf>();
            let _ = thread::Builder::new()
                .name("deck-logos".to_string())
                .spawn(move || {
                    for path in asked {
                        let found = logo_of_file(&path).and_then(shown);
                        if answer.send((Source::File(path), found)).is_err() {
                            break;
                        }
                        ctx.request_repaint();
                    }
                });
            files
        })
    }

    /// Keeps the button `seen` in mind: it takes the logo of `source` as soon as that is there.
    pub fn want(
        &mut self,
        seen: MacroDefinition,
        source: Source,
        from: LookFrom,
        own_colour: bool,
    ) {
        self.wanted.retain(|wanted| wanted.seen.id != seen.id);
        self.wanted.push(Wanted {
            seen,
            source,
            from,
            own_colour,
        });
    }

    /// Stores the logos that have come on the buttons that wait for them, and returns the ids of
    /// those it gave one. A button changed meanwhile keeps what it has.
    pub fn give(&mut self, ctx: &Context, store: &MacroStore) -> Vec<String> {
        let mut given = Vec::new();
        for wanted in std::mem::take(&mut self.wanted) {
            let got = match self.state(ctx, &wanted.source) {
                State::Waiting => {
                    self.wanted.push(wanted);
                    continue;
                }
                State::No => continue,
                State::Got(got) => got,
            };
            let Some(now) = store.list().into_iter().find(|d| d.id == wanted.seen.id) else {
                continue;
            };
            if !unchanged(&now, &wanted.seen) {
                continue;
            }
            let id = now.id.clone();
            let stored = if wanted.own_colour {
                let mut button = now;
                button.icon.clear();
                store
                    .upsert(button)
                    .and_then(|()| store.set_site_icon(&id, &got.logo.png, "image/png"))
            } else {
                store.set_logo(&id, &got.logo, wanted.from)
            };
            match stored {
                Ok(()) => given.push(id),
                Err(error) => tracing::warn!(%error, "couldn't save a logo"),
            }
        }
        given
    }

    /// Reads the picture of the stored hash `hash`, once.
    pub fn keep_stored(
        &mut self,
        ctx: &Context,
        hash: &str,
        read: impl FnOnce() -> Option<Vec<u8>>,
    ) {
        if !self.stored.contains_key(hash) {
            let texture = read()
                .and_then(|png| picture(&png))
                .map(|image| ctx.load_texture("stored-logo", image, TextureOptions::LINEAR));
            self.stored.insert(hash.to_string(), texture);
        }
    }

    pub fn of_hash(&self, hash: &str) -> Option<&TextureHandle> {
        self.stored.get(hash).and_then(Option::as_ref)
    }

    /// The pictures belong to the window they were made for. The buttons still waiting keep
    /// waiting.
    pub fn window_closed(&mut self) {
        let (fetch, wanted) = (Arc::clone(&self.fetch), std::mem::take(&mut self.wanted));
        *self = Self {
            fetch,
            wanted,
            ..Self::default()
        };
    }
}

/// Whether the button still looks and opens as it did.
fn unchanged(now: &MacroDefinition, seen: &MacroDefinition) -> bool {
    (&now.icon, &now.color, &now.site_icon, now.look_from)
        == (&seen.icon, &seen.color, &seen.site_icon, seen.look_from)
        && (now.kind, &now.command, &now.args, &now.file, &now.url)
            == (seen.kind, &seen.command, &seen.args, &seen.file, &seen.url)
}

fn time_of(source: &Source) -> Option<SystemTime> {
    match source {
        Source::File(path) => std::fs::metadata(path)
            .and_then(|meta| meta.modified())
            .ok(),
        Source::Site(_) => None,
    }
}

fn shown(logo: Logo) -> Option<(Logo, ColorImage)> {
    let image = picture(&logo.png)?;
    Some((logo, image))
}

/// A logo's PNG (or a stored picture) as the window draws it.
fn picture(png: &[u8]) -> Option<ColorImage> {
    let mut reader = image::ImageReader::new(Cursor::new(png));
    reader.set_format(image::ImageFormat::Png);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(1024);
    limits.max_image_height = Some(1024);
    reader.limits(limits);
    let mut picture = reader.decode().ok()?.to_rgba8();
    let longest = picture.width().max(picture.height());
    if longest > SIDE {
        let side = |of: u32| (of * SIDE / longest).max(1);
        let (width, height) = (side(picture.width()), side(picture.height()));
        let smaller = image::imageops::FilterType::Triangle;
        picture = image::imageops::resize(&picture, width, height, smaller);
    }
    let size = [picture.width() as usize, picture.height() as usize];
    Some(ColorImage::from_rgba_unmultiplied(size, picture.as_raw()))
}

impl ButtonsView {
    /// The stored button `id`, whose program or website the person has just chosen, takes its
    /// logo: now when it is there, else as soon as it comes.
    pub(super) fn want_logo(
        &mut self,
        ctx: &Context,
        store: &MacroStore,
        id: &str,
        own_colour: bool,
    ) {
        let Some(seen) = store.list().into_iter().find(|d| d.id == id) else {
            return;
        };
        if let Some((source, from)) = source_of(&seen, self.programs.list()) {
            self.programs.logos.want(seen, source, from, own_colour);
            self.give_logos(ctx, store);
        }
    }

    /// Stores the logos that have come, and shows one in the open column at once.
    pub(super) fn give_logos(&mut self, ctx: &Context, store: &MacroStore) {
        for id in self.programs.logos.give(ctx, store) {
            ctx.request_repaint();
            if self.edit.item != Some(Item::Stored(id.clone())) {
                continue;
            }
            if let Some(stored) = store.list().into_iter().find(|d| d.id == id) {
                let seen = self.edit.loaded.as_ref().map(edit_save::form_of_stored);
                let form = &mut self.edit.form;
                // What was changed in the column and is not stored yet stays there.
                let own_picture = seen.as_ref().is_some_and(|seen| {
                    (&seen.icon, &seen.site_icon) != (&form.icon, &form.site_icon)
                });
                let own_colour = seen
                    .as_ref()
                    .is_some_and(|seen| !seen.colour.eq_ignore_ascii_case(&form.colour));
                if !own_picture {
                    form.icon.clone_from(&stored.icon);
                    form.site_icon.clone_from(&stored.site_icon);
                }
                if !own_colour {
                    form.colour.clone_from(&stored.color);
                }
                if !own_picture && !own_colour {
                    form.look_from = stored.look_from;
                }
                self.edit.loaded = Some(stored);
            }
        }
    }

    /// Reads the stored pictures the keys and the column show.
    pub(super) fn keep_pictures(
        &mut self,
        ctx: &Context,
        defs: &[MacroDefinition],
        service: &MacroService,
    ) {
        for def in defs.iter().filter(|def| def.icon.is_empty()) {
            if let Some(hash) = &def.site_icon {
                self.programs.logos.keep_stored(ctx, hash, || {
                    service
                        .site_icon(&def.id)
                        .ok()
                        .map(|icon| icon.data.clone())
                });
            }
        }
    }
}

#[cfg(test)]
#[path = "logos_tests.rs"]
mod tests;
