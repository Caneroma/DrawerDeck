//! The app buttons of OBS, Docker and Steam, made on their connection's page. A card
//! makes its button at once (Record, Go live, Save the last minute), or leads to "Which
//! ...?": the list of what it acts on (scenes, a source, the mic, a container, a project,
//! a game). The lists come from the program's link (`Listing`); a press on a row makes
//! the form, which goes to "This is your button" like every other made button.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use eframe::egui::{
    self, Color32, ColorImage, Context, Id, Rect, Role, Sense, TextureHandle, TextureOptions, Ui,
    WidgetInfo, pos2, vec2,
};

use super::connection::Card;
use super::find::Lead;
use super::parts::{self, scrolled};
use super::results::{BLUE, CORAL, CYAN, GREEN, SLATE, VIOLET};
use super::sheet::Step;
use super::{Page, Way};
use crate::buttons::app_tile;
use crate::buttons::choices::Choice;
use crate::buttons::overlay::Search as Field;
use crate::look::colors::{PANEL, SOFT, TEXT};
use crate::look::{fonts, key};
use crate::macros::model::MacroForm;
use deck_host::apps::{AppLink, AppLinks, AppName, AppSpec, Does, Problem, Target};
use deck_host::macros::registry::MacroKind;

/// The most scenes one button can switch between.
pub const MAX_SCENES: usize = 4;
const ROW_HEIGHT: f32 = 58.0;
const ROW_GAP: f32 = 4.0;
const CORNER: f32 = 14.0;
const CHOSEN_FACE: Color32 = Color32::from_rgb(0x27, 0x34, 0x4F);
const HOVER_FACE: Color32 = Color32::from_rgb(0x1E, 0x2A, 0x42);
const CHECK: f32 = 20.0;
const LIST_GAP: f32 = 14.0;
const NONE_FOUND: &str = "Nothing here yet.";
const WAITING: &str = "One moment";
const FAILED: &str = "The program did not answer. Try again later.";
const ADD_WORDS: &str = "Next";
const SEARCH_HINT: &str = "Search";
const GAMES_HINT: &str = "Search your games";
const DOCKER_QUESTION: &str = "What should it start and stop?";
/// Docker's two kinds on one list, the whole projects first.
const DOCKER_KINDS: [(Does, &str); 2] = [
    (Does::Project, "Whole projects"),
    (Does::Container, "One container"),
];
const HEADING_HEIGHT: f32 = 30.0;
const SECTION_GAP: f32 = 10.0;
const GAMES_SENTENCE: &str = "DrawerDeck reads the list from Steam on this PC. Nothing is sent.";
/// Between two games, and the narrowest a game is in a row of three.
const GAME_GAP: f32 = 12.0;
const GAME_LEAST: f32 = 128.0;

/// The look of a card of an app's connection page: its name, its line, the words the
/// search finds it by, its picture and its colour.
pub struct AppCard {
    pub title: &'static str,
    pub line: &'static str,
    pub words: &'static str,
    pub picture: &'static str,
    pub colour: &'static str,
}

const fn a_card(
    title: &'static str,
    line: &'static str,
    words: &'static str,
    picture: &'static str,
    colour: &'static str,
) -> AppCard {
    AppCard {
        title,
        line,
        words,
        picture,
        colour,
    }
}

/// The card of the camera: a source that shows or hides, with its own name and picture.
pub const CAMERA: AppCard = a_card(
    "Show or hide the camera",
    "Camera on or off",
    "camera webcam show hide",
    "video-camera",
    CYAN,
);

