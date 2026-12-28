//! Games from Steam's own files, read and never written: the libraries, each game's manifest
//! and its header picture. A press opens `steam://rungameid/<number>` for a game of the list.
//! A game is seen as playing from this user's processes (Linux) or Steam's registry value
//! (Windows); nothing is ended by this link.

#[cfg(test)]
mod tests;
pub mod vdf;

use std::collections::BTreeMap;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use async_trait::async_trait;
use deck_protocol::{InfoKind, InfoTone, InfoValue};
use tokio::sync::{Notify, watch};

use super::{AppLink, AppName, AppSpec, Does, Problem, Target};
use crate::alerts::service::unix_ms;
use crate::connections::store::ConnectionsStore;
use crate::macros::MacroActions;
use crate::macros::service::open_website;
use crate::watchers::{WatcherCount, WatcherGuard, new_watcher_count};
use vdf::Node;

pub const NOT_INSTALLED: &str = "Steam is not installed.";
const NOT_LISTED: &str = "That game is not on this PC now.";
const NOT_INSTALLED_GAME: &str = "That game is not installed.";
const UPDATING: &str = "Steam is still updating it.";
const NOT_OPENED: &str = "Steam did not open.";
/// How long "Starting" shows after Play, at most.
const START_WAIT: Duration = Duration::from_secs(60);
/// How often the files and the running game are read while watched.
const EVERY: Duration = Duration::from_secs(5);
/// Steam's header picture is this size; a picture is scaled to it.
pub const PICTURE_WIDTH: u32 = 460;
pub const PICTURE_HEIGHT: u32 = 215;
/// The most bytes of one picture that are read.
const PICTURE_LIMIT: u64 = 2 << 20;
/// The StateFlags bit that says a game is installed.
const INSTALLED: u64 = 4;

/// The Steam folders of this PC (the one with `steamapps`), as found now.
pub type Roots = Vec<PathBuf>;
/// The numbers of the games running now, from this user's processes or Steam's registry.
type Running = Arc<dyn Fn() -> Vec<String> + Send + Sync>;

/// One game of a library: its number, its name, its state and its header picture's file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Game {
    pub id: String,
    pub name: String,
    pub installed: bool,
    /// Downloaded and total bytes, while an update or install is under way.
    pub update: Option<(u64, u64)>,
    /// Unix seconds of the last play; 0 for never.
    pub last_played: u64,
    pub picture: Option<PathBuf>,
}

#[derive(Default)]
struct Held {
    read: bool,
    problem: Option<&'static str>,
    games: Vec<Game>,
    running: Vec<String>,
    /// PC time (ms) when a game was first seen running.
    playing_since: BTreeMap<String, u64>,
    /// When Play was pressed, until a game runs or `START_WAIT` is over.
    starting: BTreeMap<String, Instant>,
    /// The pictures read so far, by game number: each file is read and scaled once. None: no picture.
    pictures: BTreeMap<String, Option<Vec<u8>>>,
}

struct Shared {
    connections: Arc<ConnectionsStore>,
    roots: Roots,
    running: Running,
    actions: Arc<dyn MacroActions>,
    watchers: WatcherCount,
    held: Mutex<Held>,
    changed: watch::Sender<u64>,
    kick: Notify,
    polling: AtomicBool,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, Held> {
        self.held
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
    }

    fn on(&self) -> bool {
        self.connections
            .current()
            .get(AppName::Steam.connection())
            .on
    }

    fn watched(&self) -> bool {
        *self.watchers.borrow() > 0
    }

    fn bump(&self) {
        self.changed.send_modify(|version| *version += 1);
    }
}

/// The link to the games of Steam on this PC.
pub struct SteamLink {
    shared: Arc<Shared>,
}

impl SteamLink {
    /// The link on this PC; `actions` opens the game's `steam://` address as a website does.
    pub fn new(connections: Arc<ConnectionsStore>, actions: Arc<dyn MacroActions>) -> Self {
        Self::with(
            connections,
            default_roots(),
            Arc::new(running_games),
            actions,
        )
    }

    fn with(
        connections: Arc<ConnectionsStore>,
        roots: Roots,
        running: Running,
        actions: Arc<dyn MacroActions>,
    ) -> Self {
        Self {
            shared: Arc::new(Shared {
                connections,
                roots,
                running,
                actions,
                watchers: new_watcher_count(),
                held: Mutex::new(Held::default()),
                changed: watch::channel(0).0,
                kick: Notify::new(),
                polling: AtomicBool::new(false),
            }),
        }
    }
}

