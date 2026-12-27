//! The macros file the start reads is the file the store writes: an entry the window saves
//! (color and icon on every kind) loads back, a save the start would refuse is not written, and
//! every kind's definition saved through the store loads back equal to what was saved.

use std::path::PathBuf;

use deck_host::macros::{MacroError, MacroRegistry, MacroService, MacroSettings, MacroStore};

const SAVE_FAILED: &str = "couldn't save the macros file";

/// An info tile as the window saves it: it keeps its color and its icon.
const INFO_TILE_AS_SAVED: &str = r##"
[[macros]]
id = "release"
label = "Release"
group = "App Shortcut"
icon = ":git-branch"
color = "#74A8FF"
kind = "info"
place = { at = [3, 2], size = [2, 1] }
info = { shows = "build" }
"##;

fn definition(fields: &str) -> deck_host::macros::MacroDefinition {
    let text = format!("[[macros]]\n{fields}\n");
    MacroRegistry::from_toml(&text)
        .expect("valid test macro")
        .macros()[0]
        .clone()
}

struct Fixture {
    _dir: tempfile::TempDir,
    path: PathBuf,
    service: MacroService,
    store: MacroStore,
}

fn fixture(initial: Option<&str>) -> Fixture {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("macros.toml");
    if let Some(text) = initial {
        std::fs::write(&path, text).expect("write initial file");
    }
    let registry = MacroRegistry::load(&path).expect("initial file loads");
    let service = MacroService::new(registry, MacroSettings::default());
    let store = MacroStore::new(path.clone(), service.clone());
    Fixture {
        _dir: dir,
        path,
        service,
        store,
    }
}

fn bak_of(path: &std::path::Path) -> PathBuf {
    path.with_file_name("macros.toml.bak")
}

#[test]
fn an_info_tile_as_the_window_saves_it_keeps_its_color_and_icon_and_writes_the_same_again() {
    let loaded = MacroRegistry::from_toml(INFO_TILE_AS_SAVED)
        .expect("an info tile as the window saves it loads");
    let entry = loaded.get("release").expect("the entry is there");
    assert_eq!(entry.color, "#74A8FF");
    assert_eq!(entry.icon, ":git-branch");
    let written = loaded.to_toml();
    let again = MacroRegistry::from_toml(&written).expect("what is written loads");
    assert_eq!(again, loaded);
    assert_eq!(
        again.to_toml(),
        written,
        "writing it again gives the same text"
    );
}

#[test]
fn a_save_the_start_would_refuse_is_not_written_and_the_files_stay_as_they_were() {
    let fx = fixture(Some(
        "[[macros]]\nid = \"alpha\"\nlabel = \"Alpha\"\ncommand = \"sh\"\n",
    ));
    // The first save makes the backup; the files are compared after it.
    fx.store
        .upsert(definition(
            "id = \"beta\"\nlabel = \"Beta\"\ncommand = \"sh\"",
        ))
        .expect("a valid save");
    let file_before = std::fs::read(&fx.path).expect("file");
    let backup_before = std::fs::read(bak_of(&fx.path)).expect("backup");
    let listed_before = fx.store.list().len();

    // Accepted by the store's own check, but the start refuses its field for the kind.
    let mut info = definition(
        "id = \"days\"\nlabel = \"Days\"\nkind = \"info\"\n[macros.info]\nshows = \"build\"",
    );
    info.timeout_secs = 5;
    assert!(
        MacroRegistry::from_definitions(vec![info.clone()]).is_ok(),
        "the store's own check accepts it"
    );
    let error = fx.store.upsert(info).expect_err("the save is refused");
    assert!(
        matches!(&error, MacroError::InvalidConfig(text) if text == SAVE_FAILED),
        "the usual save error, nothing of the content: {error:?}"
    );
    assert_eq!(std::fs::read(&fx.path).expect("file"), file_before);
    assert_eq!(
        std::fs::read(bak_of(&fx.path)).expect("backup"),
        backup_before
    );
    assert_eq!(
        fx.store.list().len(),
        listed_before,
        "nothing changed in memory"
    );
    assert!(fx.service.definition("days").is_none());
}

const KINDS: [&str; 16] = [
    "command", "hotkey", "url", "script", "mic", "sound", "lock", "sleep", "level", "few", "music",
    "limits", "talk", "info", "steps", "timer",
];

/// A valid body of each kind, as the example file writes it.
fn body(kind: &str) -> &'static str {
    match kind {
        "command" => "command = \"sh\"\nargs = [\"-c\", \"printf k\"]",
        "hotkey" => "keys = [\"ctrl\", \"c\"]",
        "url" => "url = \"https://example.com/docs\"",
        "script" => "interpreter = \"sh\"\nscript = \"echo hi\"",
        "level" => "[macros.level]\nof = \"pc\"\nhow = \"wheel\"",
        "few" => {
            "[macros.few]\noutputs = [\n{ name = \"a.speakers\", label = \"Speakers\", icon = \":speaker-high\" },\n{ name = \"b.headset\", label = \"Headset\" },\n]"
        }
        "limits" => "limits = \"claude\"",
        "steps" => "if_a_step_fails = \"go_on\"\n[[macros.step]]\nkind = \"wait\"\nseconds = 2",
        "info" => "[macros.info]\nshows = \"build\"",
        _ => "",
    }
}

/// The tile size the kind takes; a button is 1 by 1.
fn size(kind: &str) -> [u32; 2] {
    match kind {
        "music" => [4, 2],
        "limits" | "info" => [2, 1],
        _ => [1, 1],
    }
}

/// Only what a tile cannot do leaves out the question before a press.
fn takes_confirm(kind: &str) -> bool {
    !matches!(
        kind,
        "level" | "few" | "music" | "limits" | "talk" | "timer" | "info"
    )
}

#[test]
fn every_kind_saved_through_the_store_loads_back_equal() {
    for kind in KINDS {
        let mut fields = format!(
            "id = \"k-{kind}\"\nlabel = \"Label {kind}\"\ndescription = \"Says {kind}\"\ngroup = \"Group\"\nicon = \":git-branch\"\ncolor = \"#74A8FF\"\nkind = \"{kind}\"\nplace = {{ at = [1, 1], size = [{}, {}] }}\n",
            size(kind)[0],
            size(kind)[1]
        );
        if takes_confirm(kind) {
            fields.push_str("confirm = true\n");
        }
        fields.push_str(body(kind));
        let saved = definition(&fields);
        let fx = fixture(None);
        fx.store
            .upsert(saved.clone())
            .unwrap_or_else(|error| panic!("kind '{kind}' is saved: {error:?}"));
        let loaded = MacroRegistry::load(&fx.path)
            .unwrap_or_else(|error| panic!("kind '{kind}' loads back: {error:?}"));
        assert_eq!(
            loaded.get(&saved.id),
            Some(&saved),
            "kind '{kind}' loads back equal to what was saved"
        );
    }
}
