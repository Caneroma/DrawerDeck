//! The programs of a Linux PC: the desktop entries of `$XDG_DATA_HOME` and
//! `$XDG_DATA_DIRS`, their PNG and SVG icons, the terminal for those that need one, and
//! the processes that show which are open.

use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use super::entry::{ENTRY_BYTES, Entry, exec_words, languages};
use super::running::{Process, open_now, runs_as};
use super::{Program, clean_name, sorted};

/// The longest desktop entry that is read, and the most entries.
const MOST_ENTRIES: usize = 4000;
/// How deep the folders under `applications` and under an icon theme are walked.
const DEEPEST: usize = 4;
/// The most entries of icon folders that are looked at: an icon theme can hold
/// many thousand drawings that are not used here.
const MOST_ICON_ENTRIES: usize = 200_000;
/// The most bytes read of a process's command line.
const COMMAND_LINE_BYTES: u64 = 8 * 1024;
/// While the reading takes long, what is found so far is told this often.
const PARTLY_EVERY: Duration = Duration::from_millis(400);

/// Where this PC keeps what is read, and how it is set up.
#[derive(Debug, Default)]
pub struct Places {
    /// `$XDG_DATA_HOME`, then `$XDG_DATA_DIRS`, the first counting most.
    pub data: Vec<PathBuf>,
    pub home: PathBuf,
    /// `$XDG_CONFIG_HOME`.
    pub config: PathBuf,
    /// `$XDG_CURRENT_DESKTOP`.
    pub desktops: Vec<String>,
    /// The names a value may be written under, the best first.
    pub languages: Vec<String>,
    /// `$PATH`.
    pub path: Vec<PathBuf>,
    /// `$TERMINAL`.
    pub terminal: Option<String>,
}

impl Places {
    pub fn of_this_pc() -> Self {
        Self::from(|name| std::env::var(name).ok().filter(|value| !value.is_empty()))
    }

    fn from(var: impl Fn(&str) -> Option<String>) -> Self {
        let home = PathBuf::from(var("HOME").unwrap_or_default());
        // The specification says that a folder given by a relative path does not count.
        let folders = |value: String| -> Vec<PathBuf> {
            std::env::split_paths(&value)
                .filter(|path| path.is_absolute())
                .collect()
        };
        let one = |name: &str, otherwise: &str| {
            var(name)
                .map(PathBuf::from)
                .filter(|path| path.is_absolute())
                .unwrap_or_else(|| home.join(otherwise))
        };
        let mut data = vec![one("XDG_DATA_HOME", ".local/share")];
        data.extend(folders(
            var("XDG_DATA_DIRS").unwrap_or_else(|| "/usr/local/share:/usr/share".to_string()),
        ));
        let locale = var("LC_ALL")
            .or_else(|| var("LC_MESSAGES"))
            .or_else(|| var("LANG"));
        Self {
            data,
            config: one("XDG_CONFIG_HOME", ".config"),
            desktops: var("XDG_CURRENT_DESKTOP")
                .unwrap_or_default()
                .split(':')
                .filter(|name| !name.is_empty())
                .map(str::to_string)
                .collect(),
            languages: languages(var("LANGUAGE").as_deref(), locale.as_deref()),
            path: folders(var("PATH").unwrap_or_default()),
            terminal: var("TERMINAL"),
            home,
        }
    }

    /// The program file `name` stands for: the path itself, or the first of
    /// that name on the search path. None when there is none that may be run.
    fn program(&self, name: &str) -> Option<PathBuf> {
        let runs = |path: &Path| {
            std::fs::metadata(path)
                .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
        };
        if name.contains('/') {
            let path = Path::new(name);
            return (path.is_absolute() && runs(path)).then(|| path.to_path_buf());
        }
        self.path
            .iter()
            .map(|folder| folder.join(name))
            .find(|path| runs(path))
    }

