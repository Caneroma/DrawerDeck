//! Lock and Sleep buttons: their kinds in `macros.toml`, what they refuse, and
//! how a press runs the PC's power backend. Only fake backends are used here.

use std::sync::Arc;
use std::time::Duration;

use deck_host::input::InputError;
use deck_host::macros::{
    MacroActions, MacroError, MacroKind, MacroRegistry, MacroService, MacroSettings,
};
use deck_host::power::{
    FakePowerBackend, PowerAction, PowerBackend, PowerError, RefusingPowerBackend,
};
use deck_protocol::{MacroList, MacroRun, MacroRunState, Modifier};
use tokio::sync::watch;

/// Actions whose power requests go to the given backend and whose other
/// side effects are not used by these tests.
struct PowerActions {
    power: Arc<dyn PowerBackend>,
}

impl MacroActions for PowerActions {
    fn press_chord(&self, _modifiers: &[Modifier], _key: &str) -> Result<(), InputError> {
        Err(InputError::Unsupported(
            "not used by these tests".to_string(),
        ))
    }

    fn open_url_command(&self, url: &str) -> (String, Vec<String>) {
        ("true".to_string(), vec![url.to_string()])
    }

    fn power(&self, action: PowerAction) -> Result<(), PowerError> {
        self.power.perform(action)
    }
}

fn registry(toml: &str) -> MacroRegistry {
    MacroRegistry::from_toml(toml).expect("valid macros")
}

fn refused(toml: &str) -> String {
    match MacroRegistry::from_toml(toml) {
        Ok(_) => panic!("the file must be refused"),
        Err(error) => error.to_string(),
    }
}

fn service_with(power: Arc<dyn PowerBackend>, toml: &str) -> MacroService {
    MacroService::with_actions(
        registry(toml),
        MacroSettings::default(),
        Arc::new(PowerActions { power }),
    )
}

async fn wait_terminal(rx: &mut watch::Receiver<MacroList>, run_id: &str) -> MacroRun {
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            {
                let catalog = rx.borrow_and_update().clone();
                if let Some(run) = catalog.runs.iter().find(|run| run.run_id == run_id)
                    && run.state != MacroRunState::Running as i32
                {
                    return run.clone();
                }
            }
            rx.changed().await.expect("watch channel closed");
        }
    })
    .await
    .expect("timed out waiting for macro run")
}

const LOCK: &str = "[[macros]]\nid = \"lock\"\nlabel = \"Lock\"\nkind = \"lock\"\n";
const SLEEP: &str =
    "[[macros]]\nid = \"sleep\"\nlabel = \"Sleep\"\nkind = \"sleep\"\nconfirm = true\n";

#[test]
fn lock_and_sleep_are_kinds_of_their_own_and_are_written_back_as_they_are() {
    let parsed = registry(&format!("{LOCK}\n{SLEEP}"));
    assert_eq!(parsed.macros()[0].kind, MacroKind::Lock);
    assert_eq!(parsed.macros()[1].kind, MacroKind::Sleep);

    let written = parsed.to_toml();
    assert!(written.contains("kind = \"lock\""), "{written}");
    assert!(written.contains("kind = \"sleep\""), "{written}");
    assert_eq!(
        MacroRegistry::from_toml(&written).expect("the written file parses"),
        parsed
    );
}

#[test]
fn restart_and_turn_off_are_refused_in_plain_words() {
    for kind in ["restart", "poweroff", "shutdown"] {
        let message = refused(&format!(
            "[[macros]]\nid = \"x\"\nlabel = \"X\"\nkind = \"{kind}\"\n"
        ));
        assert!(
            message.contains("restart and turn off are not available as buttons"),
            "{kind}: {message}"
        );
    }
}

#[test]
fn lock_and_sleep_take_no_program_device_keys_or_switch() {
    for extra in [
        "command = \"echo\"",
        "device = \"desk\"",
        "keys = [\"ctrl\", \"c\"]",
        "[macros.switch]\non = \"Live\"\n",
    ] {
        let message = refused(&format!("{LOCK}{extra}\n"));
        assert!(
            message.contains("not valid for kind 'lock'"),
            "{extra}: {message}"
        );
    }
}

#[tokio::test]
async fn a_lock_press_runs_the_power_backend_and_ends_succeeded() {
    let fake = Arc::new(FakePowerBackend::new());
    let service = service_with(fake.clone(), LOCK);
    let mut rx = service.subscribe();
    rx.borrow_and_update();

    let ack = service
        .run("lock", false)
        .expect("lock is accepted without an acknowledgement");
    let run = wait_terminal(&mut rx, &ack.run_id).await;
    assert_eq!(run.state, MacroRunState::Succeeded as i32);
    assert_eq!(fake.actions(), vec![PowerAction::Lock]);
}

#[tokio::test]
async fn a_sleep_button_that_asks_first_runs_suspend_only_after_the_acknowledgement() {
    let fake = Arc::new(FakePowerBackend::new());
    let service = service_with(fake.clone(), SLEEP);
    let mut rx = service.subscribe();
    rx.borrow_and_update();

    match service.run("sleep", false) {
        Err(MacroError::ConfirmRequired) => {}
        other => panic!("expected ConfirmRequired, got {other:?}"),
    }
    assert!(
        fake.actions().is_empty(),
        "nothing is done before the answer"
    );

    let ack = service
        .run("sleep", true)
        .expect("acknowledged run accepted");
    let run = wait_terminal(&mut rx, &ack.run_id).await;
    assert_eq!(run.state, MacroRunState::Succeeded as i32);
    assert_eq!(fake.actions(), vec![PowerAction::Suspend]);
}

#[tokio::test]
async fn a_refused_power_action_ends_failed_with_the_plain_words() {
    let fake = Arc::new(FakePowerBackend::failing(PowerError::Failed));
    let service = service_with(fake.clone(), LOCK);
    let mut rx = service.subscribe();
    rx.borrow_and_update();

    let ack = service.run("lock", false).expect("accepted");
    let run = wait_terminal(&mut rx, &ack.run_id).await;
    assert_eq!(run.state, MacroRunState::Failed as i32);
    assert_eq!(run.error, PowerError::Failed.to_string());
    assert_eq!(run.error, "The PC did not accept the power action.");
}

#[tokio::test]
async fn the_development_host_refuses_a_lock_press_and_the_button_fails() {
    let service = service_with(Arc::new(RefusingPowerBackend), LOCK);
    let mut rx = service.subscribe();
    rx.borrow_and_update();

    let ack = service.run("lock", false).expect("accepted");
    let run = wait_terminal(&mut rx, &ack.run_id).await;
    assert_eq!(run.state, MacroRunState::Failed as i32);
    assert_eq!(run.error, "Power controls are off in development mode.");
}
