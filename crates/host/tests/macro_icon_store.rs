//! The `site_icon` catalog field, the icon files kept beside `macros.toml`, and
//! what `MacroService` serves to phones. Everything runs in temp directories.

use std::fs;
use std::path::Path;
use std::sync::Arc;

use deck_host::macros::icons::icon_hash;
use deck_host::macros::{
    MacroError, MacroRegistry, MacroService, MacroSettings, MacroStore, SystemMacroActions,
};

const PNG: &[u8] = &[0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x01, 0x02];
const JPEG: &[u8] = &[0xff, 0xd8, 0xff, 0xe0, 0x00, 0x10];

fn service(dir: &Path, toml: &str) -> MacroService {
    let registry = MacroRegistry::from_toml(toml).expect("valid macros");
    MacroService::with_icon_dir(
        registry,
        MacroSettings::default(),
        Arc::new(SystemMacroActions::without_input(Arc::new(
            deck_host::power::RefusingPowerBackend,
        ))),
        dir.join("macro-icons"),
    )
}

const DOCS: &str = r#"
[[macros]]
id = "open-docs"
label = "Open docs"
kind = "url"
url = "https://example.com/docs"
"#;

#[test]
fn site_icon_is_optional_hex_and_round_trips_through_the_file() {
    let text = format!("{DOCS}\nsite_icon = \"0123456789ABCDEF\"\n");
    let registry = MacroRegistry::from_toml(&text).unwrap();
    assert_eq!(
        registry.get("open-docs").unwrap().site_icon.as_deref(),
        Some("0123456789abcdef")
    );
    let written = registry.to_toml();
    assert!(written.contains("site_icon = \"0123456789abcdef\""));
    assert_eq!(MacroRegistry::from_toml(&written).unwrap(), registry);
    assert_eq!(registry.metadata()[0].icon_hash, "0123456789abcdef");
}

#[test]
fn site_icon_must_be_sixteen_hex_characters_or_empty() {
    for bad in [
        "../../x",
        "0123456789abcde",
        "0123456789abcdefa",
        "0123456789abcdeg",
    ] {
        let text = format!("{DOCS}\nsite_icon = \"{bad}\"\n");
        assert!(MacroRegistry::from_toml(&text).is_err(), "{bad}");
    }
    let not_text = format!("{DOCS}\nsite_icon = 12\n");
    assert!(MacroRegistry::from_toml(&not_text).is_err());

    let empty = format!("{DOCS}\nsite_icon = \"\"\n");
    let registry = MacroRegistry::from_toml(&empty).unwrap();
    assert_eq!(registry.get("open-docs").unwrap().site_icon, None);
    assert_eq!(registry.metadata()[0].icon_hash, "");
}

#[test]
fn metadata_sent_to_phones_carries_the_hash_but_no_command_data() {
    let dir = tempfile::tempdir().unwrap();
    let service = service(dir.path(), DOCS);
    assert_eq!(service.catalog().macros[0].icon_hash, "");
    assert!(service.site_icon("open-docs").is_err());
}

#[test]
fn saving_a_site_icon_writes_the_file_and_publishes_the_hash() {
    let dir = tempfile::tempdir().unwrap();
    let macros_path = dir.path().join("macros.toml");
    let service = service(dir.path(), DOCS);
    let store = MacroStore::new(macros_path.clone(), service.clone());

    store.set_site_icon("open-docs", PNG, "image/png").unwrap();

    let hash = icon_hash(PNG);
    assert_eq!(service.catalog().macros[0].icon_hash, hash);
    let file = fs::read_to_string(&macros_path).unwrap();
    assert!(file.contains(&format!("site_icon = \"{hash}\"")));
    assert!(
        dir.path()
            .join("macro-icons")
            .join(format!("{hash}.bin"))
            .exists()
    );

    let icon = service.site_icon("open-docs").unwrap();
    assert_eq!(icon.mime_type, "image/png");
    assert_eq!(icon.data, PNG);
}

#[test]
fn an_icon_saved_by_one_run_is_served_after_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let macros_path = dir.path().join("macros.toml");
    let first = service(dir.path(), DOCS);
    MacroStore::new(macros_path.clone(), first)
        .set_site_icon("open-docs", JPEG, "image/jpeg")
        .unwrap();

    let text = fs::read_to_string(&macros_path).unwrap();
    let restarted = MacroService::with_icon_dir(
        MacroRegistry::from_toml(&text).unwrap(),
        MacroSettings::default(),
        Arc::new(SystemMacroActions::without_input(Arc::new(
            deck_host::power::RefusingPowerBackend,
        ))),
        dir.path().join("macro-icons"),
    );
    let icon = restarted.site_icon("open-docs").unwrap();
    assert_eq!(icon.mime_type, "image/jpeg");
    assert_eq!(icon.data, JPEG);
}

