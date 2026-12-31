use std::path::PathBuf;

use super::*;

const FILE: FileKind = FileKind {
    folder: false,
    executable: false,
};
const RUNNABLE: FileKind = FileKind {
    folder: false,
    executable: true,
};
const FOLDER: FileKind = FileKind {
    folder: true,
    executable: true,
};
const ELF: &[u8] = b"\x7fELF\x02\x01\x01";

fn all(_: &str) -> bool {
    true
}

fn words(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| word.to_string()).collect()
}

fn on_linux(file: &str, head: &[u8], kind: FileKind, quiet: bool, have: &[&str]) -> How {
    how(Path::new(file), head, kind, quiet, false, &|name| {
        have.contains(&name)
    })
}

fn on_windows(file: &str, quiet: bool, have: &[&str]) -> How {
    how(Path::new(file), b"", FILE, quiet, true, &|name| {
        have.contains(&name)
    })
}

fn refused(how: How) -> (RunFault, &'static str, &'static str) {
    match how {
        How::No(refused) => (refused.fault, refused.needs, refused.words),
        other => panic!("not refused: {other:?}"),
    }
}

#[test]
fn windows_gives_every_file_to_the_system() {
    for file in [
        "a.lnk", "a.bat", "a.cmd", "a.exe", "a.ps1", "a.pdf", "a.url", "a.py",
    ] {
        let path = format!(r"C:\Things\{file}");
        assert_eq!(on_windows(&path, false, &[]), How::Hand, "{file}");
    }
    let folder = how(Path::new(r"C:\Things"), b"", FOLDER, false, true, &all);
    assert_eq!(folder, How::Hand);
}

#[test]
fn quietly_on_windows_a_program_and_a_batch_file_are_started_themselves() {
    for file in [r"C:\a b\x.EXE", r"C:\a b\x.bat", r"C:\a b\x.cmd"] {
        assert_eq!(on_windows(file, true, &[]), How::Quiet(words(&[file])));
    }
    let script = r"C:\x.ps1";
    assert_eq!(
        on_windows(script, true, &["powershell"]),
        How::Quiet(words(&[
            "powershell",
            "-NoProfile",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
            script
        ]))
    );
    assert_eq!(
        on_windows(r"C:\x.py", true, &["python", "py"]),
        How::Quiet(words(&["py", r"C:\x.py"]))
    );
    assert_eq!(
        on_windows(r"C:\x.pyw", true, &["python"]),
        How::Quiet(words(&["python", r"C:\x.pyw"]))
    );
    let shop = how(
        Path::new(r"C:\x.py"),
        b"#!/usr/bin/env python3\r\n",
        FILE,
        true,
        true,
        &all,
    );
    assert_eq!(shop, How::Quiet(words(&["py", r"C:\x.py"])));
    for file in [r"C:\x.lnk", r"C:\x.pdf", r"C:\x.url"] {
        assert_eq!(refused(on_windows(file, true, &[])).2, NOT_QUIET, "{file}");
    }
}

#[test]
fn linux_gives_folders_documents_and_pictures_to_the_system() {
    for file in ["/a/notes.txt", "/a/cat.png", "/a/game.exe", "/a/none"] {
        assert_eq!(
            on_linux(file, b"words", RUNNABLE, false, &[]),
            How::Hand,
            "{file}"
        );
        assert_eq!(
            refused(on_linux(file, b"words", FILE, true, &[])).2,
            NOT_QUIET
        );
    }
    assert_eq!(on_linux("/a/b.sh", b"", FOLDER, false, &[]), How::Hand);
    assert_eq!(refused(on_linux("/a", b"", FOLDER, true, &[])).2, NOT_QUIET);
}

#[test]
fn a_program_runs_only_with_the_right_to_run() {
    for (file, head) in [("/a/tool", ELF), ("/a/Sketch.AppImage", b"".as_slice())] {
        assert_eq!(on_linux(file, head, RUNNABLE, false, &[]), How::Program);
        assert_eq!(
            on_linux(file, head, RUNNABLE, true, &[]),
            How::Quiet(words(&[file]))
        );
        for quiet in [false, true] {
            assert_eq!(
                refused(on_linux(file, head, FILE, quiet, &[])).0,
                RunFault::NotAllowed
            );
        }
    }
}

#[test]
fn a_desktop_entry_is_read_even_with_a_first_line() {
    let head = b"#!/usr/bin/env xdg-open\n[Desktop Entry]\n";
    assert_eq!(
        on_linux("/a/x.desktop", head, FILE, false, &["xdg-open"]),
        How::Entry
    );
    assert_eq!(
        refused(on_linux("/a/x.desktop", head, FILE, true, &[])).2,
        NOT_QUIET
    );
}