/// The card of one thing an app button does.
pub fn card(does: Does) -> AppCard {
    match does {
        Does::Scenes => a_card(
            "Switch the scene",
            "Pick a scene by name",
            "scene scenes switch",
            "squares-four",
            BLUE,
        ),
        Does::Record => a_card(
            "Start or stop recording",
            "Shows how long it runs",
            "record recording rec",
            "record",
            CORAL,
        ),
        Does::Live => a_card(
            "Go live or stop",
            "Asks you first",
            "go live stream broadcast",
            "broadcast",
            CORAL,
        ),
        Does::SourceMute => a_card(
            "Mute a source",
            "The mic, or any source",
            "mute mic source silent",
            "speaker-slash",
            SLATE,
        ),
        Does::Sound => a_card(
            "Change the volume of a source",
            "A wheel for one source",
            "volume sound level wheel mic",
            "speaker-high",
            CYAN,
        ),
        Does::Replay => a_card(
            "Save the last minute",
            "Keeps a replay",
            "replay save minute clip",
            "clock-counter-clockwise",
            VIOLET,
        ),
        Does::Source => a_card(
            "Show or hide a source",
            "Turn it on or off in OBS",
            "source show hide",
            "app-window",
            BLUE,
        ),
        Does::Container => a_card(
            "A container",
            "Starts or stops one",
            "container docker start stop",
            "cube",
            CYAN,
        ),
        Does::Project => a_card(
            "A whole project",
            "Starts or stops all its containers",
            "project compose all",
            "folder-open",
            BLUE,
        ),
        Does::Play => a_card(
            "A game",
            "Starts it in Steam",
            "game play steam",
            "steam-logo",
            SLATE,
        ),
        Does::Voice => a_card(
            "Voice",
            "Who is in your channel, and for how long",
            "voice channel discord who speaks people",
            "discord-logo",
            VIOLET,
        ),
        Does::MicLevel => a_card(
            "Input Volume",
            "A wheel, from 0 to 100%",
            "mic level volume wheel discord microphone input",
            "microphone",
            SLATE,
        ),
        Does::SoundLevel => a_card(
            "Output Volume",
            "A wheel, from 0 to 200%",
            "sound level volume wheel discord speakers output",
            "speaker-high",
            CYAN,
        ),
        Does::MicDevice => a_card(
            "Input Device",
            "Two to four mics side by side",
            "mic device microphone input choose discord",
            "arrow-clockwise",
            BLUE,
        ),
        Does::SoundDevice => a_card(
            "Output Device",
            "Headset or speakers, side by side",
            "sound output device speakers headphones headset choose discord",
            "headphones",
            SLATE,
        ),
        Does::PushToTalk => a_card(
            "Push to Talk",
            "On, or Voice Activity",
            "push to talk voice activity discord",
            "hand-palm",
            GREEN,
        ),
        Does::Mute => a_card(
            "Mute",
            "Mutes your mic, or opens it again",
            "mute mic discord microphone",
            "microphone",
            GREEN,
        ),
        Does::Deafen => a_card(
            "Deafen",
            "Mutes Discord for you, or lets you hear it",
            "deafen sound headphones discord mute",
            "headphones",
            GREEN,
        ),
        Does::Join => a_card(
            "Join",
            "Joins a channel you choose",
            "join channel discord voice",
            "arrow-right",
            BLUE,
        ),
        Does::Leave => a_card(
            "Leave",
            "Leaves the channel you are in",
            "leave hang up channel discord",
            "phone-disconnect",
            CORAL,
        ),
    }
}

/// Whether a made or stored button is the camera card's: a source under the camera's picture.
pub fn is_camera(form: &MacroForm) -> bool {
    form.app
        .as_ref()
        .is_some_and(|spec| spec.does == Does::Source)
        && form.icon.strip_prefix(':') == Some(CAMERA.picture)
}

/// The name, picture and colour DrawerDeck itself gave the app button `form`: its target's name
/// (as the list says it, when the list is here), else the card's.
pub fn own_look(form: &MacroForm) -> Option<(String, &'static str, &'static str)> {
    let spec = form.app.as_ref()?;
    if is_camera(form) {
        return Some(("Camera".to_string(), CAMERA.picture, CAMERA.colour));
    }
    let (plain, picture, colour) = made_look(spec.does);
    let name = if spec.target.is_empty() || spec.targets.len() > 1 {
        plain.to_string()
    } else {
        target_name(spec.does, &spec.target)
    };
    Some((name, picture, colour))
}

/// The name of `target`: the list's, else the last part of a `scene/source`.
fn target_name(does: Does, target: &str) -> String {
    let listed = match listing(does) {
        Listing::Got(rows) => rows.into_iter().find(|row| row.id == target),
        _ => None,
    };
    listed.map_or_else(
        || target.rsplit('/').next().unwrap_or_default().to_string(),
        |row| row.name,
    )
}

/// "Change" on a stored button with a target opens its list with what it has now chosen;
/// returns that list's page.
pub fn changing(pick: &mut Pick, form: &MacroForm) -> Option<Page> {
    let spec = form.app.as_ref().filter(|spec| needs_target(spec.does))?;
    let camera = is_camera(form);
    let targets = if several(spec.does) && !spec.targets.is_empty() {
        spec.targets.clone()
    } else {
        vec![spec.target.clone()]
    };
    pick.open(spec.does, camera);
    pick.changing = true;
    if is_docker(spec.does) {
        pick.kind = Some(spec.does);
    }
    pick.chosen = targets
        .into_iter()
        .filter(|target| !target.is_empty())
        .map(|target| {
            // A game's or a channel's id says nothing: until the list is here the button's name stands.
            let name = if matches!(spec.does, Does::Play | Does::Join) {
                form.label.clone()
            } else {
                target_name(spec.does, &target)
            };
            Row {
                id: target,
                name,
                line: String::new(),
            }
        })
        .collect();
    Some(if camera {
        Page::Camera
    } else {
        Page::App(spec.does)
    })
}