    /// The PC's terminal, and what comes before a program it is to run.
    fn terminal(&self) -> Option<Vec<String>> {
        const KNOWN: [&[&str]; 13] = [
            &["xdg-terminal-exec"],
            &["x-terminal-emulator", "-e"],
            &["konsole", "-e"],
            &["gnome-terminal", "--"],
            &["ptyxis", "--"],
            &["kgx", "--"],
            &["xfce4-terminal", "-x"],
            &["mate-terminal", "-x"],
            &["alacritty", "-e"],
            &["kitty"],
            &["foot"],
            &["wezterm", "start", "--"],
            &["xterm", "-e"],
        ];
        let desktop = |name: &str| self.desktops.iter().any(|d| d.eq_ignore_ascii_case(name));
        let own: &[&[&str]] = if desktop("KDE") {
            &[&["konsole", "-e"]]
        } else if desktop("GNOME") {
            &[&["ptyxis", "--"], &["gnome-terminal", "--"], &["kgx", "--"]]
        } else if desktop("XFCE") {
            &[&["xfce4-terminal", "-x"]]
        } else {
            &[]
        };
        // `$TERMINAL` names a program, and `-e` is what terminals have in common.
        let chosen = self.terminal.as_deref().map(|name| [name, "-e"]);
        chosen
            .iter()
            .map(|words| words.as_slice())
            .chain(own.iter().copied())
            .chain(KNOWN.iter().copied())
            .find(|words| self.program(words[0]).is_some())
            .map(|words| words.iter().map(|w| w.to_string()).collect())
    }
}

/// Every program of the desktop entries under `places`, A to Z.
pub fn list(places: &Places, partly: &mut dyn FnMut(&[Program])) -> Vec<Program> {
    entries(places, &Icons::of(places), partly)
}

/// The same programs without their pictures: enough to know their processes,
/// and quick, as no icon folder is walked.
pub fn without_icons(places: &Places) -> Vec<Program> {
    entries(places, &Icons::default(), &mut |_| {})
}

/// The program of the desktop entry `entry`, else the first that runs as `app`.
/// `entry` comes from the player: it is compared with ids, never used as a path.
pub fn of_player(places: &Places, entry: &str, app: &str) -> Option<Program> {
    let icons = Icons::of(places);
    let wanted = format!("{entry}.desktop");
    let found = places.data.iter().find_map(|data| {
        let mut files = Vec::new();
        walk(&data.join("applications"), "", 0, &mut files);
        files
            .into_iter()
            .find(|(id, _)| !entry.is_empty() && id.eq_ignore_ascii_case(&wanted))
    });
    let by_entry = found.and_then(|(_, path)| {
        let text = read_text(&path, ENTRY_BYTES)?;
        program(&Entry::parse(&text), places, &icons, &places.terminal())
    });
    if by_entry.is_some() {
        return by_entry;
    }
    entries(places, &icons, &mut |_| {})
        .into_iter()
        .find(|program| {
            let names = &program.runs_as.names;
            names.iter().any(|name| name.eq_ignore_ascii_case(app))
        })
}

fn entries(places: &Places, icons: &Icons, partly: &mut dyn FnMut(&[Program])) -> Vec<Program> {
    let terminal = places.terminal();
    let mut seen: HashSet<String> = HashSet::new();
    let mut programs = Vec::new();
    let mut told = Instant::now();
    for data in &places.data {
        let mut files = Vec::new();
        walk(&data.join("applications"), "", 0, &mut files);
        for (id, path) in files {
            if !id.ends_with(".desktop") || seen.len() >= MOST_ENTRIES || !seen.insert(id) {
                continue;
            }
            if let Some(text) = read_text(&path, ENTRY_BYTES) {
                programs.extend(program(&Entry::parse(&text), places, icons, &terminal));
            }
            if told.elapsed() >= PARTLY_EVERY {
                partly(&sorted(programs.clone()));
                told = Instant::now();
            }
        }
    }
    sorted(programs)
}

/// The files under `folder`, each with its desktop file id: the path below the
/// first folder, with `-` for `/`.
fn walk(folder: &Path, prefix: &str, depth: usize, out: &mut Vec<(String, PathBuf)>) {
    if depth > DEEPEST || out.len() > MOST_ENTRIES {
        return;
    }
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    let mut entries: Vec<_> = entries.flatten().collect();
    entries.sort_by_key(std::fs::DirEntry::file_name);
    for entry in entries {
        let Some(name) = entry.file_name().to_str().map(str::to_string) else {
            continue;
        };
        let path = entry.path();
        if path.is_dir() {
            walk(&path, &format!("{prefix}{name}-"), depth + 1, out);
        } else {
            out.push((format!("{prefix}{name}"), path));
        }
    }
}

