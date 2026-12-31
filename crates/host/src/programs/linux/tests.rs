//! Against folders of invented desktop entries, one for each rule.

use std::os::unix::fs::PermissionsExt;

use super::*;

/// A PC made of a temporary folder: `home/` is the person's own data folder,
/// `system/` and `extra/` the ones of `$XDG_DATA_DIRS`, `bin/` the search path.
struct Pc {
    dir: tempfile::TempDir,
    places: Places,
}

impl Pc {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("temp dir");
        let at = |name: &str| dir.path().join(name);
        let places = Places {
            data: vec![at("home"), at("system"), at("extra")],
            home: at("person"),
            config: at("config"),
            desktops: vec!["KDE".into()],
            languages: languages(None, Some("de_DE.UTF-8")),
            path: vec![at("bin")],
            terminal: None,
        };
        let pc = Self { dir, places };
        for name in ["app", "other", "tool"] {
            pc.runnable(name);
        }
        pc
    }

    fn at(&self, path: &str) -> std::path::PathBuf {
        self.dir.path().join(path)
    }

    fn write(&self, path: &str, content: &[u8]) {
        let path = self.at(path);
        std::fs::create_dir_all(path.parent().expect("a folder")).expect("folders");
        std::fs::write(path, content).expect("written");
    }

    fn runnable(&self, name: &str) {
        let path = format!("bin/{name}");
        self.write(&path, b"#!/bin/sh\n");
        std::fs::set_permissions(self.at(&path), std::fs::Permissions::from_mode(0o755))
            .expect("mode");
    }

    /// An entry `file` below `data/applications`, with `lines` after its type.
    fn entry(&self, data: &str, file: &str, lines: &str) {
        let text = format!("[Desktop Entry]\nType=Application\n{lines}\n");
        self.write(&format!("{data}/applications/{file}"), text.as_bytes());
    }

    /// Discord's entry, with a start file of this PC's own.
    fn discord(&self) {
        self.runnable("discord");
        let start = self.at("bin/discord");
        let line = format!("Name=Discord\nExec={} --url -- %u", start.display());
        self.entry("system", "discord.desktop", &line);
    }

    fn list(&self) -> Vec<Program> {
        list(&self.places, &mut |_| {})
    }

    fn names(&self) -> Vec<String> {
        self.list().into_iter().map(|p| p.name).collect()
    }

    fn one(&self, name: &str) -> Program {
        let list = self.list();
        list.iter()
            .find(|p| p.name == name)
            .unwrap_or_else(|| panic!("{name} is not listed: {list:?}"))
            .clone()
    }
}

#[test]
fn the_places_are_those_of_the_environment_and_a_relative_folder_does_not_count() {
    let places = Places::from(|name| {
        let value = match name {
            "HOME" => "/home/u",
            "XDG_DATA_DIRS" => "relative:/a:/b",
            "XDG_DATA_HOME" => "also/relative",
            "XDG_CURRENT_DESKTOP" => "ubuntu:GNOME",
            "LANG" => "de_DE.UTF-8",
            "LC_ALL" => "fr_FR.UTF-8",
            _ => return None,
        };
        Some(value.to_string())
    });
    assert_eq!(
        places.data,
        ["/home/u/.local/share", "/a", "/b"].map(PathBuf::from)
    );
    assert_eq!(places.desktops, ["ubuntu", "GNOME"]);
    assert_eq!(places.languages, ["fr_FR", "fr"]);
    assert_eq!(places.config, PathBuf::from("/home/u/.config"));
}

#[test]
fn a_program_has_its_name_in_the_language_of_the_pc_and_the_words_it_is_found_by() {
    let pc = Pc::new();
    pc.entry(
        "system",
        "app.desktop",
        "Name=Files\nName[de]=Dateien\nGenericName[de]=Dateiverwaltung\nKeywords[de]=Ordner;\n\
         Keywords=folder;\nExec=app --new %U\nCategories=Utility;FileManager;\nPath=/",
    );
    let program = pc.one("Dateien");
    assert_eq!(program.command, "app");
    assert_eq!(program.args, ["--new"]);
    assert_eq!(program.cwd.as_deref(), Some("/"));
    assert_eq!(program.categories, ["Utility", "FileManager"]);
    for word in ["Files", "Dateiverwaltung", "Ordner", "folder", "app"] {
        assert!(program.also.contains(word), "{word}: {}", program.also);
    }
}

