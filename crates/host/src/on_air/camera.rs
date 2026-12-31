//! The programs that have a camera open, as Windows keeps it under the privacy settings
//! (`ConsentStore\webcam`). Read with `reg query` and the processes that run, no window. A program's
//! camera is in use while its last stop time is zero and one of its processes started before the
//! camera did; nothing is shown while no camera is connected. Stale entries after a crash or a restart
//! therefore stay hidden.

use crate::programs::{Program, clean_name};

#[cfg(windows)]
const CONSENT: &str =
    r"HKCU\Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\webcam";
#[cfg(windows)]
const CAMERA_CLASS: &str =
    r"HKLM\SYSTEM\CurrentControlSet\Control\DeviceClasses\{e5323777-f976-4f5b-9b55-b94699c46e44}";

/// Seconds from 1601 (the start of Windows' file times) to 1970.
const WINDOWS_EPOCH_S: u64 = 11_644_473_600;
/// A process may start this many seconds after the camera did and still have opened it.
const START_SLACK_S: u64 = 2;

/// A process that runs now. `path` is None where Windows hides it (another user, an administrator).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Running {
    pub path: Option<String>,
    pub name: String,
    /// Unix seconds at which it started.
    pub started_s: u64,
}

/// A camera in use: a desktop program's file name (`chrome.exe`), or a store app's name
/// (`Microsoft.WindowsCamera`) when `store` is set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Camera {
    pub name: String,
    pub store: bool,
}

/// What a consent entry names: a desktop program's full path, or a store app's name and hash.
enum Entry {
    Desktop(String),
    Store { name: String, hash: String },
}

