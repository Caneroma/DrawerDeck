//! Tests of the Steam link on invented folders in a temporary directory. No real Steam folder
//! is read, no game is started: the address that a press would open is only recorded.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use deck_protocol::Modifier;

use super::*;
use crate::apps::{AppLink, AppName, AppSpec, Does};
use crate::connections::store::ConnectionsStore;
use crate::input::InputError;

/// A `MacroActions` that records the addresses it is asked to open and does nothing else.
#[derive(Default)]
struct Opened(Mutex<Vec<String>>);

impl MacroActions for Opened {
    fn press_chord(&self, _modifiers: &[Modifier], _key: &str) -> Result<(), InputError> {
        Ok(())
    }

    fn open_url_command(&self, url: &str) -> (String, Vec<String>) {
        self.0.lock().unwrap().push(url.to_string());
        ("true".to_string(), Vec::new())
    }
}

const HEX: &str = "0123456789abcdef0123456789abcdef01234567";

fn acf(id: &str, name: &str, flags: u32, to_get: u32, got: u32, last: u64) -> String {
    format!(
        "\"AppState\"\n{{\n\t\"appid\"\t\t\"{id}\"\n\t\"name\"\t\t\"{name}\"\n\t\"StateFlags\"\t\t\"{flags}\"\n\t\"installdir\"\t\t\"{name}\"\n\t\"BytesToDownload\"\t\t\"{to_get}\"\n\t\"BytesDownloaded\"\t\t\"{got}\"\n\t\"LastPlayed\"\t\t\"{last}\"\n}}\n"
    )
}

fn png(width: u32, height: u32) -> Vec<u8> {
    let image = image::RgbImage::from_pixel(width, height, image::Rgb([20, 90, 160]));
    let mut out = Vec::new();
    image::DynamicImage::ImageRgb8(image)
        .write_with_encoder(image::codecs::png::PngEncoder::new(&mut out))
        .unwrap();
    out
}

/// A Steam folder with a library of its own and a second library, all invented.
fn steam_folders(dir: &Path) -> PathBuf {
    let root = dir.join("steam");
    let second = dir.join("second");
    let apps = root.join("steamapps");
    let more = second.join("steamapps");
    std::fs::create_dir_all(&apps).unwrap();
    std::fs::create_dir_all(&more).unwrap();
    std::fs::create_dir_all(root.join("config")).unwrap();
    let write = |path: PathBuf, text: String| std::fs::write(path, text).unwrap();
    write(
        apps.join("appmanifest_100.acf"),
        acf("100", "Moss Keep", 4, 0, 0, 1000),
    );
    write(
        apps.join("appmanifest_200.acf"),
        acf("200", "Harbour Lamp", 0, 0, 0, 2000),
    );
    write(
        apps.join("appmanifest_300.acf"),
        acf("300", "Proton 9.0", 4, 0, 0, 3000),
    );
    write(
        apps.join("appmanifest_400.acf"),
        acf("400", "Field Notes", 4, 1000, 620, 0),
    );
    write(
        more.join("appmanifest_500.acf"),
        acf("500", "Glass Garden", 4, 0, 0, 500),
    );
    write(
        root.join("config").join("libraryfolders.vdf"),
        format!(
            "\"libraryfolders\"\n{{\n\t\"0\" {{ \"path\" \"{}\" }}\n\t\"1\" {{ \"path\" \"{}\" }}\n}}\n",
            root.display(),
            second.display()
        ),
    );
    let cache = root.join("appcache").join("librarycache");
    std::fs::create_dir_all(cache.join("100").join(HEX)).unwrap();
    std::fs::write(
        cache.join("100").join(HEX).join("header.jpg"),
        png(640, 360),
    )
    .unwrap();
    std::fs::write(cache.join("200_header.jpg"), png(460, 215)).unwrap();
    root
}

fn store(dir: &Path, on: bool) -> Arc<ConnectionsStore> {
    let store = ConnectionsStore::load(Some(dir.join("connections.toml")));
    store
        .update(|connections| connections.get_mut(AppName::Steam.connection()).on = on)
        .unwrap();
    Arc::new(store)
}

fn link(dir: &Path, roots: Vec<PathBuf>, playing: Vec<&str>, actions: Arc<Opened>) -> SteamLink {
    let playing: Vec<String> = playing.into_iter().map(str::to_string).collect();
    SteamLink::with(
        store(dir, true),
        roots,
        Arc::new(move || playing.clone()),
        actions,
    )
}

fn spec(target: &str) -> AppSpec {
    AppSpec::new(AppName::Steam, Does::Play, target).unwrap()
}

