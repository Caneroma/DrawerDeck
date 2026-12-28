//! A button the person has not allowed yet (`allowed = false`, a deck added from a file) is
//! refused by every way of running it, and it is shown as not allowed.

use deck_host::macros::{MacroError, MacroRegistry, MacroService, MacroSettings};

const ONE_NOT_ALLOWED: &str = r#"
[[macros]]
id = "held"
label = "Held"
command = "/nonexistent/deck-test-program"
allowed = false

[[macros]]
id = "open"
label = "Open"
command = "/nonexistent/deck-test-program"
"#;

fn service(toml: &str) -> MacroService {
    let registry = MacroRegistry::from_toml(toml).expect("valid macros");
    MacroService::new(registry, MacroSettings::default())
}

#[test]
fn missing_allowed_means_allowed_and_false_means_not() {
    let registry = MacroRegistry::from_toml(ONE_NOT_ALLOWED).expect("valid macros");
    assert!(!registry.get("held").expect("held").allowed);
    assert!(registry.get("open").expect("open").allowed);
}

#[test]
fn allowed_true_in_the_file_is_allowed() {
    let text = ONE_NOT_ALLOWED.replace("allowed = false", "allowed = true");
    let registry = MacroRegistry::from_toml(&text).expect("valid macros");
    assert!(registry.get("held").expect("held").allowed);
}

#[test]
fn a_non_boolean_allowed_is_refused() {
    let text = ONE_NOT_ALLOWED.replace("allowed = false", "allowed = \"no\"");
    assert!(MacroRegistry::from_toml(&text).is_err());
}

#[test]
fn only_a_disallowed_button_is_written_with_the_flag() {
    let registry = MacroRegistry::from_toml(ONE_NOT_ALLOWED).expect("valid macros");
    let text = registry.to_toml();
    assert_eq!(text.matches("allowed = false").count(), 1);
    let back = MacroRegistry::from_toml(&text).expect("round trip");
    assert!(!back.get("held").expect("held").allowed);
    assert!(back.get("open").expect("open").allowed);
}

#[test]
fn the_catalog_says_not_allowed_for_that_button_only() {
    let catalog = service(ONE_NOT_ALLOWED).catalog();
    let held = catalog
        .macros
        .iter()
        .find(|m| m.id == "held")
        .expect("held");
    let open = catalog
        .macros
        .iter()
        .find(|m| m.id == "open")
        .expect("open");
    assert!(held.not_allowed);
    assert!(!open.not_allowed);
}

#[test]
fn run_refuses_a_button_not_allowed_and_starts_nothing() {
    let service = service(ONE_NOT_ALLOWED);
    assert!(matches!(
        service.run("held", false),
        Err(MacroError::NotAllowed)
    ));
    assert!(service.catalog().runs.is_empty());
}

#[tokio::test]
async fn run_checked_refuses_a_button_not_allowed() {
    let service = service(ONE_NOT_ALLOWED);
    assert!(matches!(
        service.run_checked("held", false, 0).await,
        Err(MacroError::NotAllowed)
    ));
    assert!(service.catalog().runs.is_empty());
}

#[tokio::test]
async fn an_unstored_try_of_a_button_not_allowed_is_refused() {
    let service = service(ONE_NOT_ALLOWED);
    let mut definition = service.definition("held").expect("held");
    definition.id = "tried".to_string();
    assert!(matches!(
        service.run_unstored(definition.clone(), false),
        Err(MacroError::NotAllowed)
    ));
    assert!(matches!(
        service.try_steps(definition, false).await,
        Err(MacroError::NotAllowed)
    ));
}

#[test]
fn the_check_is_the_definitions_own() {
    let service = service(ONE_NOT_ALLOWED);
    let held = service.definition("held").expect("held");
    assert!(matches!(held.check_allowed(), Err(MacroError::NotAllowed)));
    let open = service.definition("open").expect("open");
    assert!(open.check_allowed().is_ok());
}

const HOLD_AND_INFO: &str = r#"
[[macros]]
id = "held"
label = "Held"
kind = "hotkey"
keys = ["ctrl", "escape"]
hold = true
allowed = false
to = { command = "obs" }

[[macros]]
id = "disk"
label = "Disk"
kind = "info"
allowed = false

[macros.info]
shows = "disk"
"#;

#[tokio::test]
async fn the_service_itself_refuses_a_hold_and_reads_no_info_tile_not_allowed() {
    use deck_host::infos::service::InfoButtons;
    use deck_host::input::HoldTimes;

    let service = service(HOLD_AND_INFO);
    assert!(matches!(
        service.held_keys("held"),
        Err(MacroError::NotAllowed)
    ));
    assert!(matches!(
        service.hold_talk("held", HoldTimes::default()).await,
        Err(MacroError::NotAllowed)
    ));
    assert!(service.infos().is_empty());
    assert!(!deck_host::levels::LevelButtons::allowed(&service, "held"));
}
