//! The programs of this PC, as its start menu lists them: each one's name, what
//! starts it (a program and its arguments, never a shell line), and its picture.
//! On Linux they come from the desktop entries, on Windows from the shortcuts of
//! the start menu. They stay on this PC: nothing here is sent to a device or
//! written to the log. What a desktop entry says is data that may be wrong or
//! hostile, so names are cleaned and files are read with limits.

#[cfg(any(target_os = "linux", test))]
mod entry;
#[cfg(target_os = "linux")]
mod linux;
pub mod look;
#[cfg(target_os = "linux")]
mod portal;
pub(crate) mod records;
mod running;
#[cfg(target_os = "linux")]
pub(crate) use running::parse_stat;
pub mod shown_windows;
mod watch;
pub mod webapp;
#[cfg(windows)]
mod windows;

use std::path::PathBuf;

/// What a button runs to open a folder or a file.
pub const OPENER: &str = if cfg!(windows) {
    "explorer.exe"
} else {
    "xdg-open"
};
/// The most characters of a program's name that are kept.
pub const NAME_CHARS: usize = 80;

/// One program of this PC.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Program {
    /// Its name, in the language of the PC, without control characters.
    pub name: String,
    /// Other words it is found by: its untranslated name, what it is, keywords.
    pub also: String,
    pub command: String,
    pub args: Vec<String>,
    /// The folder it is started in, if it asks for one.
    pub cwd: Option<String>,
    /// A picture file of its own (PNG).
    pub icon: Option<PathBuf>,
    /// The groups its entry names, such as `Game` or `WebBrowser`.
    pub categories: Vec<String>,
    /// How its running processes are known.
    pub runs_as: running::RunsAs,
}

pub use running::{RunsAs, runs_as};
pub use watch::{Open, ProcessWatch, is_program, known_as};

/// Every program without its picture, for knowing which of them are open.
pub fn without_icons() -> Vec<Program> {
    #[cfg(target_os = "linux")]
    {
        linux::without_icons(&linux::Places::of_this_pc())
    }
    #[cfg(windows)]
    {
        windows::list(&mut |_| {})
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        Vec::new()
    }
}

/// Every program, A to Z, each once. `partly` hears what is found so far while
/// the reading takes long, so that a list can stand early.
pub fn list(partly: &mut dyn FnMut(&[Program])) -> Vec<Program> {
    #[cfg(target_os = "linux")]
    {
        linux::list(&linux::Places::of_this_pc(), partly)
    }
    #[cfg(windows)]
    {
        windows::list(partly)
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        let _ = partly;
        Vec::new()
    }
}

/// The places in `programs` of those that are open now, the last started first.
pub fn running(programs: &[Program]) -> Vec<usize> {
    #[cfg(target_os = "linux")]
    {
        linux::running(std::path::Path::new("/proc"), programs)
    }
    #[cfg(windows)]
    {
        windows::running(programs)
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        let _ = programs;
        Vec::new()
    }
}

/// A program that uses a microphone now, as the window lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MicUser {
    /// The name that `records` finds the program by again.
    pub name: String,
    /// Its place in the list that `list` gives, if it is one of them.
    pub program: Option<usize>,
}

/// The programs that use a microphone now, each once, from the recordings of
/// the sound server or the sessions of the microphones. None when that cannot
/// be read. Each program's name is one that `records` finds again.
#[cfg(any(target_os = "linux", windows))]
pub use records::mic_users::mic_users;

/// The programs that play sound now, each as the program a volume would be for.
/// None when that cannot be read.
#[cfg(target_os = "linux")]
pub use records::mic_users::playing;

/// The programs that play sound now: none is known on this system.
#[cfg(not(target_os = "linux"))]
pub async fn playing(_programs: &[Program]) -> Option<Vec<Program>> {
    None
}

/// The programs that use a microphone now: none is known on this system.
#[cfg(not(any(target_os = "linux", windows)))]
pub async fn mic_users(_programs: &[Program]) -> Option<Vec<MicUser>> {
    None
}

/// Whether this system has a file window that can be asked for a file.
pub fn has_file_window() -> bool {
    cfg!(target_os = "linux")
}

/// Why no file was chosen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoFileWindow;