async fn wait_read(link: &SteamLink) {
    for _ in 0..200 {
        if link.shared.lock().read {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("the games were not read");
}

#[test]
fn a_manifest_says_its_game_state_and_a_tool_is_left_out() {
    let text = acf("100", "Moss Keep", 4, 1000, 620, 1234);
    let game = manifest(&text, None).unwrap();
    assert_eq!(game.name, "Moss Keep");
    assert!(game.installed);
    assert_eq!(game.update, Some((620, 1000)));
    assert_eq!(game.last_played, 1234);
    assert!(is_tool("Proton 9.0"));
    assert!(is_tool("Steamworks Shared"));
    assert!(!is_tool("Moss Keep"));
    assert!(manifest("\"AppState\" { \"appid\" \"x\" }", None).is_none());
}

#[test]
fn a_picture_is_scaled_to_the_header_size() {
    let scaled = scaled_picture(&png(640, 360)).unwrap();
    let decoded = image::load_from_memory(&scaled).unwrap();
    assert_eq!(
        (decoded.width(), decoded.height()),
        (PICTURE_WIDTH, PICTURE_HEIGHT)
    );
    assert!(scaled_picture(b"not a picture").is_none());
}

#[cfg(unix)]
#[test]
fn a_picture_link_out_of_the_steam_folder_is_not_followed() {
    let dir = tempfile::tempdir().unwrap();
    let root = steam_folders(dir.path());
    let outside = dir.path().join("outside.jpg");
    std::fs::write(&outside, png(10, 10)).unwrap();
    let cache = root.join("appcache").join("librarycache");
    std::os::unix::fs::symlink(&outside, cache.join("600_header.jpg")).unwrap();
    assert_eq!(picture_of(&root, "600"), None);
    assert!(picture_of(&root, "200").is_some());
}

#[tokio::test]
async fn the_library_lists_the_games_last_played_first_with_their_pictures() {
    let dir = tempfile::tempdir().unwrap();
    let roots = vec![steam_folders(dir.path())];
    let link = link(dir.path(), roots, vec![], Arc::default());
    let _watching = link.watch();
    wait_read(&link).await;

    let list = link.targets(Does::Play).await.unwrap();
    let names: Vec<&str> = list.iter().map(|t| t.name.as_str()).collect();
    assert_eq!(
        names,
        ["Harbour Lamp", "Moss Keep", "Glass Garden", "Field Notes"]
    );
    assert!(list.iter().all(|t| t.picture.is_none()));
    assert!(link.picture("200").is_some());
    assert!(link.picture("100").is_some());
    assert!(link.picture("999").is_none());
}

#[tokio::test]
async fn a_tile_shows_play_not_installed_an_update_or_playing() {
    let dir = tempfile::tempdir().unwrap();
    let roots = vec![steam_folders(dir.path())];
    let link = link(dir.path(), roots, vec!["100"], Arc::default());
    let _watching = link.watch();
    wait_read(&link).await;

    assert_eq!(link.value(&spec("100")).value, "Playing");
    assert!(link.value(&spec("100")).lit);
    assert_eq!(link.value(&spec("200")).value, "Not installed");
    assert!(link.value(&spec("200")).dimmed, "as drawn: it lies flat");
    let update = link.value(&spec("400"));
    assert_eq!(update.value, "Update, 62%");
    assert!((update.meter.unwrap() - 0.62).abs() < 1e-9);
    let other = link.value(&spec("500"));
    assert_eq!(other.value, "Play");
}

#[tokio::test]
async fn a_press_opens_the_listed_game_and_shows_starting() {
    let dir = tempfile::tempdir().unwrap();
    let roots = vec![steam_folders(dir.path())];
    let opened = Arc::new(Opened::default());
    let link = link(dir.path(), roots, vec![], Arc::clone(&opened));
    let _watching = link.watch();
    wait_read(&link).await;

    assert_eq!(link.run(&spec("100"), None).await, Ok(()));
    assert_eq!(
        opened.0.lock().unwrap().as_slice(),
        ["steam://rungameid/100"]
    );
    assert_eq!(link.value(&spec("100")).value, "Starting");
    assert_eq!(link.run(&spec("200"), None).await, Err(NOT_INSTALLED_GAME));
    assert_eq!(link.run(&spec("400"), None).await, Err(UPDATING));
    assert_eq!(link.run(&spec("999"), None).await, Err(NOT_LISTED));
    assert_eq!(opened.0.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn a_switched_off_connection_shows_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let roots = vec![steam_folders(dir.path())];
    let link = SteamLink::with(
        store(dir.path(), false),
        roots,
        Arc::new(Vec::new),
        Arc::new(Opened::default()),
    );
    let _watching = link.watch();
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert!(link.value(&spec("100")).dimmed);
    assert!(!link.shared.lock().read);
}

#[tokio::test]
async fn no_steam_folder_says_steam_is_not_installed() {
    let dir = tempfile::tempdir().unwrap();
    let link = link(dir.path(), Vec::new(), vec![], Arc::default());
    let _watching = link.watch();
    wait_read(&link).await;
    assert_eq!(link.value(&spec("100")).line, NOT_INSTALLED);
}
