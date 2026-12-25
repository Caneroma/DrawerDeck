//! The ids of the processes that the runs of buttons started, while they go on.

use std::time::Duration;

use super::*;

fn service(buttons: &str) -> MacroService {
    let registry = MacroRegistry::from_toml(buttons).expect("buttons");
    MacroService::new(registry, MacroSettings::default())
}

/// The ids that the runs going now started, for the program `command` with `args`.
fn started(service: &MacroService, command: &str, args: &[&str]) -> Vec<u32> {
    let program = (
        command.to_string(),
        args.iter().map(|arg| arg.to_string()).collect(),
    );
    service
        .inner
        .started_by_runs(std::slice::from_ref(&program))
        .remove(0)
        .1
}

/// Waits until `check` holds, for at most five seconds.
async fn until(check: impl Fn() -> bool) {
    let wait = async {
        while !check() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    };
    tokio::time::timeout(Duration::from_secs(5), wait)
        .await
        .expect("the condition comes true");
}

fn running(service: &MacroService, id: &str) -> bool {
    service
        .inner
        .lock_runs()
        .iter()
        .any(|run| run.macro_id == id && run.state == MacroRunState::Running as i32)
}

const NAP: &str =
    "[[macros]]\nid = \"nap\"\nlabel = \"Nap\"\ncommand = \"sleep\"\nargs = [\"2\"]\n";
const BLIP: &str =
    "[[macros]]\nid = \"blip\"\nlabel = \"Blip\"\ncommand = \"sleep\"\nargs = [\"0\"]\n";
const TWO: &str = "[[macros]]\nid = \"first\"\nlabel = \"First\"\ncommand = \"sleep\"\nargs = [\"2\"]\n\
[[macros]]\nid = \"second\"\nlabel = \"Second\"\ncommand = \"sleep\"\nargs = [\"2\"]\n";

#[cfg(unix)]
#[tokio::test]
async fn a_run_that_is_going_gives_the_id_of_the_process_it_started() {
    let service = service(NAP);
    service.run("nap", false).expect("the run starts");
    until(|| !started(&service, "sleep", &["2"]).is_empty()).await;
    let ids = started(&service, "sleep", &["2"]);
    assert_eq!(ids.len(), 1);
    assert_ne!(ids[0], 0);
}

#[cfg(unix)]
#[tokio::test]
async fn a_run_that_has_ended_gives_no_id() {
    let service = service(BLIP);
    service.run("blip", false).expect("the run starts");
    until(|| !running(&service, "blip")).await;
    assert_eq!(started(&service, "sleep", &["0"]), Vec::<u32>::new());
}

#[cfg(unix)]
#[tokio::test]
async fn two_buttons_for_one_program_give_the_id_of_only_the_one_that_was_pressed() {
    let service = service(TWO);
    service.run("first", false).expect("the run starts");
    until(|| !started(&service, "sleep", &["2"]).is_empty()).await;
    assert_eq!(started(&service, "sleep", &["2"]).len(), 1);

    service.run("second", false).expect("the run starts");
    until(|| started(&service, "sleep", &["2"]).len() == 2).await;
    let ids = started(&service, "sleep", &["2"]);
    assert_ne!(ids[0], ids[1]);
}

/// A button that is not stored runs as a stored one does, and nothing is added to the catalog.
#[cfg(unix)]
#[tokio::test]
async fn a_button_that_is_not_stored_runs_and_is_not_added() {
    let service = MacroService::new(MacroRegistry::empty(), MacroSettings::default());
    let definition = MacroRegistry::from_toml(NAP).expect("nap").macros()[0].clone();
    service
        .run_unstored(definition, false)
        .expect("the try starts");
    until(|| running(&service, "nap")).await;
    assert!(service.definitions().is_empty(), "nothing is stored");
    assert!(
        service.catalog().macros.is_empty(),
        "nothing is published as a button"
    );
}

/// A try is checked as a stored button is checked: a definition with no program is refused.
#[cfg(unix)]
#[tokio::test]
async fn a_button_that_is_not_stored_is_checked_like_a_stored_one() {
    let service = MacroService::new(MacroRegistry::empty(), MacroSettings::default());
    let mut definition = MacroRegistry::from_toml(NAP).expect("nap").macros()[0].clone();
    definition.command = String::new();
    assert!(service.run_unstored(definition, false).is_err());
    assert!(!running(&service, "nap"));
}