#[test]
fn the_first_folder_wins_and_a_hidden_entry_there_hides_the_ones_below() {
    let pc = Pc::new();
    pc.entry("system", "app.desktop", "Name=Of the system\nExec=app");
    pc.entry("home", "app.desktop", "Name=Of the person\nExec=other");
    pc.entry(
        "home",
        "gone.desktop",
        "Name=Removed\nExec=app\nHidden=true",
    );
    pc.entry("system", "gone.desktop", "Name=Still here\nExec=app");
    pc.entry("extra", "tool.desktop", "Name=Extra\nExec=tool");
    assert_eq!(pc.names(), ["Extra", "Of the person"]);
}

#[test]
fn an_entry_in_a_folder_is_the_same_as_one_named_with_a_hyphen() {
    let pc = Pc::new();
    pc.entry("home", "kde/app.desktop", "Name=Mine\nExec=app");
    pc.entry("system", "kde-app.desktop", "Name=Theirs\nExec=app");
    assert_eq!(pc.names(), ["Mine"]);
}

#[test]
fn entries_that_are_not_for_the_menu_of_this_desktop_are_left_out() {
    let pc = Pc::new();
    let out = [
        ("a", "Name=A\nExec=app\nNoDisplay=true"),
        ("b", "Name=B\nExec=app\nOnlyShowIn=GNOME;XFCE;"),
        ("c", "Name=C\nExec=app\nNotShowIn=KDE;"),
        ("d", "Name=D\nExec=app\nTryExec=not-there"),
        ("e", "Name=E\nExec=not-there"),
        ("f", "Name=F\nExec=/not/there"),
        ("g", "Exec=app"),
        ("h", "Name=H"),
        ("i", "Name=I\nExec=\"app"),
        ("j", "Name=\u{200b}\u{202e}\nExec=app"),
    ];
    for (file, lines) in out {
        pc.entry("system", &format!("{file}.desktop"), lines);
    }
    pc.write(
        "system/applications/link.desktop",
        b"[Desktop Entry]\nType=Link\nName=Link\nURL=https://example.invalid\n",
    );
    pc.write("system/applications/junk.desktop", &[0, 159, 146, 150]);
    pc.write("system/applications/notes.txt", b"[Desktop Entry]\n");
    pc.entry("system", "in.desktop", "Name=In\nExec=app\nOnlyShowIn=KDE;");
    pc.entry(
        "system",
        "tried.desktop",
        "Name=Tried\nExec=app\nTryExec=tool",
    );
    assert_eq!(pc.names(), ["In", "Tried"]);
}

#[test]
fn a_program_without_the_right_to_run_is_not_listed() {
    let pc = Pc::new();
    pc.write("bin/plain", b"#!/bin/sh\n");
    pc.entry("system", "a.desktop", "Name=Plain\nExec=plain");
    assert!(pc.names().is_empty());
}

#[test]
fn a_program_with_spaces_and_quotes_in_its_path_is_started_with_those_words() {
    let pc = Pc::new();
    pc.runnable("My App/run it");
    let path = pc.at("bin/My App/run it");
    pc.entry(
        "system",
        "a.desktop",
        &format!(
            "Name=Mine\nExec=\"{}\" \"--title=A \\\\\"b\\\\\"\" 100%% %f",
            path.display()
        ),
    );
    let program = pc.one("Mine");
    assert_eq!(program.command, path.to_str().expect("text"));
    assert_eq!(program.args, ["--title=A \"b\"", "100%"]);
}

#[test]
fn a_program_for_the_terminal_starts_in_the_pcs_terminal_or_is_left_out() {
    let mut pc = Pc::new();
    pc.entry(
        "system",
        "top.desktop",
        "Name=Top\nExec=tool -d 5\nTerminal=true",
    );
    assert!(pc.names().is_empty(), "no terminal: left out");
    pc.runnable("xterm");
    let program = pc.one("Top");
    assert_eq!(program.command, "xterm");
    assert_eq!(program.args, ["-e", "tool", "-d", "5"]);
    // The desktop's own terminal comes first, and one that is chosen before it.
    pc.runnable("konsole");
    assert_eq!(pc.one("Top").command, "konsole");
    pc.runnable("mine");
    pc.places.terminal = Some("mine".into());
    let chosen = pc.one("Top");
    assert_eq!(
        (chosen.command.as_str(), chosen.args[0].as_str()),
        ("mine", "-e")
    );
}