/// The Steam folders this PC has: Linux's usual places, or the path in the registry on Windows.
#[cfg(not(windows))]
fn default_roots() -> Roots {
    let Some(home) = std::env::var_os("HOME").map(PathBuf::from) else {
        return Vec::new();
    };
    [
        ".steam/root",
        ".local/share/Steam",
        ".var/app/com.valvesoftware.Steam/.local/share/Steam",
    ]
    .iter()
    .map(|path| home.join(path))
    .filter(|path| path.join("steamapps").is_dir())
    .collect()
}

#[cfg(windows)]
fn default_roots() -> Roots {
    registry_value(r"HKCU\Software\Valve\Steam", "SteamPath")
        .map(|path| vec![PathBuf::from(path)])
        .unwrap_or_default()
}

/// Reads one value of the registry with `reg query`, never with a window.
#[cfg(windows)]
fn registry_value(key: &str, name: &str) -> Option<String> {
    let mut command = std::process::Command::new("reg");
    command.args(["query", key, "/v", name]);
    crate::process_tree::quiet(&mut command);
    let output = command.output().ok()?;
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    text.lines()
        .find(|line| line.contains(name))
        .and_then(|line| line.split("REG_").nth(1))
        .and_then(|rest| rest.split_once(char::is_whitespace))
        .map(|(_, value)| value.trim().to_string())
}

/// The games that run now: a process of this user with `SteamLaunch AppId=<number>` (Linux), or
/// the running app of Steam's registry value (Windows).
#[cfg(not(windows))]
fn running_games() -> Vec<String> {
    use std::os::unix::fs::MetadataExt;
    let Ok(me) = std::fs::metadata("/proc/self") else {
        return Vec::new();
    };
    let Ok(procs) = std::fs::read_dir("/proc") else {
        return Vec::new();
    };
    procs
        .flatten()
        .filter(|entry| {
            entry
                .file_name()
                .to_string_lossy()
                .bytes()
                .all(|b| b.is_ascii_digit())
        })
        .filter(|entry| entry.metadata().is_ok_and(|meta| meta.uid() == me.uid()))
        .filter_map(|entry| std::fs::read(entry.path().join("cmdline")).ok())
        .filter_map(|line| {
            let args: Vec<&[u8]> = line.split(|byte| *byte == 0).collect();
            if !args.contains(&&b"SteamLaunch"[..]) {
                return None;
            }
            args.iter()
                .find_map(|arg| arg.strip_prefix(b"AppId="))
                .map(|id| String::from_utf8_lossy(id).into_owned())
        })
        .filter(|id| id.bytes().all(|b| b.is_ascii_digit()) && !id.is_empty())
        .collect()
}

#[cfg(windows)]
fn running_games() -> Vec<String> {
    registry_value(r"HKCU\Software\Valve\Steam", "RunningAppID")
        .and_then(|value| {
            let hex = value.strip_prefix("0x")?;
            u64::from_str_radix(hex, 16).ok()
        })
        .filter(|id| *id != 0)
        .map(|id| vec![id.to_string()])
        .unwrap_or_default()
}

/// Reads a file of at most `limit` bytes; a file that is larger is no answer.
fn read_capped(path: &Path, limit: u64) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    File::open(path)
        .ok()?
        .take(limit + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    (bytes.len() as u64 <= limit).then_some(bytes)
}

/// The header picture of a game in a Steam folder: the library cache, by the game's number,
/// in a folder of a hash or as a flat file. A link is never followed out of the folder.
fn picture_of(root: &Path, id: &str) -> Option<PathBuf> {
    let cache = root.join("appcache").join("librarycache");
    let mut found = vec![cache.join(id).join("header.jpg")];
    if let Ok(entries) = std::fs::read_dir(cache.join(id)) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.len() == 40 && name.bytes().all(|b| b.is_ascii_hexdigit()) {
                found.push(entry.path().join("header.jpg"));
            }
        }
    }
    found.push(cache.join(format!("{id}_header.jpg")));
    found
        .into_iter()
        .find(|path| std::fs::symlink_metadata(path).is_ok_and(|meta| meta.is_file()))
}

/// The game of a manifest, or none when the file is not one.
fn manifest(text: &str, picture: Option<PathBuf>) -> Option<Game> {
    let top = vdf::parse(text)?;
    let app = vdf::map(&top, "AppState")?;
    let id = vdf::text(app, "appid")?;
    if id.is_empty() || !id.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let number = |key: &str| {
        vdf::text(app, key)
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or(0)
    };
    let flags = number("StateFlags");
    let (to_get, got) = (number("BytesToDownload"), number("BytesDownloaded"));
    Some(Game {
        id: id.to_string(),
        name: vdf::text(app, "name").unwrap_or(id).to_string(),
        installed: flags & INSTALLED != 0,
        update: (to_get > 0 && got < to_get).then_some((got, to_get)),
        last_played: number("LastPlayed"),
        picture,
    })
}

