use std::time::Duration;

use deck_host::layout::{LayoutError, LayoutStore, default_layout};
use deck_protocol::{HostConfig, PageConfig};

const DEFAULT_ORDER: [&str; 6] = ["usage", "system", "macros", "media", "keyboard", "touchpad"];

fn page(id: &str, enabled: bool) -> PageConfig {
    PageConfig {
        id: id.to_string(),
        enabled,
    }
}

fn ids(config: &HostConfig) -> Vec<&str> {
    config.pages.iter().map(|page| page.id.as_str()).collect()
}

fn enabled(config: &HostConfig, id: &str) -> bool {
    config
        .pages
        .iter()
        .find(|page| page.id == id)
        .unwrap_or_else(|| panic!("page {id} missing"))
        .enabled
}

fn store_in(dir: &tempfile::TempDir) -> LayoutStore {
    LayoutStore::load(dir.path().join("layout.toml"))
}

#[test]
fn default_layout_has_every_page_enabled_in_order() {
    let dir = tempfile::tempdir().expect("temp dir");
    let store = store_in(&dir);
    let config = store.current();
    assert_eq!(ids(&config), DEFAULT_ORDER);
    assert!(config.pages.iter().all(|page| page.enabled));
    assert_eq!(config.revision, 1);
    assert_eq!(config, default_layout());
}

#[test]
fn set_pages_keeps_listed_order_drops_unknown_and_appends_missing() {
    let dir = tempfile::tempdir().expect("temp dir");
    let store = store_in(&dir);
    let config = store
        .set_pages(vec![
            page("media", false),
            page("not-a-page", true),
            page("usage", true),
        ])
        .expect("valid layout");
    assert_eq!(
        ids(&config),
        ["media", "usage", "system", "macros", "keyboard", "touchpad"]
    );
    assert!(!enabled(&config, "media"));
    assert!(enabled(&config, "usage"));
    assert!(enabled(&config, "system"), "appended pages are enabled");
    assert_eq!(store.current(), config);
}

#[test]
fn empty_page_list_restores_every_page_in_default_order() {
    let dir = tempfile::tempdir().expect("temp dir");
    let store = store_in(&dir);
    store
        .set_pages(vec![page("touchpad", false)])
        .expect("valid layout");
    let config = store.set_pages(Vec::new()).expect("empty list is valid");
    assert_eq!(ids(&config), DEFAULT_ORDER);
    assert!(config.pages.iter().all(|page| page.enabled));
}

#[test]
fn duplicate_page_ids_are_rejected_and_nothing_changes() {
    let dir = tempfile::tempdir().expect("temp dir");
    let store = store_in(&dir);
    let before = store.current();
    let result = store.set_pages(vec![page("usage", true), page("usage", false)]);
    assert!(matches!(result, Err(LayoutError::Invalid(_))), "{result:?}");
    assert_eq!(store.current(), before);
}

#[test]
fn at_least_one_page_must_stay_enabled() {
    let dir = tempfile::tempdir().expect("temp dir");
    let store = store_in(&dir);
    let before = store.current();
    let result = store.set_pages(DEFAULT_ORDER.iter().map(|id| page(id, false)).collect());
    assert!(matches!(result, Err(LayoutError::Invalid(_))), "{result:?}");
    assert_eq!(store.current(), before);
}

#[test]
fn revision_goes_up_on_each_saved_change_only() {
    let dir = tempfile::tempdir().expect("temp dir");
    let store = store_in(&dir);
    assert_eq!(
        store
            .set_pages(vec![page("media", false)])
            .unwrap()
            .revision,
        2
    );
    assert_eq!(
        store.set_pages(vec![page("media", true)]).unwrap().revision,
        3
    );
    assert!(
        store
            .set_pages(vec![page("usage", false), page("usage", true)])
            .is_err()
    );
    assert_eq!(store.current().revision, 3);
}

#[test]
fn saved_layout_survives_a_restart() {
    let dir = tempfile::tempdir().expect("temp dir");
    let saved = store_in(&dir)
        .set_pages(vec![page("keyboard", false), page("macros", true)])
        .expect("valid layout");
    let reloaded = store_in(&dir);
    assert_eq!(reloaded.current(), saved);
}

