//! What a Windows shortcut (`.lnk`) starts: its target file, its arguments and its icon, read from
//! Microsoft's MS-SHLLINK format. Only these parts are read, and every offset is checked, so a damaged
//! file gives None and never a panic. Used on Windows; compiled everywhere so its tests run here.
#![cfg_attr(not(windows), allow(dead_code))]

use super::running;

/// What a shortcut starts.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Shortcut {
    /// The local file it starts, from the link info.
    pub target: Option<String>,
    pub args: Option<String>,
    /// The icon's file and its index in that file.
    #[allow(dead_code)] // read for the picture of a shortcut; not shown yet
    pub icon: Option<(String, i32)>,
}

const HEADER_SIZE: u32 = 0x4C;
const CLSID: [u8; 16] = [
    0x01, 0x14, 0x02, 0x00, 0x00, 0x00, 0x00, 0x00, 0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46,
];
const HAS_ID_LIST: u32 = 0x01;
const HAS_LINK_INFO: u32 = 0x02;
const HAS_NAME: u32 = 0x04;
const HAS_RELATIVE_PATH: u32 = 0x08;
const HAS_WORKING_DIR: u32 = 0x10;
const HAS_ARGUMENTS: u32 = 0x20;
const HAS_ICON: u32 = 0x40;
const IS_UNICODE: u32 = 0x80;
const LOCAL_PATH: u32 = 0x01;
/// The first header size that has the Unicode offsets of the link info.
const LINK_INFO_UNICODE: u32 = 0x24;
/// The most bytes of a shortcut that are read.
pub const MOST_BYTES: u64 = 64 * 1024;

/// Reads a shortcut's bytes. None when they are not a shortcut.
pub fn read(bytes: &[u8]) -> Option<Shortcut> {
    if u32_at(bytes, 0)? != HEADER_SIZE || bytes.get(4..20) != Some(&CLSID[..]) {
        return None;
    }
    let flags = u32_at(bytes, 20)?;
    let mut at = HEADER_SIZE as usize;
    if flags & HAS_ID_LIST != 0 {
        at = at.checked_add(2 + usize::from(u16_at(bytes, at)?))?;
    }
    let mut target = None;
    if flags & HAS_LINK_INFO != 0 {
        let (found, size) = link_info(bytes, at)?;
        target = found;
        at = at.checked_add(size)?;
    }
    let wide = flags & IS_UNICODE != 0;
    let mut texts: [Option<String>; 5] = Default::default();
    let present = [
        HAS_NAME,
        HAS_RELATIVE_PATH,
        HAS_WORKING_DIR,
        HAS_ARGUMENTS,
        HAS_ICON,
    ];
    for (slot, bit) in present.into_iter().enumerate() {
        if flags & bit == 0 {
            continue;
        }
        let count = usize::from(u16_at(bytes, at)?);
        let width = if wide { 2 } else { 1 };
        let start = at.checked_add(2)?;
        let end = start.checked_add(count.checked_mul(width)?)?;
        let raw = bytes.get(start..end)?;
        texts[slot] = Some(if wide {
            utf16(raw)
        } else {
            String::from_utf8_lossy(raw).into_owned()
        });
        at = end;
    }
    let [_, _, _, args, icon] = texts;
    let icon = icon.and_then(|path| Some((path, u32_at(bytes, 56)? as i32)));
    Some(Shortcut { target, args, icon })
}

/// The local path of the link info block at `at`, and the block's size. None when the block is damaged.
fn link_info(bytes: &[u8], at: usize) -> Option<(Option<String>, usize)> {
    let size = u32_at(bytes, at)? as usize;
    let header = u32_at(bytes, at.checked_add(4)?)?;
    let flags = u32_at(bytes, at.checked_add(8)?)?;
    if flags & LOCAL_PATH == 0 {
        return Some((None, size));
    }
    let field =
        |offset: usize| -> Option<usize> { Some(u32_at(bytes, at.checked_add(offset)?)? as usize) };
    let unicode = header >= LINK_INFO_UNICODE && field(28)? != 0;
    let (base_at, suffix_at) = if unicode {
        (field(28)?, field(32)?)
    } else {
        (field(16)?, field(24)?)
    };
    let Some(base) = text_at(bytes, at, base_at, unicode) else {
        return Some((None, size));
    };
    let suffix = text_at(bytes, at, suffix_at, unicode).unwrap_or_default();
    Some((Some(format!("{base}{suffix}")), size))
}