#[test]
fn a_script_runs_in_the_first_terminal_of_the_pc_or_quietly() {
    let file = "/a b/x.sh";
    let cases: [(&str, &[&str]); 4] = [
        ("konsole", &["konsole", "-e"]),
        ("gnome-terminal", &["gnome-terminal", "--"]),
        ("wezterm", &["wezterm", "start", "--"]),
        ("foot", &["foot"]),
    ];
    for (terminal, before) in cases {
        let mut expected = words(before);
        expected.extend(words(&["sh", file]));
        assert_eq!(
            on_linux(file, b"", FILE, false, &["sh", terminal]),
            How::Terminal(expected)
        );
    }
    assert_eq!(
        on_linux(file, b"", FILE, false, &["sh", "xterm", "konsole"]),
        How::Terminal(words(&["konsole", "-e", "sh", file]))
    );
    assert_eq!(
        refused(on_linux(file, b"", FILE, false, &["sh"])),
        (RunFault::NoProgram, "", "No terminal program on this PC.")
    );
    assert_eq!(
        on_linux(file, b"", FILE, true, &["sh"]),
        How::Quiet(words(&["sh", file]))
    );
}

#[test]
fn the_first_line_says_what_runs_a_script() {
    let quiet = |file: &str, head: &str, have: &[&str]| {
        on_linux(file, head.as_bytes(), RUNNABLE, true, have)
    };
    assert_eq!(
        quiet("/a/x", "#!/usr/bin/env node\n", &["node"]),
        How::Quiet(words(&["node", "/a/x"]))
    );
    assert_eq!(
        quiet("/a/x", "#!/usr/bin/env -S deno run -A\n", &["deno"]),
        How::Quiet(words(&["deno", "run", "-A", "/a/x"]))
    );
    assert_eq!(
        quiet(
            "/a/x.py",
            "#! /opt/venv/bin/python -u\n",
            &["/opt/venv/bin/python", "python"]
        ),
        How::Quiet(words(&["/opt/venv/bin/python", "-u", "/a/x.py"]))
    );
    assert_eq!(
        quiet("/a/x", "#!/gone/bin/bash\n", &["bash"]),
        How::Quiet(words(&["bash", "/a/x"]))
    );
    // The program of the first line is missing: the ending says.
    assert_eq!(
        quiet("/a/x.sh", "#!/usr/bin/env dash\n", &["sh"]),
        How::Quiet(words(&["sh", "/a/x.sh"]))
    );
    assert_eq!(
        refused(quiet("/a/x", "#!/usr/bin/env ruby\n", &[])),
        (RunFault::NoInterpreter, "Ruby", NO_INTERPRETER)
    );
    assert_eq!(refused(quiet("/a/x", "#!/bin/secretly-named\n", &[])).1, "");
}

#[test]
fn the_ending_says_what_runs_a_script() {
    for (ending, program) in [
        ("sh", "sh"),
        ("bash", "bash"),
        ("zsh", "zsh"),
        ("fish", "fish"),
        ("py", "python3"),
        ("pyw", "python3"),
        ("js", "node"),
        ("mjs", "node"),
        ("cjs", "node"),
        ("rb", "ruby"),
        ("pl", "perl"),
        ("lua", "lua"),
        ("PHP", "php"),
    ] {
        let file = format!("/a/x.{ending}");
        assert_eq!(
            on_linux(&file, b"", FILE, true, &[program]),
            How::Quiet(words(&[program, &file]))
        );
    }
    for (ending, needs) in [
        ("js", "Node.js"),
        ("rb", "Ruby"),
        ("py", "Python"),
        ("bat", "Command Prompt"),
        ("ahk", "AutoHotkey"),
        ("ps1", "PowerShell"),
    ] {
        let how = on_linux(&format!("/a/x.{ending}"), b"", FILE, false, &[]);
        assert_eq!(refused(how).1, needs);
    }
}

fn written(dir: &Path, name: &str, text: &str) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, text).expect("a test file");
    path
}

#[test]
fn a_plan_reads_the_file_and_starts_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let note = written(dir.path(), "note.txt", "words");
    assert_eq!(
        plan(&note, false, false, &all),
        Plan::Start {
            command: OPENER.to_string(),
            args: vec![note.display().to_string()],
        }
    );
    assert_eq!(plan(&note, false, true, &all), Plan::System);

    let entry = written(
        dir.path(),
        "tool.desktop",
        "[Desktop Entry]\nExec=invented-tool --new %U\n",
    );
    assert_eq!(
        plan(&entry, false, false, &all),
        Plan::Start {
            command: "invented-tool".to_string(),
            args: words(&["--new"]),
        }
    );
    let in_window = written(
        dir.path(),
        "top.desktop",
        "[Desktop Entry]\nExec=invented-top\nTerminal=true\n",
    );
    assert_eq!(
        plan(&in_window, false, false, &|name| name == "kitty"),
        Plan::Start {
            command: "kitty".to_string(),
            args: words(&["invented-top"]),
        }
    );
    let empty = written(dir.path(), "empty.desktop", "[Desktop Entry]\n");
    assert!(matches!(plan(&empty, false, false, &all), Plan::No(_)));
}

