//! The release file list lives in one place, `scripts/release-files.sh`. The
//! names the app looks for must be the new names in that list, and the copies
//! under the 0.1.x names must be the ones an older app looks for.

use std::path::Path;
use std::process::Command;

use deck_host::update::wanted_asset_names;

/// Runs `release_files VERSION` from the script and returns its lines as
/// (name, source) pairs; the source is empty for a file that is not a copy.
fn release_files(version: &str) -> Vec<(String, String)> {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/release-files.sh");
    let output = Command::new("bash")
        .arg("-c")
        .arg("source \"$1\" && release_files \"$2\"")
        .arg("bash")
        .arg(&script)
        .arg(version)
        .output()
        .expect("bash runs");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout)
        .expect("utf-8")
        .lines()
        .map(|line| {
            let mut parts = line.split_whitespace();
            let name = parts.next().unwrap_or("").to_owned();
            let source = parts.next().unwrap_or("").to_owned();
            (name, source)
        })
        .collect()
}

#[test]
fn the_app_wants_exactly_the_new_names_listed_in_the_release_file_list() {
    let listed: Vec<String> = release_files("0.2.0")
        .into_iter()
        .filter(|(_, source)| source.is_empty())
        .map(|(name, _)| name)
        .collect();
    for name in wanted_asset_names("0.2.0") {
        if name.starts_with("SHA256SUMS") {
            continue;
        }
        assert!(listed.contains(&name), "{name} is not in release-files.sh");
    }
}

#[test]
fn every_legacy_copy_is_the_same_file_as_a_new_name() {
    let files = release_files("0.2.0");
    let copies: Vec<(String, String)> = files
        .iter()
        .filter(|(_, source)| !source.is_empty())
        .cloned()
        .collect();
    assert_eq!(
        copies,
        [
            (
                "DeckHost-x86_64.AppImage".to_owned(),
                "DrawerDeck-x86_64.AppImage".to_owned()
            ),
            (
                "DeckHost-Setup.exe".to_owned(),
                "DrawerDeck-Setup.exe".to_owned()
            ),
            (
                "deck-host-0.2.0-linux-x86_64.tar.gz".to_owned(),
                "drawerdeck-0.2.0-linux-x86_64.tar.gz".to_owned()
            ),
        ]
    );
    for (name, source) in &copies {
        assert!(
            files.iter().any(|(n, s)| n == source && s.is_empty()),
            "{name} copies {source}"
        );
    }
}

#[test]
fn the_release_file_list_names_the_version_it_is_given() {
    let files = release_files("1.4.0-rc1");
    assert!(
        files
            .iter()
            .any(|(n, _)| n == "drawerdeck_1.4.0-rc1_amd64.deb")
    );
    assert!(
        files
            .iter()
            .any(|(n, _)| n == "drawerdeck-1.4.0-rc1-linux-x86_64.tar.gz")
    );
    assert!(
        files
            .iter()
            .any(|(n, _)| n == "deck-host-1.4.0-rc1-linux-x86_64.tar.gz")
    );
}