/// The other folders of the libraries a Steam folder lists in its `libraryfolders.vdf`.
fn library_paths(root: &Path) -> Vec<PathBuf> {
    let file = root.join("config").join("libraryfolders.vdf");
    let Some(bytes) = read_capped(&file, vdf::LIMIT as u64) else {
        return Vec::new();
    };
    let Some(top) = String::from_utf8(bytes)
        .ok()
        .and_then(|text| vdf::parse(&text))
    else {
        return Vec::new();
    };
    let Some(folders) = vdf::map(&top, "libraryfolders") else {
        return Vec::new();
    };
    folders
        .iter()
        .filter_map(|(_, node)| match node {
            Node::Map(inner) => vdf::text(inner, "path").map(PathBuf::from),
            Node::Text(path) => Some(PathBuf::from(path)),
        })
        .collect()
}

/// The games of every library of every Steam folder: one entry each, tools and runtimes left out.
fn read_games(roots: &[PathBuf]) -> Vec<Game> {
    let mut games: BTreeMap<String, Game> = BTreeMap::new();
    for root in roots {
        let mut libraries = vec![root.clone()];
        libraries.extend(library_paths(root));
        for library in libraries {
            let Ok(entries) = std::fs::read_dir(library.join("steamapps")) else {
                continue;
            };
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().into_owned();
                if !(name.starts_with("appmanifest_") && name.ends_with(".acf")) {
                    continue;
                }
                let Some(text) = read_capped(&entry.path(), vdf::LIMIT as u64)
                    .and_then(|bytes| String::from_utf8(bytes).ok())
                else {
                    continue;
                };
                let Some(mut game) = manifest(&text, None) else {
                    continue;
                };
                game.picture = picture_of(root, &game.id);
                if is_tool(&game.name) {
                    continue;
                }
                games.entry(game.id.clone()).or_insert(game);
            }
        }
    }
    let mut list: Vec<Game> = games.into_values().collect();
    list.sort_by(|a, b| b.last_played.cmp(&a.last_played).then(a.name.cmp(&b.name)));
    list
}

/// Proton, the Steam Linux Runtime and Steamworks are tools, not games.
fn is_tool(name: &str) -> bool {
    ["Proton", "Steam Linux Runtime", "Steamworks"]
        .iter()
        .any(|prefix| name.starts_with(prefix))
}

/// The header picture as PNG, scaled to 460 x 215; none when it is not a picture we can read.
pub fn scaled_picture(bytes: &[u8]) -> Option<Vec<u8>> {
    let image = image::load_from_memory(bytes).ok()?;
    let scaled = image.resize_to_fill(
        PICTURE_WIDTH,
        PICTURE_HEIGHT,
        image::imageops::FilterType::Triangle,
    );
    let mut out = Vec::new();
    scaled
        .write_with_encoder(image::codecs::png::PngEncoder::new(&mut out))
        .ok()?;
    Some(out)
}

/// Reads the files and the running game once.
async fn refresh(shared: &Arc<Shared>) {
    let roots = shared.roots.clone();
    let reading = Arc::clone(shared);
    let read = tokio::task::spawn_blocking(move || {
        let games = read_games(&roots);
        let running = (reading.running)();
        (games, running)
    })
    .await;
    {
        let mut held = shared.lock();
        held.read = true;
        match read {
            Ok((games, running)) if !shared.roots.is_empty() => {
                held.problem = None;
                held.games = games;
                let now = unix_ms();
                held.playing_since.retain(|id, _| running.contains(id));
                for id in &running {
                    held.playing_since.entry(id.clone()).or_insert(now);
                    held.starting.remove(id);
                }
                held.running = running;
            }
            _ => {
                held.problem = Some(NOT_INSTALLED);
                held.games.clear();
            }
        }
        held.starting
            .retain(|_, since| since.elapsed() < START_WAIT);
    }
    shared.bump();
}

/// Starts the reading task unless one runs already; it reads while the connection is on and
/// something watches.
fn ensure(shared: &Arc<Shared>) {
    if tokio::runtime::Handle::try_current().is_err() || shared.polling.swap(true, Ordering::SeqCst)
    {
        return;
    }
    let shared = Arc::clone(shared);
    tokio::spawn(async move {
        while shared.on() {
            refresh(&shared).await;
            tokio::select! {
                () = tokio::time::sleep(EVERY) => {}
                () = shared.kick.notified() => {}
            }
            if !shared.watched() {
                break;
            }
        }
        shared.polling.store(false, Ordering::SeqCst);
        if shared.on() && shared.watched() {
            ensure(&shared);
        }
    });
}