#[cfg(unix)]
#[test]
fn a_program_is_known_by_its_ending_or_its_first_bytes_and_right_to_run() {
    use std::os::unix::fs::PermissionsExt;

    let dir = tempfile::tempdir().unwrap();
    let tool = written(dir.path(), "tool", "\u{7f}ELF and more");
    let text = tool.display().to_string();
    assert!(!opens_program(&text, false));
    std::fs::set_permissions(&tool, std::fs::Permissions::from_mode(0o700)).unwrap();
    assert!(opens_program(&text, false));
    assert!(!opens_program(&text, true));
    for name in ["x.exe", "x.lnk", "x.AppImage", "x.desktop"] {
        assert!(opens_program(&format!("/gone/{name}"), false), "{name}");
    }
    for name in ["x.sh", "x.pdf", "x.bat", "x"] {
        assert!(!opens_program(&format!("/gone/{name}"), false), "{name}");
    }
}

#[test]
fn windows_answer_to_opening_a_file() {
    assert_eq!(shell_fault(33, 0), None);
    assert_eq!(shell_fault(42, 1223), None);
    for (answer, last, fault) in [
        (2, 2, RunFault::FileGone),
        (3, 3, RunFault::FolderGone),
        (5, 5, RunFault::NotAllowed),
        (5, 1223, RunFault::NotAllowed),
        (31, 1155, RunFault::NoProgram),
        (0, 8, RunFault::Unspecified),
        (32, 0, RunFault::Unspecified),
    ] {
        assert_eq!(shell_fault(answer, last), Some(fault), "{answer} {last}");
    }
}

#[test]
fn an_old_buttons_batch_file_or_shortcut_is_given_to_windows() {
    let explorer = |file: &str| {
        let args = words(&[file]);
        old_file("explorer.exe", &args).map(str::to_string)
    };
    for file in [
        r"C:\a b\x.BAT",
        r"C:\x.cmd",
        r"C:\x.lnk",
        r"C:\x, y.ps1",
        r"\\nas\x.url",
    ] {
        assert_eq!(old_file(file, &[]), Some(file));
        assert_eq!(explorer(file).as_deref(), Some(file));
    }
    for file in [
        r"C:\x.exe",
        r"C:\notes.txt",
        "x.bat",
        "https://x.test/a.url",
    ] {
        assert_eq!(old_file(file, &[]), None, "{file}");
        assert_eq!(explorer(file), None, "{file}");
    }
    assert_eq!(old_file(r"C:\x.bat", &words(&["one"])), None);
    assert_eq!(old_file("tool.exe", &words(&[r"C:\x.lnk"])), None);
}

#[test]
fn a_path_is_absolute_for_its_own_system_only() {
    for file in [
        r"C:\tools\a.bat",
        "d:/a.txt",
        r"\\pc\share\a",
        "//pc/share/a",
    ] {
        assert!(absolute_here(file, true), "{file}");
    }
    for file in ["/home/a.sh", "//pc/share/a"] {
        assert!(absolute_here(file, false), "{file}");
    }
    for file in [r"C:\tools\a.bat", "d:/a.txt", r"\\pc\share\a", "a.sh"] {
        assert!(!absolute_here(file, false), "{file}");
    }
    for file in ["/home/a.sh", "C:a.txt", "a.bat"] {
        assert!(!absolute_here(file, true), "{file}");
    }
    assert!(!opens_program(r"C:\tools\a.exe", false));
    assert!(!opens_program("/usr/bin/a.AppImage", true));
}

#[test]
fn quietly_fits_programs_and_scripts_only() {
    let dir = tempfile::tempdir().unwrap();
    let fits =
        |name: &str, text: &str, windows| quiet_fits(&written(dir.path(), name, text), windows);
    for windows in [false, true] {
        for name in ["a.sh", "a.ps1", "a.py", "a.js"] {
            assert!(fits(name, "words", windows), "{name}");
        }
        for name in [
            "a.lnk",
            "a.url",
            "a.desktop",
            "a.png",
            "a.pdf",
            "a.txt",
            "plain",
        ] {
            assert!(!fits(name, "words", windows), "{name}");
        }
        assert!(fits("tool", "#!/bin/sh\n", windows));
        assert!(!quiet_fits(dir.path(), windows));
    }
    for name in ["a.exe", "a.bat", "a.cmd"] {
        assert!(fits(name, "words", true), "{name}");
    }
    assert!(!fits("a.exe", "words", false));
    assert!(fits("tool", "\u{7f}ELF", false));
    assert!(fits("a.AppImage", "words", false));
}

#[test]
fn windows_does_not_run_every_script_at_a_double_click() {
    for ending in [
        "ps1", "js", "mjs", "cjs", "sh", "bash", "zsh", "fish", "rb", "pl", "lua", "php",
    ] {
        let file = PathBuf::from(format!("a.{ending}"));
        assert!(!double_click_runs(&file, true), "{ending}");
        assert!(double_click_runs(&file, false), "{ending}");
    }
    for name in ["a.bat", "a.py", "a.ahk", "a.exe", "a.pdf"] {
        assert!(double_click_runs(Path::new(name), true), "{name}");
    }
}