#[test]
fn broken_file_is_ignored_with_the_default_layout() {
    let dir = tempfile::tempdir().expect("temp dir");
    std::fs::write(dir.path().join("layout.toml"), "pages = [ this is not toml").expect("write");
    assert_eq!(store_in(&dir).current(), default_layout());

    let all_off: String = DEFAULT_ORDER
        .iter()
        .map(|id| format!("[[pages]]\nid = \"{id}\"\nenabled = false\n"))
        .collect();
    std::fs::write(
        dir.path().join("layout.toml"),
        format!("revision = 4\n{all_off}"),
    )
    .expect("write");
    assert_eq!(
        store_in(&dir).current(),
        default_layout(),
        "a file with no enabled page is ignored"
    );
}

#[test]
fn file_entries_are_normalised_on_load() {
    let dir = tempfile::tempdir().expect("temp dir");
    std::fs::write(
        dir.path().join("layout.toml"),
        "revision = 4\n[[pages]]\nid = \"bogus\"\nenabled = true\n[[pages]]\nid = \"touchpad\"\nenabled = false\n",
    )
    .expect("write");
    let config = store_in(&dir).current();
    assert_eq!(
        ids(&config),
        ["touchpad", "usage", "system", "macros", "media", "keyboard"]
    );
    assert!(!enabled(&config, "touchpad"));
    assert_eq!(config.revision, 4);
}

#[cfg(unix)]
#[test]
fn layout_file_is_owner_only() {
    use std::os::unix::fs::PermissionsExt;

    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("layout.toml");
    LayoutStore::load(path.clone())
        .set_pages(vec![page("media", false)])
        .expect("valid layout");
    let mode = std::fs::metadata(&path)
        .expect("metadata")
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o600);
}

#[tokio::test]
async fn subscribers_see_each_saved_change() {
    let dir = tempfile::tempdir().expect("temp dir");
    let store = store_in(&dir);
    let mut rx = store.subscribe();
    assert_eq!(rx.borrow_and_update().revision, 1);

    store
        .set_pages(vec![page("system", false)])
        .expect("valid layout");
    tokio::time::timeout(Duration::from_secs(5), rx.changed())
        .await
        .expect("change published")
        .expect("channel open");
    let seen = rx.borrow_and_update().clone();
    assert_eq!(seen.revision, 2);
    assert!(!enabled(&seen, "system"));
}

#[test]
fn a_program_belongs_to_one_deck_and_choosing_it_again_moves_it() {
    let dir = tempfile::tempdir().expect("temp dir");
    let store = store_in(&dir);
    assert_eq!(store.set_follow("obs", "OBS Studio"), Ok(None));
    assert_eq!(store.set_follow("obs", "OBS Studio"), Ok(None));
    assert_eq!(
        store.set_follow("music", "OBS Studio"),
        Ok(Some("obs".to_string()))
    );
    let follows = store.follows();
    assert_eq!(follows.len(), 1);
    assert_eq!(follows[0].deck, "music");
    assert_eq!(follows[0].program, "OBS Studio");
}

#[test]
fn follows_survive_a_restart_and_a_page_change_keeps_them() {
    let dir = tempfile::tempdir().expect("temp dir");
    let store = store_in(&dir);
    store.set_follow("obs", "obs").expect("saved");
    store
        .set_pages(vec![page("usage", true)])
        .expect("pages saved");
    let again = store_in(&dir);
    assert_eq!(again.follows().len(), 1);
    assert_eq!(again.follows()[0].deck, "obs");
}

#[test]
fn a_follow_with_control_characters_or_no_name_is_refused_and_nothing_changes() {
    let dir = tempfile::tempdir().expect("temp dir");
    let store = store_in(&dir);
    assert!(store.set_follow("", "obs").is_err());
    assert!(store.set_follow("obs", "").is_err());
    assert!(store.set_follow("obs", "OBS\u{7}").is_err());
    assert!(store.follows().is_empty());
}

#[test]
fn removing_a_follow_takes_it_out() {
    let dir = tempfile::tempdir().expect("temp dir");
    let store = store_in(&dir);
    store.set_follow("obs", "obs").expect("saved");
    store.remove_follow("obs", "obs").expect("removed");
    assert!(store_in(&dir).follows().is_empty());
}