/// What the column says of a button whose target is still to be chosen (a deck file saved
/// without its projects' names).
pub fn unchosen(form: &MacroForm) -> Option<String> {
    let spec = form.app.as_ref()?;
    (needs_target(spec.does) && spec.target.is_empty())
        .then(|| "Choose which one with Change.".to_string())
}

/// The question the list page of `does` asks.
pub fn question(does: Does) -> &'static str {
    match does {
        Does::Scenes => "Which scenes?",
        Does::Container | Does::Project => DOCKER_QUESTION,
        Does::Play => "Which game?",
        Does::Join => "Which channel?",
        Does::MicDevice => "Which input devices?",
        Does::SoundDevice => "Which output devices?",
        _ => "Which source?",
    }
}

/// The name, picture and colour a made button of `does` starts with, when its target gives none.
pub fn made_look(does: Does) -> (&'static str, &'static str, &'static str) {
    match does {
        Does::Record => ("Record", "record", CORAL),
        Does::Live => ("Go live", "broadcast", CORAL),
        Does::Source => ("Source", "app-window", BLUE),
        Does::SourceMute => ("Mute", "microphone", GREEN),
        Does::Mute => ("Mute", "microphone", GREEN),
        Does::Deafen => ("Deafen", "headphones", GREEN),
        Does::Leave => ("Leave", "phone-disconnect", CORAL),
        Does::Voice => ("Voice", "discord-logo", VIOLET),
        _ => {
            let card = card(does);
            (card.title, card.picture, card.colour)
        }
    }
}

/// The look of an app's card; none for the cards of the other connections.
pub fn look_of_card(card: &Card) -> Option<AppCard> {
    match card {
        Card::App(does) => Some(self::card(*does)),
        Card::Camera => Some(CAMERA),
        Card::Tile(_) | Card::Open => None,
    }
}

/// Whether the card's button acts on a thing the person chooses on a list first.
pub fn needs_target(does: Does) -> bool {
    !matches!(
        does,
        Does::Record
            | Does::Live
            | Does::Replay
            | Does::Mute
            | Does::Deafen
            | Does::Leave
            | Does::Voice
            | Does::MicLevel
            | Does::SoundLevel
            | Does::PushToTalk
    )
}

/// The form of a button that makes `does` for `target` (none for the ones that need none),
/// named after the target when it has a `name`.
pub fn form(does: Does, target: &str, name: &str) -> Option<MacroForm> {
    let spec = AppSpec::new(does.app(), does, target).ok()?;
    let (plain, picture, colour) = made_look(does);
    Some(MacroForm {
        kind: MacroKind::App,
        label: if name.is_empty() { plain } else { name }.to_string(),
        icon: format!(":{picture}"),
        colour: colour.to_string(),
        app: Some(spec),
        ..MacroForm::default()
    })
}

/// Where a card of an app connection leads: its list, or its button made at once.
pub fn lead(does: Does) -> Option<Lead> {
    if needs_target(does) {
        return Some(Lead::Page(Page::App(does)));
    }
    form(does, "", "").map(|made| Lead::Form(Box::new(made)))
}

/// What a press on a card does: its list, or its button made at once.
pub fn take(way: &mut Way, does: Does) -> Step {
    if needs_target(does) {
        way.apps = Pick::default();
        return Step::Forward(Page::App(does));
    }
    match form(does, "", "") {
        Some(made) => Step::Take(Choice::App, Box::new(made)),
        None => Step::Stay,
    }
}

/// What a press on the camera card does: the list of the sources.
pub fn take_camera(way: &mut Way) -> Step {
    way.apps = Pick::default();
    Step::Forward(Page::Camera)
}

/// A picture that could not be had is asked for again after this long.
const AGAIN: Duration = Duration::from_secs(5);

type Pictures = HashMap<String, (Option<TextureHandle>, Instant)>;

/// Games' pictures by their number: read and decoded off the drawing thread, and kept for
/// as long as this is (a list page, or the window's deck).
#[derive(Clone, Default)]
pub struct Art(Arc<Mutex<Pictures>>);

impl std::fmt::Debug for Art {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Art({})", lock(&self.0).len())
    }
}

impl Art {
    /// The picture of the game `id`, once it is there; asks for it the first time.
    pub fn get(&self, id: &str) -> Option<TextureHandle> {
        let source = lock(&SOURCE).clone()?;
        let link = source.links.get(AppName::Steam)?;
        self.load(id, link, &source.runtime, &source.ctx)
    }

