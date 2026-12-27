//! OpenCode's asks switch: the setting in the config file and the service's asks move together,
//! a file that cannot be written changes nothing, and a dev host reads nothing of this PC.

use std::fs;
use std::path::{Path, PathBuf};

use super::{AskService, open_switch};
use crate::chats::source::Locations;
use crate::config::{DEFAULT_CONFIG_TOML, HostConfig};

fn config_file(dir: &Path) -> PathBuf {
    let file = dir.join("config.toml");
    fs::write(&file, DEFAULT_CONFIG_TOML).expect("config");
    file
}

fn locations(dir: &Path) -> Locations {
    Locations {
        command_dirs: vec![dir.join("bin")],
        home: Some(dir.join("home")),
        opencode_db: None,
        xdg_data_home: None,
    }
}

fn setting_in(file: &Path) -> bool {
    HostConfig::load_or_create(file)
        .expect("the file parses")
        .asks
        .opencode
}

#[tokio::test]
async fn the_switch_follows_the_file_and_the_service_together() {
    let dir = tempfile::tempdir().expect("temp");
    let file = config_file(dir.path());
    let service = AskService::start();
    let switch = open_switch(&service, &file, Some(locations(dir.path())), false);
    assert!(!switch.is_on(), "off at first");
    switch.set(true).expect("switched on");
    assert!(switch.is_on());
    assert!(setting_in(&file));
    switch.set(false).expect("switched off");
    assert!(!switch.is_on());
    assert!(!setting_in(&file));
}

#[tokio::test]
async fn a_file_that_cannot_be_written_changes_nothing() {
    let dir = tempfile::tempdir().expect("temp");
    let file = config_file(dir.path());
    let service = AskService::start();
    let switch = open_switch(&service, &file, Some(locations(dir.path())), false);
    fs::remove_file(&file).expect("remove");
    fs::create_dir(&file).expect("a folder where the file was");
    assert!(switch.set(true).is_err());
    assert!(!switch.is_on(), "a switch that did not save is not on");

    let dir = tempfile::tempdir().expect("temp");
    let file = config_file(dir.path());
    let switch = open_switch(&service, &file, Some(locations(dir.path())), false);
    switch.set(true).expect("on");
    fs::remove_file(&file).expect("remove");
    fs::create_dir(&file).expect("a folder where the file was");
    assert!(switch.set(false).is_err());
    assert!(switch.is_on(), "an off that did not save leaves it on");
}

#[tokio::test]
async fn a_dev_host_reads_nothing_of_this_pc_and_cannot_switch() {
    let dir = tempfile::tempdir().expect("temp");
    let file = config_file(dir.path());
    let service = AskService::start();
    let switch = open_switch(&service, &file, None, true);
    assert!(
        !switch.is_on(),
        "a dev host is off even when the file says on"
    );
    assert!(!switch.command_found());
    assert!(switch.set(true).is_err());
    assert!(!switch.is_on());
}

#[tokio::test]
async fn the_command_is_found_on_this_pc_by_its_name() {
    let dir = tempfile::tempdir().expect("temp");
    fs::create_dir_all(dir.path().join("bin")).expect("bin");
    let file = config_file(dir.path());
    let service = AskService::start();
    let missing = open_switch(&service, &file, Some(locations(dir.path())), false);
    assert!(!missing.command_found());
    fs::write(dir.path().join("bin").join("opencode"), "").expect("command");
    let found = open_switch(&service, &file, Some(locations(dir.path())), false);
    assert!(found.command_found());
}