fn dimmed() -> InfoValue {
    InfoValue {
        kind: InfoKind::Old as i32,
        dimmed: true,
        ..Default::default()
    }
}

/// What a game's tile shows now.
fn tile(held: &Held, id: &str) -> InfoValue {
    let Some(game) = held.games.iter().find(|game| game.id == id) else {
        return dimmed();
    };
    let base = InfoValue {
        kind: InfoKind::Ok as i32,
        line: game.name.clone(),
        ..Default::default()
    };
    if !game.installed {
        return InfoValue {
            value: "Not installed".into(),
            dimmed: true,
            ..base
        };
    }
    if let Some((got, total)) = game.update {
        let share = got as f64 / total as f64;
        return InfoValue {
            value: format!("Update, {:.0}%", share * 100.0),
            meter: Some(share),
            ..base
        };
    }
    if held.running.iter().any(|running| running == id) {
        return InfoValue {
            value: "Playing".into(),
            lit: true,
            started_ms: held.playing_since.get(id).copied().unwrap_or_default(),
            ..base
        };
    }
    if held.starting.contains_key(id) {
        return InfoValue {
            value: "Starting".into(),
            tone: InfoTone::Running as i32,
            ..base
        };
    }
    InfoValue {
        value: "Play".into(),
        ..base
    }
}

#[async_trait]
impl AppLink for SteamLink {
    fn problem(&self) -> Option<&'static str> {
        self.shared.lock().problem
    }

    fn watch(&self) -> WatcherGuard {
        let guard = WatcherGuard::acquire(&self.shared.watchers);
        ensure(&self.shared);
        guard
    }

    fn changed(&self) -> watch::Receiver<u64> {
        self.shared.changed.subscribe()
    }

    fn value(&self, spec: &AppSpec) -> InfoValue {
        if !self.shared.on() {
            return dimmed();
        }
        let held = self.shared.lock();
        if let Some(words) = held.problem {
            return InfoValue {
                line: words.into(),
                ..dimmed()
            };
        }
        if !held.read {
            return dimmed();
        }
        tile(&held, &spec.target)
    }

    async fn run(&self, spec: &AppSpec, _row: Option<&str>) -> Result<(), &'static str> {
        if spec.does != Does::Play {
            return Err(NOT_OPENED);
        }
        let game = {
            let held = self.shared.lock();
            if let Some(words) = held.problem {
                return Err(words);
            }
            held.games
                .iter()
                .find(|game| game.id == spec.target)
                .cloned()
        };
        let game = game.ok_or(NOT_LISTED)?;
        if game.update.is_some() {
            return Err(UPDATING);
        }
        if !game.installed {
            return Err(NOT_INSTALLED_GAME);
        }
        if !game.id.bytes().all(|b| b.is_ascii_digit()) {
            return Err(NOT_LISTED);
        }
        let url = format!("steam://rungameid/{}", game.id);
        if !open_website(self.shared.actions.as_ref(), &url).await {
            return Err(NOT_OPENED);
        }
        self.shared
            .lock()
            .starting
            .insert(game.id.clone(), Instant::now());
        self.shared.kick.notify_one();
        self.shared.bump();
        Ok(())
    }

    async fn targets(&self, does: Does) -> Result<Vec<Target>, Problem> {
        let _watching = self.watch();
        refresh(&self.shared).await;
        let held = self.shared.lock();
        if let Some(words) = held.problem {
            return Err(Problem(words));
        }
        if does != Does::Play {
            return Ok(Vec::new());
        }
        Ok(held
            .games
            .iter()
            .map(|game| Target {
                id: game.id.clone(),
                name: game.name.clone(),
                line: if game.installed {
                    String::new()
                } else {
                    "Not installed".into()
                },
                picture: None,
            })
            .collect())
    }

    fn picture(&self, id: &str) -> Option<Vec<u8>> {
        if let Some(read) = self.shared.lock().pictures.get(id) {
            return read.clone();
        }
        let path = {
            let held = self.shared.lock();
            held.games
                .iter()
                .find(|game| game.id == id)?
                .picture
                .clone()?
        };
        let picture = read_capped(&path, PICTURE_LIMIT).and_then(|bytes| scaled_picture(&bytes));
        self.shared
            .lock()
            .pictures
            .insert(id.to_string(), picture.clone());
        picture
    }
}