    fn load(
        &self,
        id: &str,
        link: Arc<dyn AppLink>,
        runtime: &tokio::runtime::Handle,
        ctx: &Context,
    ) -> Option<TextureHandle> {
        let mut held = lock(&self.0);
        if let Some((texture, asked)) = held.get(id)
            && (texture.is_some() || asked.elapsed() < AGAIN)
        {
            return texture.clone();
        }
        held.insert(id.to_string(), (None, Instant::now()));
        let (art, id, ctx) = (self.clone(), id.to_string(), ctx.clone());
        runtime.spawn_blocking(move || {
            let image = link
                .picture(&id)
                .and_then(|bytes| image::load_from_memory(&bytes).ok())
                .map(|picture| {
                    let picture = picture.to_rgba8();
                    let size = [picture.width() as usize, picture.height() as usize];
                    ColorImage::from_rgba_unmultiplied(size, &picture)
                });
            let texture = image
                .map(|image| ctx.load_texture(format!("game-{id}"), image, TextureOptions::LINEAR));
            lock(&art.0).insert(id, (texture, Instant::now()));
            ctx.request_repaint();
        });
        None
    }
}

/// What the list page has chosen: the search, and the names chosen (one, or up to
/// `MAX_SCENES` for a scene button).
#[derive(Debug, Default)]
pub struct Pick {
    pub field: Field,
    pub chosen: Vec<Row>,
    /// The sources are listed for the camera card: its button looks as a camera.
    pub camera: bool,
    /// The pictures of the games shown, while this list is.
    pub art: Art,
    /// The action whose list the choice was made on.
    does: Option<Does>,
    /// Docker's list holds two kinds: the one of the row chosen.
    pub kind: Option<Does>,
    /// The list was opened on a stored button: it keeps the look it has.
    changing: bool,
}

impl Pick {
    /// The list page of `does` opens: a choice made on another list is let go.
    pub fn open(&mut self, does: Does, camera: bool) {
        if self.does != Some(does) || self.camera != camera {
            *self = Pick {
                camera,
                does: Some(does),
                ..Pick::default()
            };
        }
    }
}

/// One thing the list shows: a scene, a source, a container, a project, a game.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub id: String,
    pub name: String,
    pub line: String,
}

/// The rows of a list while the program answers; a failure says the program's own words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Listing {
    Waiting,
    Failed(&'static str),
    Got(Vec<Row>),
}

/// The links the lists ask, the runtime they ask on and the context woken by an answer.
struct Source {
    links: AppLinks,
    runtime: tokio::runtime::Handle,
    ctx: Context,
    lists: Mutex<HashMap<&'static str, Slot>>,
}

#[derive(Default)]
struct Slot {
    answer: Option<Listing>,
    asking: bool,
}

static SOURCE: Mutex<Option<Arc<Source>>> = Mutex::new(None);

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Joins the program links to the lists, once: the first call with the host's links makes them.
pub fn join(links: AppLinks, runtime: tokio::runtime::Handle, ctx: Context) {
    let mut source = lock(&SOURCE);
    if source.is_none() {
        *source = Some(Arc::new(Source {
            links,
            runtime,
            ctx,
            lists: Mutex::new(HashMap::new()),
        }));
    }
}

/// The rows a page of `does` lists. Waiting until the links are joined and answered.
pub fn listing(does: Does) -> Listing {
    let source = lock(&SOURCE).clone();
    let answer = source.and_then(|source| {
        lock(&source.lists)
            .get(does.as_str())
            .and_then(|slot| slot.answer.clone())
    });
    answer.unwrap_or(Listing::Waiting)
}

/// The Discord voice the window shows: the real link's, or on a dev host the pretended one.
pub fn voice_now() -> Option<deck_protocol::Voice> {
    let real = lock(&SOURCE)
        .as_ref()
        .and_then(|source| source.links.discord())
        .map(|discord| discord.voice_for_device());
    real.or_else(deck_host::apps::pretend::voice_from_env)
}

/// The picture of a person in the voice channel, by the wire id the voice shows; None when the link
/// keeps none of it (yet).
pub fn picture_now(wire: &str) -> Option<Arc<Vec<u8>>> {
    lock(&SOURCE)
        .as_ref()
        .and_then(|source| source.links.discord())
        .and_then(|discord| discord.picture_for(wire))
}

/// A page opened again asks once more: its last list is cleared, and the page asks as it shows.
pub fn reopen(does: Does) {
    if let Some(source) = lock(&SOURCE).clone() {
        let mut lists = lock(&source.lists);
        let both = DOCKER_KINDS.map(|(kind, _)| kind);
        let asked = if is_docker(does) {
            &both[..]
        } else {
            std::slice::from_ref(&does)
        };
        for does in asked {
            let slot = lists.entry(does.as_str()).or_default();
            if !slot.asking {
                slot.answer = None;
            }
        }
    }
}