#[test]
fn a_hostile_name_is_one_short_line() {
    let pc = Pc::new();
    pc.entry(
        "system",
        "a.desktop",
        &format!("Name=Bad\\n\\t\u{202e}name{}\nExec=app", "x".repeat(5000)),
    );
    let name = pc.names().remove(0);
    assert!(name.starts_with("Bad name"), "{name}");
    assert_eq!(name.chars().count(), crate::programs::NAME_CHARS);
}

#[test]
fn a_pipe_or_a_huge_file_is_left_alone_and_does_not_hold_the_reading_up() {
    let pc = Pc::new();
    pc.entry("system", "a.desktop", "Name=A\nExec=app");
    let pipe = pc.at("system/applications/pipe.desktop");
    let path = std::ffi::CString::new(pipe.to_str().expect("text")).expect("no nul");
    // SAFETY: `path` is a valid C string that lives over the call.
    assert_eq!(unsafe { libc::mkfifo(path.as_ptr(), 0o600) }, 0);
    pc.entry(
        "system",
        "big.desktop",
        &format!("Name=Big\nExec=app\nComment={}", "x".repeat(300_000)),
    );
    // A folder that links to itself ends somewhere.
    std::os::unix::fs::symlink(".", pc.at("system/applications/round")).expect("link");
    assert_eq!(pc.names(), ["A"]);
}

#[test]
fn an_icon_is_a_png_of_the_chosen_theme_or_of_hicolor_or_pixmaps_at_a_size_that_fits() {
    let pc = Pc::new();
    let png = b"png";
    for path in [
        "system/icons/hicolor/48x48/apps/one.png",
        "system/icons/hicolor/32x32/apps/one.png",
        "system/icons/hicolor/256x256/apps/one.png",
        "system/icons/hicolor/256x256/apps/large.png",
        "system/icons/hicolor/128x128/apps/large.png",
        "system/icons/hicolor/16x16/apps/small.png",
        "system/icons/hicolor/scalable/apps/drawn.svg",
        "system/pixmaps/old.png",
        "system/icons/hicolor/64x64/apps/themed.png",
        "system/icons/Mine/apps/48/themed.png",
        "system/icons/Mine/actions/48/act.png",
        "home/icons/hicolor/48x48/apps/own.png",
        "person/.icons/hicolor/32x32@2x/apps/dot.png",
        "elsewhere/abs.png",
    ] {
        pc.write(path, png);
    }
    pc.write(
        "config/kdeglobals",
        b"[General]\nTheme=no\n[Icons]\nTheme=Mine\n",
    );
    let names = [
        "one", "large", "small", "drawn", "old.png", "themed", "act", "own", "dot",
    ];
    for (number, icon) in names.iter().enumerate() {
        pc.entry(
            "system",
            &format!("{number}.desktop"),
            &format!("Name={icon}\nExec=app {number}\nIcon={icon}"),
        );
    }
    let absolute = pc.at("elsewhere/abs.png");
    pc.entry(
        "system",
        "abs.desktop",
        &format!("Name=abs\nExec=app abs\nIcon={}", absolute.display()),
    );
    let icon = |name: &str| pc.one(name).icon;
    let is = |name: &str, path: &str| assert_eq!(icon(name), Some(pc.at(path)), "{name}");
    is("one", "system/icons/hicolor/48x48/apps/one.png");
    is("large", "system/icons/hicolor/128x128/apps/large.png");
    is("old.png", "system/pixmaps/old.png");
    is("themed", "system/icons/Mine/apps/48/themed.png");
    is("own", "home/icons/hicolor/48x48/apps/own.png");
    is("dot", "person/.icons/hicolor/32x32@2x/apps/dot.png");
    is("abs", "elsewhere/abs.png");
    assert_eq!(icon("small"), None);
    assert_eq!(icon("drawn"), None, "no SVG");
    assert_eq!(icon("act"), None, "pictures of actions are no program's");
}