/// The null-terminated text at `offset` from `at`; None for offset 0 (no text) or a place past the end.
fn text_at(bytes: &[u8], at: usize, offset: usize, wide: bool) -> Option<String> {
    if offset == 0 {
        return None;
    }
    let rest = bytes.get(at.checked_add(offset)?..)?;
    let text = if wide {
        let units: Vec<u16> = rest
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| u16::from_le_bytes(*pair))
            .take_while(|unit| *unit != 0)
            .collect();
        String::from_utf16_lossy(&units)
    } else {
        let chars: Vec<u8> = rest.iter().copied().take_while(|byte| *byte != 0).collect();
        String::from_utf8_lossy(&chars).into_owned()
    };
    (!text.is_empty()).then_some(text)
}

fn utf16(raw: &[u8]) -> String {
    let units: Vec<u16> = raw
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u16::from_le_bytes(*pair))
        .collect();
    String::from_utf16_lossy(&units)
}

fn u16_at(bytes: &[u8], at: usize) -> Option<u16> {
    let raw = bytes.get(at..at.checked_add(2)?)?;
    Some(u16::from_le_bytes(raw.try_into().ok()?))
}

fn u32_at(bytes: &[u8], at: usize) -> Option<u32> {
    let raw = bytes.get(at..at.checked_add(4)?)?;
    Some(u32::from_le_bytes(raw.try_into().ok()?))
}

/// Programs that run other things, besides those `running::is_runner` lists: a button of one of them is
/// known by the name of the shortcut.
const OTHER_RUNNERS: [&str; 14] = [
    "explorer",
    "cmd",
    "powershell",
    "pwsh",
    "msiexec",
    "rundll32",
    "javaw",
    "pythonw",
    "wscript",
    "mshta",
    "wsl",
    "wt",
    "conhost",
    "py",
];

fn runs_other_things(stem: &str) -> bool {
    running::is_runner(stem) || OTHER_RUNNERS.contains(&stem)
}

/// The small-letter name of a program file (`Discord.exe` is `discord`, without spaces); None when it is
/// not an `.exe`.
fn exe_stem(path: &str) -> Option<String> {
    let file = path.rsplit(['\\', '/']).next()?.to_ascii_lowercase();
    let stem = file.strip_suffix(".exe")?;
    Some(stem.replace(' ', "")).filter(|stem| !stem.is_empty())
}

/// The program that an updater starts: `Update.exe --processStart Discord.exe` starts `discord`.
fn process_start(args: &str) -> Option<String> {
    let mut words = args.split_whitespace();
    while let Some(word) = words.next() {
        if word.eq_ignore_ascii_case("--processStart") {
            return exe_stem(words.next()?.trim_matches('"'));
        }
    }
    None
}

/// What the shortcut file at `path` starts, from its first bytes; None when it cannot be read.
pub fn of_file(path: &std::path::Path) -> Option<Shortcut> {
    read(&super::first_bytes(path, MOST_BYTES)?)
}

/// A name as a program file carries it: small letters, no spaces.
pub fn short_name(name: &str) -> String {
    name.to_lowercase().replace(' ', "")
}