/// Asks the program's link what `does` can choose, on the runtime, once at a time.
pub fn request(does: Does) {
    let Some(source) = lock(&SOURCE).clone() else {
        return;
    };
    {
        let mut lists = lock(&source.lists);
        let slot = lists.entry(does.as_str()).or_default();
        if std::mem::replace(&mut slot.asking, true) {
            return;
        }
        slot.answer = Some(Listing::Waiting);
    }
    let Some(link) = source.links.get(does.app()) else {
        finish(&source, does, Listing::Failed(FAILED));
        return;
    };
    let answering = source.clone();
    source.runtime.spawn(async move {
        let answer = answer_of(link.targets(does).await);
        finish(&answering, does, answer);
    });
}

/// How many answers have come: what is made from a list is made again when this changes.
static ANSWERS: AtomicU64 = AtomicU64::new(0);

pub fn answers() -> u64 {
    ANSWERS.load(Ordering::Relaxed)
}

/// The games as the list has them; asked for when it was never asked.
pub fn games() -> Vec<Row> {
    match listing(Does::Play) {
        Listing::Got(rows) => rows,
        Listing::Waiting => {
            request(Does::Play);
            Vec::new()
        }
        Listing::Failed(_) => Vec::new(),
    }
}

/// The voice channels as the list has them; asked for when it was never asked.
pub fn channels() -> Vec<Row> {
    match listing(Does::Join) {
        Listing::Got(rows) => rows,
        Listing::Waiting => {
            request(Does::Join);
            Vec::new()
        }
        Listing::Failed(_) => Vec::new(),
    }
}

fn finish(source: &Source, does: Does, answer: Listing) {
    {
        let mut lists = lock(&source.lists);
        let slot = lists.entry(does.as_str()).or_default();
        slot.answer = Some(answer);
        slot.asking = false;
    }
    ANSWERS.fetch_add(1, Ordering::Relaxed);
    source.ctx.request_repaint();
}

/// The list an answer of the program makes: its targets as rows, or its problem's words.
pub fn answer_of(answer: Result<Vec<Target>, Problem>) -> Listing {
    match answer {
        Ok(targets) => Listing::Got(
            targets
                .into_iter()
                .map(|target| Row {
                    id: target.id,
                    name: target.name,
                    line: target.line,
                })
                .collect(),
        ),
        Err(problem) => Listing::Failed(problem.0),
    }
}

/// The rows that fit the search: every word typed is in the name or the line, ignoring case.
pub fn matching(rows: &[Row], query: &str) -> Vec<Row> {
    let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    rows.iter()
        .filter(|row| {
            let text = format!("{} {}", row.name, row.line).to_lowercase();
            words.iter().all(|word| text.contains(word))
        })
        .cloned()
        .collect()
}

/// Whether a button of `does` takes several rows of its list, in the order they are picked.
pub fn several(does: Does) -> bool {
    matches!(does, Does::Scenes | Does::MicDevice | Does::SoundDevice)
}

/// How many rows a button of `does` takes at least: two devices, one of anything else.
pub fn least(does: Does) -> usize {
    if matches!(does, Does::MicDevice | Does::SoundDevice) {
        2
    } else {
        1
    }
}

/// The line under a device list that has fewer rows than a choice needs, None when it has enough.
pub fn short_of(does: Does, rows: usize) -> Option<&'static str> {
    if rows >= least(does) {
        return None;
    }
    match does {
        Does::MicDevice => Some("Discord lists only one mic."),
        Does::SoundDevice => Some("Discord lists only one headset."),
        _ => None,
    }
}

/// Chooses a row: one for a button, and for a scene or device button up to `MAX_SCENES` in
/// the order picked, a scene chosen again is taken off. Returns whether the choice changed.
pub fn choose(pick: &mut Pick, does: Does, row: &Row) -> bool {
    if several(does) {
        if let Some(at) = pick.chosen.iter().position(|chosen| chosen.id == row.id) {
            pick.chosen.remove(at);
        } else if pick.chosen.len() < MAX_SCENES {
            pick.chosen.push(row.clone());
        } else {
            return false;
        }
    } else {
        pick.chosen = vec![row.clone()];
    }
    true
}