fn entry_of(key: &str) -> Option<Entry> {
    if let Some((_, rest)) = key.split_once(r"\NonPackaged\") {
        // Windows writes the separators of the path as `#`.
        let path = rest.trim().replace('#', r"\");
        return (!path.is_empty()).then_some(Entry::Desktop(path));
    }
    let last = key.rsplit('\\').next()?.trim();
    let (name, hash) = last.rsplit_once('_')?;
    (!name.is_empty() && !hash.is_empty()).then(|| Entry::Store {
        name: name.to_string(),
        hash: hash.to_string(),
    })
}

fn file_name(path: &str) -> &str {
    path.rsplit('\\').next().unwrap_or(path)
}

/// Whether `path` lies in a folder of a store app: `...\WindowsApps\Name_version_arch__hash\...`.
fn in_store_folder(path: &str, name: &str, hash: &str) -> bool {
    let path = path.to_ascii_lowercase();
    let Some((_, rest)) = path.split_once(r"\windowsapps\") else {
        return false;
    };
    let folder = rest.split('\\').next().unwrap_or_default();
    folder.starts_with(&format!("{}_", name.to_ascii_lowercase()))
        && folder.ends_with(&format!("_{}", hash.to_ascii_lowercase()))
}

/// Whether a process is the one a consent entry names.
/// Whether a file name, written with broken letters, is the name of a running program. A plain name must
/// be the name itself. A broken one matches by the plain letters before its first broken one, and its
/// `.exe`; without any plain letter before it, nothing matches.
fn broken_file_matches(file: &str, name: &str) -> bool {
    if file.is_ascii() {
        return file.eq_ignore_ascii_case(name);
    }
    let plain = file
        .split(|letter: char| !letter.is_ascii())
        .next()
        .unwrap_or_default();
    let name = name.to_ascii_lowercase();
    !plain.is_empty()
        && file.to_ascii_lowercase().ends_with(".exe")
        && name.ends_with(".exe")
        && name.starts_with(&plain.to_ascii_lowercase())
}

fn runs(entry: &Entry, process: &Running) -> bool {
    match entry {
        Entry::Desktop(path) if path.is_ascii() => match &process.path {
            Some(own) => own.eq_ignore_ascii_case(path),
            None => file_name(path).eq_ignore_ascii_case(&process.name),
        },
        // `reg` writes the console's code page, so letters of the person's own may come out broken:
        // then the file name alone is compared.
        Entry::Desktop(path) => broken_file_matches(file_name(path), &process.name),
        Entry::Store { name, hash } => process
            .path
            .as_deref()
            .is_some_and(|own| in_store_folder(own, name, hash)),
    }
}

/// Unix seconds of a Windows file time (100 ns since 1601).
fn unix_of(file_time: u64) -> u64 {
    (file_time / 10_000_000).saturating_sub(WINDOWS_EPOCH_S)
}

/// The camera of an entry, when its program has it open: the last start is set, the last stop is zero,
/// and the oldest process of the program started no later than the camera did.
fn camera_of(
    entry: &Entry,
    start: Option<u64>,
    stop: Option<u64>,
    processes: &[Running],
) -> Option<Camera> {
    let start = start.filter(|start| *start > 0)?;
    if stop != Some(0) {
        return None;
    }
    let oldest = processes
        .iter()
        .filter(|process| runs(entry, process))
        .min_by_key(|process| process.started_s)?;
    if oldest.started_s > unix_of(start) + START_SLACK_S {
        return None;
    }
    Some(match entry {
        // A broken path is shown by the program's own name, which the system gives unbroken.
        Entry::Desktop(path) => Camera {
            name: if path.is_ascii() {
                file_name(path).to_string()
            } else {
                oldest.name.clone()
            },
            store: false,
        },
        Entry::Store { name, .. } => Camera {
            name: name.clone(),
            store: true,
        },
    })
}

/// The cameras in use, from the text of `reg query ... /s` on the consent key and the processes that run.
pub fn in_use_of(text: &str, processes: &[Running]) -> Vec<Camera> {
    let mut found: Vec<Camera> = Vec::new();
    let mut current: Option<(Entry, Option<u64>, Option<u64>)> = None;
    let finish = |current: &mut Option<(Entry, Option<u64>, Option<u64>)>,
                  found: &mut Vec<Camera>| {
        if let Some((entry, start, stop)) = current.take()
            && let Some(camera) = camera_of(&entry, start, stop, processes)
            && !found.contains(&camera)
        {
            found.push(camera);
        }
    };
    for line in text.lines() {
        if line.starts_with("HKEY_") {
            finish(&mut current, &mut found);
            current = entry_of(line).map(|entry| (entry, None, None));
        } else if let Some((_, start, stop)) = current.as_mut() {
            let line = line.trim();
            if line.starts_with("LastUsedTimeStart") {
                *start = qword(line);
            } else if line.starts_with("LastUsedTimeStop") {
                *stop = qword(line);
            }
        }
    }
    finish(&mut current, &mut found);
    found
}

/// Whether the camera class says a camera is connected, from the text of `reg query` on its key.
pub fn camera_connected(text: &str) -> bool {
    text.lines().any(|line| {
        let words: Vec<&str> = line.split_whitespace().collect();
        matches!(words.as_slice(), ["Linked", "REG_DWORD", "0x1"])
    })
}

/// The label of one camera holder on Linux: the name of its listed program, or "A program" when it is not
/// in the list, or when the holder is the sound server, which holds the camera for a program (a browser
/// through the desktop's portal).
pub fn holder_label(process: &str, listed: Option<&str>) -> String {
    let server = ["pipewire", "wireplumber"]
        .iter()
        .any(|name| process.eq_ignore_ascii_case(name));
    match listed {
        Some(name) if !server && !name.is_empty() => name.to_string(),
        _ => "A program".to_string(),
    }
}

/// The file name's stem, lower case: `Chrome.exe` is `chrome`.
fn stem(path: &str) -> String {
    let name = path.rsplit(['\\', '/']).next().unwrap_or(path);
    name.rsplit_once('.')
        .map_or(name, |(stem, _)| stem)
        .to_ascii_lowercase()
}

/// A store app's name split at its capitals, from the last word of the name: "Microsoft.WindowsCamera"
/// is "Windows Camera".
fn store_shown(name: &str) -> String {
    let word = name.rsplit('.').next().unwrap_or(name);
    let mut shown = String::new();
    for (index, letter) in word.chars().enumerate() {
        if index > 0 && letter.is_uppercase() {
            shown.push(' ');
        }
        shown.push(letter);
    }
    shown
}

/// The name a camera user is shown by: the listed program it is, else a desktop program's stem with a
/// capital first letter (`Chrome`), or a store app's split name. A file name is never shown.
pub fn shown_name(camera: &Camera, programs: &[Program]) -> String {
    let wanted = if camera.store {
        camera.name.to_ascii_lowercase()
    } else {
        stem(&camera.name)
    };
    let listed = programs
        .iter()
        .find(|program| stem(&program.command) == wanted)
        .map(|program| clean_name(&program.name))
        .filter(|name| !name.is_empty());
    listed.unwrap_or_else(|| {
        if camera.store {
            return store_shown(&camera.name);
        }
        let mut chars = wanted.chars();
        match chars.next() {
            Some(first) => first.to_uppercase().chain(chars).collect(),
            None => String::new(),
        }
    })
}

/// The number of a `REG_QWORD` line: its last word, in hexadecimal.
fn qword(line: &str) -> Option<u64> {
    let hex = line.split_whitespace().last()?.strip_prefix("0x")?;
    u64::from_str_radix(hex, 16).ok()
}

/// One `reg query` of a key: its text, or None when the key cannot be read.
#[cfg(windows)]
fn reg_query(key: &str) -> Option<String> {
    let mut command = std::process::Command::new("reg");
    command.args(["query", key, "/s"]);
    crate::process_tree::quiet(&mut command);
    let output = command.output().ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

/// The processes that run now, with their paths where Windows shows them.
#[cfg(windows)]
fn running() -> Vec<Running> {
    use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
    let mut system = System::new();
    system.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing().with_exe(UpdateKind::Always),
    );
    system
        .processes()
        .values()
        .map(|process| Running {
            path: process
                .exe()
                .map(|path| path.to_string_lossy().into_owned()),
            name: process.name().to_string_lossy().into_owned(),
            started_s: process.start_time(),
        })
        .collect()
}

/// The cameras in use now, read with `reg query`. None where the consent entries cannot be read. Where
/// the camera class cannot be read, a camera is taken as connected.
#[cfg(windows)]
pub fn windows_cameras() -> Option<Vec<Camera>> {
    let consent = reg_query(CONSENT)?;
    if reg_query(CAMERA_CLASS).is_some_and(|text| !camera_connected(&text)) {
        return Some(Vec::new());
    }
    Some(in_use_of(&consent, &running()))
}