#[test]
fn the_list_runs_from_a_to_z_and_a_program_that_is_there_twice_stands_once() {
    let pc = Pc::new();
    pc.entry("system", "z.desktop", "Name=zed\nExec=app");
    pc.entry("system", "b.desktop", "Name=Beta\nExec=app");
    pc.entry("system", "a.desktop", "Name=alpha\nExec=app");
    pc.entry("extra", "copy.desktop", "Name=Beta\nExec=app %U");
    assert_eq!(pc.names(), ["alpha", "Beta", "zed"]);
}

#[test]
fn the_processes_of_the_own_user_show_which_programs_are_open() {
    let pc = Pc::new();
    pc.entry("system", "a.desktop", "Name=Open\nExec=app");
    pc.entry("system", "b.desktop", "Name=Closed\nExec=other");
    pc.entry("system", "c.desktop", "Name=Later\nExec=tool --window");
    let process = |pid: u32, comm: &str, cmdline: &[u8], started: u64| {
        let stat = format!("{pid} ({comm}) S 1 1 1 0 -1 0 0 0 0 0 0 0 0 0 20 0 1 0 {started} 0");
        pc.write(&format!("proc/{pid}/comm"), format!("{comm}\n").as_bytes());
        pc.write(&format!("proc/{pid}/cmdline"), cmdline);
        pc.write(&format!("proc/{pid}/stat"), stat.as_bytes());
    };
    process(10, "app", b"app\0", 100);
    process(11, "tool", b"/usr/bin/tool\0--window\0", 200);
    std::fs::create_dir_all(pc.at("proc/self")).expect("self");
    let programs = pc.list();
    let open: Vec<&str> = running(&pc.at("proc"), &programs)
        .into_iter()
        .map(|i| programs[i].name.as_str())
        .collect();
    assert_eq!(open, ["Later", "Open"]);
}

#[test]
fn a_start_line_written_with_spaces_is_read_as_the_program_and_its_arguments() {
    let pc = Pc::new();
    let exe = "/home/x/.config/discord/app-1.0.177/Discord";
    pc.discord();
    let process = |pid: u32, line: &str, started: u64| {
        let stat = format!("{pid} (Discord) S 1 1 1 0 -1 0 0 0 0 0 0 0 0 0 20 0 1 0 {started} 0");
        pc.write(&format!("proc/{pid}/comm"), b"Discord\n");
        pc.write(&format!("proc/{pid}/cmdline"), line.as_bytes());
        pc.write(&format!("proc/{pid}/stat"), stat.as_bytes());
        std::os::unix::fs::symlink(exe, pc.at(&format!("proc/{pid}/exe"))).expect("exe");
    };
    std::fs::create_dir_all(pc.at("proc/self")).expect("self");
    // A helper counts by name, as a program without arguments does (a browser's too).
    process(21, &format!("{exe} --type=zygote --no-sandbox"), 100);
    let programs = pc.list();
    let open = |programs: &[Program]| -> Vec<String> {
        running(&pc.at("proc"), programs)
            .into_iter()
            .map(|i| programs[i].name.clone())
            .collect()
    };
    assert_eq!(open(&programs), ["Discord"]);
    process(20, &format!("{exe} --url --"), 200);
    assert_eq!(open(&programs), ["Discord"]);
    let of_20 = super::process(&pc.at("proc/20")).expect("process");
    assert_eq!(of_20.args, ["--url", "--"]);
    assert!(of_20.names.iter().any(|n| n == "Discord"));
}

#[test]
fn discord_started_plain_or_with_other_options_is_open() {
    let exe = "/home/x/.config/discord/app-1.0.177/Discord";
    let open_with = |line: &str| -> bool {
        let pc = Pc::new();
        pc.discord();
        pc.write("proc/20/comm", b"Discord\n");
        pc.write("proc/20/cmdline", line.as_bytes());
        pc.write(
            "proc/20/stat",
            b"20 (Discord) S 1 1 1 0 -1 0 0 0 0 0 0 0 0 0 20 0 1 0 100 0",
        );
        std::os::unix::fs::symlink(exe, pc.at("proc/20/exe")).expect("exe");
        std::fs::create_dir_all(pc.at("proc/self")).expect("self");
        !running(&pc.at("proc"), &pc.list()).is_empty()
    };
    assert!(open_with(exe), "started plain");
    assert!(
        open_with(&format!("{exe} --start-minimized")),
        "started with another option"
    );
}