/// The button made from a page's choice: one target, or the scenes chosen, as the form keeps them.
pub fn button_of(does: Does, pick: &Pick) -> Option<MacroForm> {
    let does = pick.kind.filter(|_| is_docker(does)).unwrap_or(does);
    let first = pick.chosen.first()?;
    let many = several(does) && pick.chosen.len() > 1;
    let name = if many { "" } else { first.name.as_str() };
    let mut made = form(does, &first.id, name)?;
    if several(does)
        && let Some(spec) = made.app.as_mut()
    {
        spec.targets = pick.chosen.iter().map(|row| row.id.clone()).collect();
    }
    if does == Does::Source && (pick.camera || !pick.changing && is_camera_name(&first.name)) {
        made.label = "Camera".to_string();
        made.icon = format!(":{}", CAMERA.picture);
        made.colour = CAMERA.colour.to_string();
    }
    Some(made)
}

fn is_docker(does: Does) -> bool {
    matches!(does, Does::Container | Does::Project)
}

/// Whether a source of OBS is a camera by its name: OBS says nothing of its kind.
pub fn is_camera_name(name: &str) -> bool {
    let name = name.to_lowercase();
    ["cam", "video capture"]
        .iter()
        .any(|word| name.contains(word))
}

/// The sources that look like cameras first, the others after them, each in the list's order.
pub fn cameras_first(mut rows: Vec<Row>) -> Vec<Row> {
    rows.sort_by_key(|row| !is_camera_name(&row.name));
    rows
}

/// A project's line: its containers, and how many of them run, as its tile says it
/// ("2 of 3 running"). The list's own words where the tile says nothing of that.
pub fn project_line(line: &str, tile: &str) -> String {
    let counts = tile.strip_suffix(" running").and_then(|counts| {
        let (running, all) = counts.split_once(" of ")?;
        Some((running.parse::<usize>().ok()?, all.parse::<usize>().ok()?))
    });
    let Some((running, all)) = counts else {
        return line.to_string();
    };
    let containers = if all == 1 { "container" } else { "containers" };
    let state = match running {
        0 => "stopped".to_string(),
        _ if running == all && all == 1 => "running".to_string(),
        _ if running == all => "all running".to_string(),
        _ => format!("{running} running"),
    };
    format!("{all} {containers}, {state}")
}

/// What the tile of the project `name` says now, from Docker's link.
fn project_value(name: &str) -> Option<String> {
    let link = lock(&SOURCE).clone()?.links.get(AppName::Docker)?;
    let spec = AppSpec::new(AppName::Docker, Does::Project, name).ok()?;
    Some(link.value(&spec).value)
}

/// Docker's list: the whole projects and the containers under their headings, with one search
/// over both. A heading whose rows go out of the top stays there.
fn docker_list(ui: &mut Ui, list: Rect, way: &mut Way) -> Step {
    let painter = ui.painter().clone();
    let mut sections = Vec::new();
    let mut failed = None;
    for (does, heading) in DOCKER_KINDS {
        match listing(does) {
            Listing::Waiting => {
                request(does);
                parts::quiet(&painter, list.left_top(), WAITING, list.width());
                return Step::Stay;
            }
            Listing::Failed(words) => failed = Some(words),
            Listing::Got(mut rows) => {
                if does == Does::Project {
                    for row in &mut rows {
                        let tile = project_value(&row.id).unwrap_or_default();
                        row.line = project_line(&row.line, &tile);
                    }
                }
                let shown = matching(&rows, &way.apps.field.query);
                if !shown.is_empty() {
                    sections.push((does, heading, shown));
                }
            }
        }
    }
    if let Some(words) = failed {
        return super::project_pick::failed(ui, list, words, || {
            DOCKER_KINDS.iter().for_each(|(does, _)| request(*does));
        });
    }
    if sections.is_empty() {
        parts::quiet(&painter, list.left_top(), NONE_FOUND, list.width());
        return Step::Stay;
    }
    let chosen = way.apps.chosen.first().map(|row| row.id.clone());
    let kind = way.apps.kind;
    let mut stuck = None;
    scrolled(ui, list, |ui| {
        let width = ui.available_width();
        let mut number = 0;
        for (number_of, (does, heading, rows)) in sections.iter().enumerate() {
            if number_of > 0 {
                ui.add_space(SECTION_GAP);
            }
            let (at, _) = ui.allocate_exact_size(vec2(width, HEADING_HEIGHT), Sense::hover());
            parts::heading(ui.painter(), at.left_top() + vec2(0.0, 6.0), heading);
            for shown_row in rows {
                let id = Id::NULL.with(("way-app-row", number));
                number += 1;
                let here = kind == Some(*does) && chosen.as_ref() == Some(&shown_row.id);
                let mark = if here { Mark::Check } else { Mark::None };
                if row_ui(ui, id, shown_row, mark) {
                    way.apps.chosen = vec![shown_row.clone()];
                    way.apps.kind = Some(*does);
                }
            }
            // The heading has left the top, and rows of its own are still under it.
            if at.top() < list.top() && ui.cursor().top() > list.top() + HEADING_HEIGHT {
                stuck = Some(*heading);
            }
        }
        Step::Stay
    });
    if let Some(heading) = stuck {
        let band = Rect::from_min_size(list.min, vec2(list.width(), HEADING_HEIGHT));
        painter.rect_filled(band, 0.0, PANEL);
        parts::heading(&painter, band.left_top() + vec2(0.0, 6.0), heading);
    }
    Step::Stay
}