/// The names a button's program runs as: the small-letter name of the target program, or the one an
/// updater starts. `fallback` (the shortcut's own name) is used when the target does not say, or runs
/// other things such as the file explorer.
pub fn names_for(shortcut: Option<&Shortcut>, fallback: &str) -> Vec<String> {
    let found = shortcut.and_then(|shortcut| {
        let stem = exe_stem(shortcut.target.as_deref()?)?;
        if stem == "update" {
            return process_start(shortcut.args.as_deref()?);
        }
        Some(stem)
    });
    let found = found.filter(|stem| !runs_other_things(stem));
    vec![found.unwrap_or_else(|| fallback.to_string())]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn utf16_bytes(text: &str) -> Vec<u8> {
        text.encode_utf16().flat_map(u16::to_le_bytes).collect()
    }

    /// A shortcut that starts `target` with `args` and the icon `icon`, in ANSI or Unicode.
    fn link(target: &str, args: &str, icon: &str, unicode: bool) -> Vec<u8> {
        let header_len: u32 = if unicode { 36 } else { 28 };
        let base = if unicode {
            let mut bytes = utf16_bytes(target);
            bytes.extend([0, 0]);
            bytes
        } else {
            let mut bytes = target.as_bytes().to_vec();
            bytes.push(0);
            bytes
        };
        let suffix_at = header_len + base.len() as u32;
        let suffix: Vec<u8> = if unicode { vec![0, 0] } else { vec![0] };
        let size = header_len + base.len() as u32 + suffix.len() as u32;
        let mut info = Vec::new();
        info.extend(size.to_le_bytes());
        info.extend(header_len.to_le_bytes());
        info.extend(LOCAL_PATH.to_le_bytes());
        info.extend(0u32.to_le_bytes());
        info.extend((if unicode { 0 } else { header_len }).to_le_bytes());
        info.extend(0u32.to_le_bytes());
        info.extend((if unicode { 0 } else { suffix_at }).to_le_bytes());
        if unicode {
            info.extend(header_len.to_le_bytes());
            info.extend(suffix_at.to_le_bytes());
        }
        info.extend(base);
        info.extend(suffix);

        let mut flags = HAS_LINK_INFO | HAS_ARGUMENTS | HAS_ICON;
        if unicode {
            flags |= IS_UNICODE;
        }
        let mut bytes = Vec::new();
        bytes.extend(HEADER_SIZE.to_le_bytes());
        bytes.extend(CLSID);
        bytes.extend(flags.to_le_bytes());
        bytes.extend([0u8; 32]);
        bytes.extend(56u32.to_le_bytes()); // the icon index is at 56
        bytes.extend([0u8; 16]);
        bytes.extend(info);
        for text in [args, icon] {
            let count = if unicode {
                text.encode_utf16().count()
            } else {
                text.len()
            };
            bytes.extend((count as u16).to_le_bytes());
            if unicode {
                bytes.extend(utf16_bytes(text));
            } else {
                bytes.extend(text.as_bytes());
            }
        }
        bytes
    }

    #[test]
    fn a_shortcut_gives_its_target_arguments_and_icon_in_ansi_and_unicode() {
        for unicode in [false, true] {
            let bytes = link(r"C:\Apps\Tool.exe", "--fast", r"C:\Apps\Tool.ico", unicode);
            let shortcut = read(&bytes).expect("a shortcut");
            assert_eq!(shortcut.target.as_deref(), Some(r"C:\Apps\Tool.exe"));
            assert_eq!(shortcut.args.as_deref(), Some("--fast"));
            assert_eq!(shortcut.icon, Some((r"C:\Apps\Tool.ico".to_string(), 56)));
        }
    }

    #[test]
    fn every_cut_length_of_a_shortcut_gives_no_panic() {
        let bytes = link(r"C:\Apps\Tool.exe", "--fast", r"C:\Apps\Tool.ico", true);
        for length in 0..bytes.len() {
            let _ = read(&bytes[..length]);
        }
        let damaged = vec![0xFFu8; 300];
        assert_eq!(read(&damaged), None);
    }

    #[test]
    fn the_names_are_the_target_or_the_one_an_updater_starts() {
        let target = |path: &str, args: &str| Shortcut {
            target: Some(path.to_string()),
            args: Some(args.to_string()),
            icon: None,
        };
        let names = |shortcut: Option<Shortcut>| names_for(shortcut.as_ref(), "googlechrome");
        assert_eq!(
            names(Some(target(
                r"C:\Program Files\Google\Chrome\chrome.EXE",
                ""
            ))),
            vec!["chrome"]
        );
        assert_eq!(
            names(Some(target(
                r"C:\Users\me\AppData\Local\Discord\Update.exe",
                "--processStart Discord.exe"
            ))),
            vec!["discord"]
        );
        assert_eq!(
            names(Some(target(r"C:\Windows\explorer.exe", "x"))),
            vec!["googlechrome"]
        );
        assert_eq!(
            names(Some(target(r"C:\Tools\run", ""))),
            vec!["googlechrome"]
        );
        assert_eq!(names(None), vec!["googlechrome"]);
        for runner in ["python", "node", "java", "bash", "wsl", "electron", "py"] {
            let path = format!(r"C:\Tools\{runner}.exe");
            assert_eq!(
                names(Some(target(&path, "x"))),
                vec!["googlechrome"],
                "{runner}"
            );
        }
        // A shortcut to Python called "My Tool" is known as "mytool", not as python.
        let python = Shortcut {
            target: Some(r"C:\Python312\python.exe".to_string()),
            args: Some("tool.py".to_string()),
            icon: None,
        };
        assert_eq!(names_for(Some(&python), "mytool"), vec!["mytool"]);
    }
}