#[test]
fn a_path_with_a_space_and_no_arguments_stays_one_name_and_another_line_is_kept() {
    let pc = Pc::new();
    let exe = "/opt/my app/tool";
    let process = |pid: u32, line: &str| {
        pc.write(&format!("proc/{pid}/comm"), b"tool\n");
        pc.write(&format!("proc/{pid}/cmdline"), line.as_bytes());
        pc.write(
            &format!("proc/{pid}/stat"),
            b"1 (tool) S 1 1 1 0 -1 0 0 0 0 0 0 0 0 0 20 0 1 0 1 0",
        );
        std::os::unix::fs::symlink(exe, pc.at(&format!("proc/{pid}/exe"))).expect("exe");
    };
    process(30, exe);
    let alone = super::process(&pc.at("proc/30")).expect("process");
    assert!(alone.args.is_empty());
    assert!(alone.names.iter().any(|n| n == "tool"));
    process(31, "other --url --");
    assert!(
        super::process(&pc.at("proc/31"))
            .expect("process")
            .args
            .is_empty()
    );
}

#[test]
fn the_picture_is_a_png_of_64_or_more_then_a_drawing_then_the_biggest_png() {
    let pc = Pc::new();
    // A PNG's first bytes, up to its width: all that is read of one in a folder without a size.
    let header =
        |width: u32| [&b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR"[..], &width.to_be_bytes()].concat();
    let hicolor = "system/icons/hicolor";
    for path in [
        "48x48/apps/sharp.png",
        "64x64/apps/sharp.png",
        "256x256/apps/sharp.png",
        "128x128/apps/sharp.png",
        "scalable/apps/sharp.svg",
        "48x48/apps/drawn.png",
        "16x16/apps/drawn.svg",
        "scalable/apps/drawn.svg",
        "16x16/apps/tiny.png",
        "48x48/apps/tiny.png",
    ] {
        pc.write(&format!("{hicolor}/{path}"), &header(1));
    }
    pc.write("system/pixmaps/flat.png", &header(32));
    pc.write("system/pixmaps/flat.svg", b"<svg/>");
    pc.write("system/pixmaps/wide.png", &header(96));
    pc.write("system/pixmaps/wide.svg", b"<svg/>");
    pc.write("elsewhere/abs.svg", b"<svg/>");
    let absolute = pc.at("elsewhere/abs.svg");
    let absolute = absolute.to_str().expect("text");
    for (number, icon) in ["sharp", "drawn", "tiny", "flat", "wide", absolute]
        .iter()
        .enumerate()
    {
        pc.entry(
            "system",
            &format!("{number}.desktop"),
            &format!("Name=p{number}\nExec=app {number}\nIcon={icon}"),
        );
    }
    let is = |number: usize, path: &str| {
        let picture = pc.one(&format!("p{number}")).picture;
        assert_eq!(picture, Some(pc.at(path)), "p{number}");
    };
    is(0, "system/icons/hicolor/128x128/apps/sharp.png");
    is(1, "system/icons/hicolor/scalable/apps/drawn.svg");
    is(2, "system/icons/hicolor/48x48/apps/tiny.png");
    is(3, "system/pixmaps/flat.svg");
    is(4, "system/pixmaps/wide.png");
    is(5, "elsewhere/abs.svg");
    assert_eq!(pc.one("p5").icon, None, "the icon stays a PNG");
}

#[test]
fn a_player_finds_its_program_by_desktop_entry_else_by_the_name_it_runs_as() {
    let pc = Pc::new();
    pc.entry(
        "system",
        "org.invented.Player.desktop",
        "Name=Player\nExec=app",
    );
    pc.entry("system", "other.desktop", "Name=Other\nExec=other");
    let found = |entry: &str, app: &str| of_player(&pc.places, entry, app).map(|p| p.name);
    assert_eq!(found("org.invented.player", "other"), Some("Player".into()));
    assert_eq!(found("", "other"), Some("Other".into()));
    assert_eq!(found("unknown", "App"), Some("Player".into()));
    assert_eq!(found("../../bin/app", "nothing"), None);
}