/// The page of a card that needs a target, in `ask`, with its foot in `foot`.
pub fn show(ui: &mut Ui, ask: Rect, foot: Rect, way: &mut Way, does: Does) -> Step {
    let painter = ui.painter().clone();
    let title = if way.apps.camera {
        CAMERA.title
    } else {
        question(does)
    };
    let top = parts::title(ui, ask, title);
    let search = Rect::from_min_size(
        pos2(ask.left(), ask.top() + top + 16.0),
        vec2(ask.width(), 52.0),
    );
    let games = does == Does::Play;
    parts::search(
        ui,
        search,
        &mut way.apps.field,
        Id::NULL.with("way-app-search"),
        if games { GAMES_HINT } else { SEARCH_HINT },
    );
    let mut bottom = foot.top() - 8.0 - parts::ROOM;
    if games {
        let sentence = painter.layout(
            GAMES_SENTENCE.to_owned(),
            fonts::text(14.0),
            SOFT,
            ask.width(),
        );
        bottom -= sentence.size().y;
        painter.galley(pos2(ask.left(), bottom), sentence, SOFT);
        bottom -= LIST_GAP;
    }
    let list = Rect::from_min_max(
        pos2(ask.left(), search.bottom() + LIST_GAP),
        pos2(ask.right(), bottom),
    );
    let docker = is_docker(does);
    let state = if docker {
        Listing::Got(Vec::new())
    } else {
        listing(does)
    };
    if state == Listing::Waiting {
        request(does);
    }
    let mut step = match state {
        _ if docker => docker_list(ui, list, way),
        Listing::Waiting => {
            parts::quiet(&painter, list.left_top(), WAITING, list.width());
            Step::Stay
        }
        Listing::Failed(words) => super::project_pick::failed(ui, list, words, || request(does)),
        Listing::Got(rows) => {
            let rows = if does == Does::Source && !way.apps.camera {
                cameras_first(rows)
            } else {
                rows
            };
            let shown = matching(&rows, &way.apps.field.query);
            if shown.is_empty() {
                let words = match (does, rows.is_empty()) {
                    (Does::MicDevice, true) => "Discord lists no mic.",
                    (Does::SoundDevice, true) => "Discord lists no headset.",
                    _ => NONE_FOUND,
                };
                parts::quiet(&painter, list.left_top(), words, list.width());
                Step::Stay
            } else if games {
                scrolled(ui, list, |ui| {
                    game_grid(ui, &mut way.apps, &shown);
                    Step::Stay
                })
            } else {
                let chosen = way.apps.chosen.clone();
                let drawn = scrolled(ui, list, |ui| {
                    let step = Step::Stay;
                    // Only the rows in view are drawn; the others keep their place and stay stops.
                    let (top, view) = (ui.cursor().top(), ui.clip_rect());
                    let (left, width) = (ui.cursor().left(), ui.available_width());
                    for (index, shown_row) in shown.iter().enumerate() {
                        let id = Id::NULL.with(("way-app-row", index));
                        let y = top + index as f32 * ROW_HEIGHT;
                        if y + ROW_HEIGHT < view.top() || y > view.bottom() {
                            let rect = Rect::from_min_size(pos2(left, y), vec2(width, ROW_HEIGHT));
                            super::nav::register(
                                ui.ctx(),
                                id,
                                rect.shrink2(vec2(0.0, ROW_GAP / 2.0)),
                            );
                            ui.add_space(ROW_HEIGHT);
                            continue;
                        }
                        let here = chosen.iter().position(|row| row.id == shown_row.id);
                        let mark = match here {
                            Some(at) if several(does) => Mark::Number(at + 1),
                            Some(_) => Mark::Check,
                            None => Mark::None,
                        };
                        if row_ui(ui, id, shown_row, mark) {
                            choose(&mut way.apps, does, shown_row);
                        }
                    }
                    step
                });
                if let Some(words) = short_of(does, rows.len()) {
                    let at = pos2(list.left(), list.top() + shown.len() as f32 * ROW_HEIGHT);
                    parts::quiet(&painter, at, words, list.width());
                }
                drawn
            }
        }
    };
    let add = super::last::add_rect(ui, foot);
    if step == Step::Stay && way.apps.chosen.len() < least(does) {
        disabled_add(ui, add);
    } else if step == Step::Stay && super::project_pick::add_button(ui, add, ADD_WORDS) {
        step =
            button_of(does, &way.apps).map_or(step, |made| Step::Take(Choice::App, Box::new(made)));
    }
    step
}

