//! Text a person can read or type must say DrawerDeck. The names of earlier
//! releases ("Open Deck", "OpenDeck", "Deck Host", "DeckHost") may stay only in
//! the places listed in `LEGACY`, where they must match what an older install
//! has stored, runs under or leaves on disk.
//!
//! The test reads the sources of the shipped code, packaging, scripts, the
//! workflows and the examples. Test code is skipped (Rust `#[cfg(test)]` blocks,
//! `tests/` folders, the web client's Node tests and the container checks in
//! `packaging/verify/`), because tests may name the old forms on purpose.
//! Comments are read too.

use std::fs;
use std::path::{Path, PathBuf};

const NEEDLES: [&str; 4] = ["Open Deck", "OpenDeck", "Deck Host", "DeckHost"];

/// (file relative to the repository, text of a line that may keep an old name).
/// Each entry is one place that keeps an old name on purpose.
const LEGACY: &[(&str, &str)] = &[
    // The PC names an earlier build stored, replaced when they are loaded.
    ("crates/host/src/identity.rs", "const LEGACY_HOST_NAMES"),
    // The sign-in value keeps its name, so an install keeps its entry; the comment says why.
    (
        "crates/desktop/src/autostart.rs",
        "pub const ENTRY_NAME: &str = \"Deck Host\";",
    ),
    ("crates/desktop/src/autostart.rs", "Kept as \"Deck Host\""),
    // The installer's file and folder names: the install folder, the uninstall key and the
    // sign-in value keep their names; the old program and Start Menu entries are removed.
    ("packaging/windows/installer.nsi", "UNINST_KEY"),
    ("packaging/windows/installer.nsi", "RUN_VALUE"),
    ("packaging/windows/installer.nsi", "OLD_"),
    ("packaging/windows/installer.nsi", "LEGACY_"),
    (
        "packaging/windows/installer.nsi",
        "InstallDir \"$LOCALAPPDATA\\Programs\\Deck Host\"",
    ),
    (
        "packaging/windows/installer.nsi",
        "Earlier versions ran as DeckHost.exe",
    ),
    // The Debian package relations that let the new package replace the old one.
    ("packaging/linux/build-deb.sh", "Provides: deck-host"),
    ("packaging/linux/build-deb.sh", "Conflicts: deck-host"),
    ("packaging/linux/build-deb.sh", "Replaces: deck-host"),
    // The release file list: the copies under the names an update from 0.1.x looks for.
    ("scripts/release-files.sh", "DeckHost"),
    ("scripts/release-files.sh", "deck-host"),
    // The brand's source picture files keep the names they were given.
    ("scripts/process-brand.py", "OpenDeckLogo"),
];

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn is_binary_asset(path: &Path) -> bool {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    matches!(
        ext,
        "png" | "webp" | "ico" | "ttf" | "rgba" | "woff" | "woff2" | "pem" | "der" | "jpg" | "gif"
    )
}

fn collect(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|e| e.path())).collect();
    entries.sort();
    for path in entries {
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if path.is_dir() {
            if name == "target"
                || name == "node_modules"
                || name == "__pycache__"
                || name == "dist"
                || name == "test"
                || name.ends_with("tests")
            {
                continue;
            }
            collect(&path, out);
        } else if !is_binary_asset(&path) && !name.ends_with("_tests.rs") && name != "tests.rs" {
            out.push(path);
        }
    }
}

/// Source files that a person can see text from. Only the parts that ship or run.
fn scanned_files(root: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for area in [
        "crates",
        "web/public",
        "packaging",
        "scripts",
        ".github/workflows",
        "examples",
    ] {
        collect(&root.join(area), &mut files);
    }
    files.retain(|path| {
        let rel = path
            .strip_prefix(root)
            .unwrap_or(path)
            .to_string_lossy()
            .replace('\\', "/");
        // Test-only helpers and the Node tests of the web client.
        !rel.contains("/tests/")
            && !rel.starts_with("scripts/tests/")
            && !rel.contains("/test/")
            && !rel.starts_with("packaging/verify/")
    });
    files
}

/// The lines of a file that is not test code. A Rust item marked `#[cfg(test)]`
/// is left out, from its marker through its closing brace.
fn code_lines(text: &str, is_rust: bool) -> Vec<(usize, &str)> {
    let mut kept = Vec::new();
    let mut pending = false;
    let mut inside = false;
    let mut depth: i64 = 0;
    for (index, line) in text.lines().enumerate() {
        let opens = line.matches('{').count() as i64;
        let closes = line.matches('}').count() as i64;
        if !is_rust {
            kept.push((index + 1, line));
            continue;
        }
        if inside {
            depth += opens - closes;
            if depth <= 0 {
                inside = false;
            }
            continue;
        }
        if pending {
            if opens > 0 {
                depth = opens - closes;
                inside = depth > 0;
                pending = false;
                continue;
            }
            if line.trim_end().ends_with(';') {
                pending = false;
            }
            continue;
        }
        if line.trim() == "#[cfg(test)]" {
            pending = true;
            continue;
        }
        kept.push((index + 1, line));
    }
    kept
}

fn is_allowed(rel: &str, line: &str) -> bool {
    LEGACY
        .iter()
        .any(|(file, text)| *file == rel && line.contains(text))
}

#[test]
fn no_text_a_person_sees_uses_an_earlier_release_name() {
    let root = repo_root();
    let mut found = Vec::new();
    for path in scanned_files(&root) {
        let Ok(text) = fs::read_to_string(&path) else {
            continue;
        };
        let rel = path
            .strip_prefix(&root)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");
        let is_rust = path.extension().and_then(|e| e.to_str()) == Some("rs");
        for (number, line) in code_lines(&text, is_rust) {
            if NEEDLES.iter().any(|needle| line.contains(needle)) && !is_allowed(&rel, line) {
                found.push(format!("{rel}:{number}: {}", line.trim()));
            }
        }
    }
    assert!(
        found.is_empty(),
        "earlier release names in text a person sees:\n{}",
        found.join("\n")
    );
}

#[test]
fn the_scanner_skips_test_blocks_and_reads_comments() {
    let text = "// Open Deck in a comment\n#[cfg(test)]\nmod tests {\n    const X: &str = \"Open Deck\";\n}\nconst Y: &str = \"DeckHost\";\n";
    let lines: Vec<&str> = code_lines(text, true).into_iter().map(|(_, l)| l).collect();
    assert_eq!(
        lines,
        ["// Open Deck in a comment", "const Y: &str = \"DeckHost\";"]
    );
}
