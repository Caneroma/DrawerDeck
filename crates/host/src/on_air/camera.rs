//! The programs that have a camera open, as Windows keeps it under the privacy settings
//! (`ConsentStore\webcam`). Read with `reg query`, no window. A desktop program is in use while its
//! last stop time is zero; a store app's entry is not read.

use crate::programs::{Program, clean_name};

#[cfg(windows)]
const CONSENT: &str =
    r"HKCU\Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\webcam";

/// The file names of the desktop programs whose camera is open, from the text of `reg query ... /s`.
pub fn in_use_of(text: &str) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    let mut current: Option<(String, Option<u64>, Option<u64>)> = None;
    let finish = |current: &mut Option<(String, Option<u64>, Option<u64>)>,
                  found: &mut Vec<String>| {
        if let Some((name, start, stop)) = current.take()
            && start.is_some()
            && stop.unwrap_or(0) == 0
            && !found.contains(&name)
        {
            found.push(name);
        }
    };
    for line in text.lines() {
        if line.starts_with("HKEY_") {
            finish(&mut current, &mut found);
            current = program_of(line).map(|name| (name, None, None));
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

/// The file name of a desktop program's key: the last part of its path, whose separators Windows
/// writes as `#`. None for any other key.
fn program_of(key: &str) -> Option<String> {
    let (_, rest) = key.split_once(r"\NonPackaged\")?;
    let file = rest.rsplit('#').next()?.trim();
    (!file.is_empty()).then(|| file.to_string())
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

/// The name a Windows camera user is shown by: the name of the listed program whose file it is, as the
/// mic's users are; else the file name with a capital first letter.
pub fn shown_file_name(file: &str, programs: &[Program]) -> String {
    let stem = |path: &str| {
        let name = path.rsplit(['\\', '/']).next().unwrap_or(path);
        name.rsplit_once('.')
            .map_or(name, |(stem, _)| stem)
            .to_ascii_lowercase()
    };
    let wanted = stem(file);
    let listed = programs
        .iter()
        .find(|program| stem(&program.command) == wanted)
        .map(|program| clean_name(&program.name))
        .filter(|name| !name.is_empty());
    listed.unwrap_or_else(|| {
        let mut chars = file.chars();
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

/// The file names of the desktop programs with a camera open now, read with `reg query`. None where it
/// cannot be read.
#[cfg(windows)]
pub fn windows_cameras() -> Option<Vec<String>> {
    let mut command = std::process::Command::new("reg");
    command.args(["query", CONSENT, "/s"]);
    crate::process_tree::quiet(&mut command);
    let output = command.output().ok()?;
    if !output.status.success() {
        return None;
    }
    Some(in_use_of(&String::from_utf8_lossy(&output.stdout)))
}