/// Asks the PC's own file window for a file, or a folder when `folder` is true,
/// and waits until the person has answered. `Ok(None)`: they closed it.
/// It blocks, for as long as the person takes: call it from a thread of its own.
pub fn choose_file(folder: bool, title: &str) -> Result<Option<PathBuf>, NoFileWindow> {
    #[cfg(target_os = "linux")]
    {
        portal::choose(folder, title)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (folder, title);
        Err(NoFileWindow)
    }
}

/// A text as it is shown on one line: without control characters or signs that turn or
/// hide text, with its words joined by one space. Not cut: see `clean_name`.
pub fn clean_text(text: &str) -> String {
    let turns_or_hides = |c: char| matches!(c, '\u{ad}' | '\u{61c}' | '\u{180e}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{2064}' | '\u{2066}'..='\u{206f}' | '\u{feff}' | '\u{fff9}'..='\u{fffb}' | '\u{e0000}'..='\u{e007f}');
    let shown: String = text
        .chars()
        .filter(|c| !turns_or_hides(*c))
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let words: Vec<&str> = shown.split_whitespace().collect();
    words.join(" ")
}

/// A name as it is shown: one line, without control characters or signs that
/// turn or hide text, and not longer than `NAME_CHARS`.
pub fn clean_name(text: &str) -> String {
    clean_text(text)
        .chars()
        .take(NAME_CHARS)
        .collect::<String>()
        .trim_end()
        .to_string()
}

/// The order of a name in a list from A to Z: capitals and accents do not count.
pub fn order_key(name: &str) -> String {
    name.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' | 'ą' => 'a',
            'ç' | 'ć' | 'č' => 'c',
            'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ę' | 'ě' => 'e',
            'ì' | 'í' | 'î' | 'ï' | 'ī' => 'i',
            'ñ' | 'ń' | 'ň' => 'n',
            'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' | 'ō' => 'o',
            'ù' | 'ú' | 'û' | 'ü' | 'ū' | 'ů' => 'u',
            'ý' | 'ÿ' => 'y',
            'ł' => 'l',
            'ś' | 'š' => 's',
            'ź' | 'ż' | 'ž' => 'z',
            other => other,
        })
        .collect()
}

/// Puts `programs` in order from A to Z and takes out the ones that are listed twice.
pub fn sorted(mut programs: Vec<Program>) -> Vec<Program> {
    programs.sort_by_cached_key(|p| {
        (
            order_key(&p.name),
            p.name.clone(),
            p.command.clone(),
            p.args.clone(),
        )
    });
    programs.dedup_by(|a, b| a.name == b.name && a.command == b.command && a.args == b.args);
    programs
}

#[cfg(test)]
mod tests {
    use super::*;

    fn program(name: &str, command: &str) -> Program {
        Program {
            name: name.into(),
            command: command.into(),
            ..Program::default()
        }
    }

    #[test]
    fn a_name_is_one_line_without_control_characters_or_signs_that_turn_or_hide_text() {
        assert_eq!(clean_name("  Fire\u{200b}fox\n\tWeb  "), "Firefox Web");
        assert_eq!(clean_name("a\u{202e}txt.exe"), "atxt.exe");
        assert_eq!(clean_name("bell\u{7}\u{0}end"), "bell end");
        assert_eq!(clean_name("\u{feff}\u{2066}x\u{2069}"), "x");
        assert_eq!(
            clean_name(&"long ".repeat(100)).chars().count(),
            NAME_CHARS - 1
        );
        assert_eq!(clean_name("\u{200f} \n"), "");
    }

    #[test]
    fn the_list_runs_from_a_to_z_without_regard_to_capitals_and_accents_and_holds_each_once() {
        let listed = sorted(vec![
            program("zeal", "zeal"),
            program("Éditeur", "ed"),
            program("Files", "files"),
            program("eog", "eog"),
            program("Files", "files"),
            program("Files", "other"),
        ]);
        let names: Vec<(&str, &str)> = listed
            .iter()
            .map(|p| (p.name.as_str(), p.command.as_str()))
            .collect();
        assert_eq!(
            names,
            [
                ("Éditeur", "ed"),
                ("eog", "eog"),
                ("Files", "files"),
                ("Files", "other"),
                ("zeal", "zeal"),
            ]
        );
    }
}