/// The text of an ordinary file of at most `limit` bytes. Anything else, such
/// as a pipe that would never end, is left alone.
fn read_text(path: &Path, limit: u64) -> Option<String> {
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > limit {
        return None;
    }
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .ok()?
        .take(limit)
        .read_to_end(&mut bytes)
        .ok()?;
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

/// The program an entry stands for, or None when it is not one to show.
fn program(
    entry: &Entry,
    places: &Places,
    icons: &Icons,
    terminal: &Option<Vec<String>>,
) -> Option<Program> {
    if entry.string("Type").as_deref() != Some("Application")
        || entry.flag("NoDisplay")
        || entry.flag("Hidden")
    {
        return None;
    }
    let here = |names: Vec<String>| names.iter().any(|name| places.desktops.contains(name));
    let only = entry.list("OnlyShowIn");
    if (!only.is_empty() && !here(only)) || here(entry.list("NotShowIn")) {
        return None;
    }
    if let Some(needed) = entry.string("TryExec").filter(|value| !value.is_empty()) {
        places.program(&needed)?;
    }
    let name = clean_name(&entry.local("Name", &places.languages)?);
    if name.is_empty() {
        return None;
    }
    let mut words = exec_words(&entry.string("Exec")?)?;
    // A program that is not there cannot be started.
    let file = places.program(&words[0])?;
    let resolved = std::fs::canonicalize(&file)
        .ok()
        .and_then(|path| path.file_name()?.to_str().map(str::to_string));
    let runs = runs_as(&words[0], &words[1..], resolved.as_deref());
    if entry.flag("Terminal") {
        let mut in_terminal = terminal.clone()?;
        in_terminal.append(&mut words);
        words = in_terminal;
    }
    let command = words.remove(0);
    let mut also: Vec<String> = Vec::new();
    also.extend(entry.string("Name"));
    also.extend(entry.local("GenericName", &places.languages));
    also.extend(entry.local_list("Keywords", &places.languages));
    also.extend(entry.list("Keywords"));
    also.extend(command.rsplit('/').next().map(str::to_string));
    also.retain(|word| *word != name);
    let also: String = also.join(" ").chars().take(600).collect();
    Some(Program {
        also: also.replace(|c: char| c.is_control(), " "),
        name,
        command,
        args: words,
        cwd: entry
            .string("Path")
            .filter(|path| Path::new(path).is_absolute() && Path::new(path).is_dir()),
        icon: entry.string("Icon").and_then(|icon| icons.find(&icon)),
        picture: entry.string("Icon").and_then(|icon| icons.picture(&icon)),
        categories: entry.list("Categories"),
        runs_as: runs,
    })
}

/// How good an icon file is: the smaller, the better. The size that fits comes
/// before the theme, and the theme before the size within it.
type Score = (u8, u8, u32);

/// The best file of each icon name.
type Best = HashMap<String, (Score, PathBuf)>;

/// The icons of this PC by name.
#[derive(Default)]
struct Icons {
    /// The PNG that suits a small badge.
    png: Best,
    /// The file a logo is made of, PNG or SVG.
    pictures: Best,
}

fn offer(best: &mut Best, name: &str, score: Score, path: PathBuf) {
    match best.get(name) {
        Some((kept, _)) if *kept <= score => {}
        _ => {
            best.insert(name.to_string(), (score, path));
        }
    }
}

/// How wide the PNG at `path` says it is, from its first bytes.
fn png_width(path: &Path) -> Option<u32> {
    // Only an ordinary file: a pipe would never end.
    if !std::fs::metadata(path).ok()?.is_file() {
        return None;
    }
    let mut head = [0; 20];
    std::fs::File::open(path).ok()?.read_exact(&mut head).ok()?;
    head.starts_with(b"\x89PNG")
        .then(|| u32::from_be_bytes([head[16], head[17], head[18], head[19]]))
}

impl Icons {
    fn of(places: &Places) -> Self {
        let mut icons = Self::default();
        let mut looked = 0;
        let chosen = chosen_theme(&places.config);
        let mut themes: Vec<&str> = chosen.iter().map(String::as_str).collect();
        themes.push("hicolor");
        let mut roots = vec![places.home.join(".icons")];
        roots.extend(places.data.iter().map(|data| data.join("icons")));
        // `hicolor`, where programs put their own icons, is read first: the
        // limit must not be used up by a theme's thousands of drawings.
        for (rank, theme) in themes.iter().enumerate().rev() {
            for root in &roots {
                icons.walk(&root.join(theme), None, rank as u8, 0, &mut looked);
            }
        }
        for data in &places.data {
            icons.walk(&data.join("pixmaps"), None, 2, DEEPEST, &mut looked);
        }
        icons
    }

    /// `size` is the size a folder above says, if one does.
    fn walk(
        &mut self,
        folder: &Path,
        size: Option<u32>,
        rank: u8,
        depth: usize,
        looked: &mut usize,
    ) {
        let Ok(entries) = std::fs::read_dir(folder) else {
            return;
        };
        for entry in entries.flatten() {
            *looked += 1;
            if *looked > MOST_ICON_ENTRIES {
                return;
            }
            let Some(name) = entry.file_name().to_str().map(str::to_string) else {
                continue;
            };
            let kind = entry.file_type();
            let icon = name.strip_suffix(".png");
            let is_folder = kind.as_ref().is_ok_and(std::fs::FileType::is_dir)
                || icon.is_none()
                    && !name.ends_with(".svg")
                    && kind.is_ok_and(|k| k.is_symlink())
                    && entry.path().is_dir();
            if is_folder {
                // Pictures of actions and of kinds of files are no program's icon.
                let other = matches!(
                    name.as_str(),
                    "actions" | "mimetypes" | "status" | "emblems" | "emotes" | "animations"
                );
                if depth < DEEPEST && !other {
                    self.walk(
                        &entry.path(),
                        size_of(&name).or(size),
                        rank,
                        depth + 1,
                        looked,
                    );
                }
                continue;
            }
            if let Some(drawing) = name.strip_suffix(".svg") {
                // The one drawn for the largest size: small ones leave things out.
                let larger_first = size.map_or(0, |size| 1024u32.saturating_sub(size));
                let score = (1, rank, larger_first);
                offer(&mut self.pictures, drawing, score, entry.path());
                continue;
            }
            let Some(icon) = icon else {
                continue;
            };
            // A picture in a folder that says no size, as in pixmaps.
            let unsized_rank = if size.is_none() { rank.max(2) } else { rank };
            let logo = match size.or_else(|| png_width(&entry.path())) {
                // From 128 up the smallest, below that the largest.
                Some(wide) if wide >= 128 => (0, unsized_rank, wide - 128),
                Some(wide) if wide >= 64 => (0, unsized_rank, 1000 - wide),
                wide => (2, unsized_rank, 64 - wide.unwrap_or(0).min(64)),
            };
            offer(&mut self.pictures, icon, logo, entry.path());
            let score = match size {
                Some(size) if size < 32 => continue,
                Some(size) if size <= 64 => (0, rank, 64 - size),
                Some(size) if size <= 512 => (1, rank, size),
                Some(_) => continue,
                None => (0, unsized_rank, 0),
            };
            offer(&mut self.png, icon, score, entry.path());
        }
    }

    /// The file for the `Icon` of an entry: a path to a PNG, or a name.
    fn find(&self, icon: &str) -> Option<PathBuf> {
        Self::of_entry(&self.png, icon, &[".png"])
    }

    /// The same for the logo, which may be a drawing.
    fn picture(&self, icon: &str) -> Option<PathBuf> {
        Self::of_entry(&self.pictures, icon, &[".png", ".svg"])
    }

    fn of_entry(best: &Best, icon: &str, kinds: &[&str]) -> Option<PathBuf> {
        if icon.starts_with('/') {
            let path = Path::new(icon);
            let fits = kinds.iter().any(|kind| icon.ends_with(kind));
            return (fits && path.is_file()).then(|| path.to_path_buf());
        }
        let name = [".png", ".svg", ".xpm"]
            .iter()
            .find_map(|end| icon.strip_suffix(end))
            .unwrap_or(icon);
        best.get(name).map(|(_, path)| path.clone())
    }
}

/// `48x48`, `48`, `48x48@2x` and the like, in pixels.
fn size_of(folder: &str) -> Option<u32> {
    let (size, scale) = match folder.split_once('@') {
        Some((size, scale)) => (size, scale.trim_end_matches('x').parse().ok()?),
        None => (folder, 1),
    };
    let size = size.split_once('x').map_or(size, |(width, _)| width);
    size.parse::<u32>().ok()?.checked_mul(scale)
}

/// The icon theme the desktop is set to, from KDE's or GTK's settings.
fn chosen_theme(config: &Path) -> Vec<String> {
    let kde = read_text(&config.join("kdeglobals"), ENTRY_BYTES).and_then(|text| {
        let mut icons = false;
        text.lines().find_map(|line| {
            if line.starts_with('[') {
                icons = line.trim() == "[Icons]";
                return None;
            }
            icons
                .then(|| line.strip_prefix("Theme="))
                .flatten()
                .map(str::to_string)
        })
    });
    let gtk = read_text(&config.join("gtk-3.0/settings.ini"), ENTRY_BYTES).and_then(|text| {
        text.lines().find_map(|line| {
            let (key, value) = line.split_once('=')?;
            (key.trim() == "gtk-icon-theme-name").then(|| value.trim().to_string())
        })
    });
    [kde, gtk]
        .into_iter()
        .flatten()
        .filter(|name| !name.is_empty() && !name.contains('/') && !name.starts_with('.'))
        .take(1)
        .collect()
}

/// The processes of the user who runs this app, as `proc` lists them.
fn processes(proc: &Path) -> Vec<Process> {
    let own = std::fs::metadata(proc.join("self")).map(|m| m.uid()).ok();
    let Ok(entries) = std::fs::read_dir(proc) else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter(|entry| {
            entry
                .file_name()
                .to_str()
                .is_some_and(|name| name.bytes().all(|b| b.is_ascii_digit()))
        })
        .filter(|entry| entry.metadata().ok().map(|m| m.uid()) == own)
        .filter_map(|entry| process(&entry.path()))
        .collect()
}

pub(super) fn process(folder: &Path) -> Option<Process> {
    let bytes = |name: &str| -> Vec<u8> {
        let mut out = Vec::new();
        if let Ok(file) = std::fs::File::open(folder.join(name)) {
            let _ = file.take(COMMAND_LINE_BYTES).read_to_end(&mut out);
        }
        out
    };
    let text = |name: &str| String::from_utf8_lossy(&bytes(name)).into_owned();
    let mut args: Vec<String> = bytes("cmdline")
        .split(|b| *b == 0)
        .map(|word| String::from_utf8_lossy(word).into_owned())
        .collect();
    args.retain(|word| !word.is_empty());
    let file_name = |path: &str| path.rsplit('/').next().unwrap_or(path).to_string();
    let exe = std::fs::read_link(folder.join("exe")).ok().map(|exe| {
        exe.to_string_lossy()
            .trim_end_matches(" (deleted)")
            .to_string()
    });
    // Electron (Discord) writes its start line with spaces and no NUL: `<exe> --args` as one piece.
    let rewritten: Option<Vec<String>> = match (&exe, args.as_slice()) {
        (Some(exe), [line]) => line
            .strip_prefix(exe.as_str())
            .and_then(|rest| rest.strip_prefix(' '))
            .map(|rest| {
                std::iter::once(exe.clone())
                    .chain(rest.split_whitespace().map(String::from))
                    .collect()
            }),
        _ => None,
    };
    if let Some(words) = rewritten {
        args = words;
    }
    let mut names = vec![text("comm").trim_end().to_string()];
    if let Some(exe) = &exe {
        names.push(file_name(exe));
    }
    if !args.is_empty() {
        names.push(file_name(&args.remove(0)));
    }
    // The 22nd field of `stat`; the second may hold spaces and ends with `)`.
    let stat = text("stat");
    let started = stat
        .rsplit_once(')')
        .and_then(|(_, rest)| rest.split_whitespace().nth(19))
        .and_then(|field| field.parse().ok())
        .unwrap_or(0);
    Some(Process {
        names,
        args,
        cgroup: text("cgroup"),
        started,
    })
}

pub fn running(proc: &Path, programs: &[Program]) -> Vec<usize> {
    open_now(programs, &processes(proc))
}

#[cfg(test)]
mod tests;