#[test]
fn the_declared_type_must_match_the_bytes() {
    let dir = tempfile::tempdir().unwrap();
    let store = MacroStore::new(dir.path().join("macros.toml"), service(dir.path(), DOCS));
    assert!(matches!(
        store.set_site_icon("open-docs", PNG, "image/jpeg"),
        Err(MacroError::InvalidConfig(_))
    ));
    assert!(matches!(
        store.set_site_icon("open-docs", b"<svg></svg>", "image/svg+xml"),
        Err(MacroError::InvalidConfig(_))
    ));
    assert!(matches!(
        store.set_site_icon("missing", PNG, "image/png"),
        Err(MacroError::NotFound(_))
    ));
}

#[test]
fn clearing_the_icon_deletes_its_file_only_when_nothing_else_uses_it() {
    let dir = tempfile::tempdir().unwrap();
    let text = format!(
        "{DOCS}\n[[macros]]\nid = \"second\"\nlabel = \"Second\"\nkind = \"url\"\nurl = \"https://example.com/two\"\n"
    );
    let service = service(dir.path(), &text);
    let store = MacroStore::new(dir.path().join("macros.toml"), service.clone());
    let hash = icon_hash(PNG);
    let file = dir.path().join("macro-icons").join(format!("{hash}.bin"));

    store.set_site_icon("open-docs", PNG, "image/png").unwrap();
    store.set_site_icon("second", PNG, "image/png").unwrap();
    store.clear_site_icon("open-docs").unwrap();
    assert!(file.exists(), "still used by the second macro");
    assert!(service.site_icon("open-docs").is_err());

    store.clear_site_icon("second").unwrap();
    assert!(!file.exists());
    assert!(service.site_icon("second").is_err());
}

#[test]
fn removing_a_macro_deletes_its_icon_and_replacing_one_deletes_the_old_file() {
    let dir = tempfile::tempdir().unwrap();
    let service = service(dir.path(), DOCS);
    let store = MacroStore::new(dir.path().join("macros.toml"), service.clone());
    store.set_site_icon("open-docs", PNG, "image/png").unwrap();
    let png_file = dir
        .path()
        .join("macro-icons")
        .join(format!("{}.bin", icon_hash(PNG)));
    assert!(png_file.exists());

    store
        .set_site_icon("open-docs", JPEG, "image/jpeg")
        .unwrap();
    assert!(!png_file.exists());

    store.remove("open-docs").unwrap();
    let jpeg_file = dir
        .path()
        .join("macro-icons")
        .join(format!("{}.bin", icon_hash(JPEG)));
    assert!(!jpeg_file.exists());
}

#[test]
fn startup_sweep_removes_icons_no_macro_refers_to() {
    let dir = tempfile::tempdir().unwrap();
    let icons = dir.path().join("macro-icons");
    fs::create_dir_all(&icons).unwrap();
    let orphan = icons.join("ffffffffffffffff.bin");
    fs::write(&orphan, PNG).unwrap();
    let text = format!("{DOCS}\nsite_icon = \"{}\"\n", icon_hash(PNG));
    let service = service(dir.path(), &text);
    fs::write(icons.join(format!("{}.bin", icon_hash(PNG))), PNG).unwrap();

    service.sweep_icons();

    assert!(!orphan.exists());
    assert!(icons.join(format!("{}.bin", icon_hash(PNG))).exists());
}

#[test]
fn a_missing_icon_file_is_reported_as_not_found() {
    let dir = tempfile::tempdir().unwrap();
    let text = format!("{DOCS}\nsite_icon = \"0123456789abcdef\"\n");
    let service = service(dir.path(), &text);
    assert!(matches!(
        service.site_icon("open-docs"),
        Err(MacroError::NotFound(_))
    ));
    assert!(matches!(
        service.site_icon("no-such-macro"),
        Err(MacroError::NotFound(_))
    ));
}

#[test]
fn icon_writes_are_refused_when_no_icon_directory_is_configured() {
    let dir = tempfile::tempdir().unwrap();
    let registry = MacroRegistry::from_toml(DOCS).unwrap();
    let service = MacroService::new(registry, MacroSettings::default());
    let store = MacroStore::new(dir.path().join("macros.toml"), service);
    assert!(matches!(
        store.set_site_icon("open-docs", PNG, "image/png"),
        Err(MacroError::InvalidConfig(_))
    ));
}