/// How many games stand in a row of a list `width` wide: two or three.
pub fn columns(width: f32) -> usize {
    (((width + GAME_GAP) / (GAME_LEAST + GAME_GAP)) as usize).clamp(2, 3)
}

/// The games as their wide pictures, in the order the link gives them (last played first).
/// Only the pictures of the rows in view are asked for.
fn game_grid(ui: &mut Ui, pick: &mut Pick, shown: &[Row]) {
    let wide = ui.available_width();
    let columns = columns(wide);
    let cell = (wide - GAME_GAP * (columns as f32 - 1.0)) / columns as f32;
    let size = vec2(cell, (cell * app_tile::GAME_SHAPE).round());
    for (line, chunk) in shown.chunks(columns).enumerate() {
        let (at, _) = ui.allocate_exact_size(vec2(wide, size.y), Sense::hover());
        for (column, row) in chunk.iter().enumerate() {
            let rect =
                Rect::from_min_size(at.min + vec2(column as f32 * (cell + GAME_GAP), 0.0), size);
            let id = Id::NULL.with(("way-app-game", line * columns + column));
            let response = ui
                .interact(rect, id, Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            super::nav::register(ui.ctx(), id, rect);
            let name = row.name.clone();
            response.widget_info(|| WidgetInfo::labeled(Role::Button, true, name.clone()));
            if ui.is_rect_visible(rect) {
                let art = pick.art.get(&row.id);
                let chosen = pick.chosen.iter().any(|chosen| chosen.id == row.id);
                app_tile::paint_game(
                    ui.painter(),
                    rect,
                    &app_tile::Game {
                        art: art.as_ref(),
                        name: &row.name,
                        word: &row.line,
                        lit: chosen,
                        ..app_tile::Game::default()
                    },
                );
                if response.has_focus() {
                    key::outline(ui.painter(), rect, CORNER);
                }
            }
            if response.clicked() {
                choose(pick, Does::Play, row);
            }
        }
        ui.add_space(GAME_GAP);
    }
}

fn disabled_add(ui: &mut Ui, at: Rect) {
    super::project_pick::disabled(ui, at, ADD_WORDS);
}

/// How a row shows that it is chosen: a check, or a scene's place in the order picked.
#[derive(Clone, Copy, PartialEq)]
enum Mark {
    None,
    Check,
    Number(usize),
}

/// One row of the list: its name and its line, and its mark when it is chosen.
fn row_ui(ui: &mut Ui, id: Id, row: &Row, mark: Mark) -> bool {
    let chosen = mark != Mark::None;
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_HEIGHT), Sense::hover());
    let rect = rect.shrink2(vec2(0.0, ROW_GAP / 2.0));
    let response = ui
        .interact(rect, id, Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    super::nav::register(ui.ctx(), id, rect);
    let name = match mark {
        Mark::Number(number) => format!("{}, {number}", row.name),
        _ => row.name.clone(),
    };
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, name.clone()));
    let painter = ui.painter();
    if chosen {
        painter.rect_filled(rect, key::corners(CORNER), CHOSEN_FACE);
    } else if response.hovered() {
        painter.rect_filled(rect, key::corners(CORNER), HOVER_FACE);
    }
    if response.has_focus() {
        key::outline(painter, rect, CORNER);
    }
    // A name with no line under it stands in the middle of its row.
    let top = if row.line.is_empty() {
        rect.center().y - 10.0
    } else {
        rect.top() + 12.0
    };
    painter.text(
        pos2(rect.left() + 16.0, top),
        egui::Align2::LEFT_TOP,
        &row.name,
        fonts::medium(16.0),
        TEXT,
    );
    painter.text(
        pos2(rect.left() + 16.0, rect.top() + 34.0),
        egui::Align2::LEFT_TOP,
        &row.line,
        fonts::text(14.0),
        SOFT,
    );
    let at = pos2(rect.right() - 24.0, rect.center().y);
    match mark {
        Mark::None => {}
        Mark::Check => key::picture(painter, at, "check", CHECK, TEXT),
        Mark::Number(number) => {
            painter.circle_filled(at, CHECK / 2.0 + 2.0, TEXT);
            painter.text(
                at,
                egui::Align2::CENTER_CENTER,
                number.to_string(),
                fonts::medium(14.0),
                CHOSEN_FACE,
            );
        }
    }
    response.clicked()
}

#[cfg(test)]
#[path = "app_pick_tests.rs"]
mod tests;
