use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use deck_host::macros::{MacroError, MacroRegistry, MacroService, MacroSettings};
use deck_protocol::{MacroList, MacroRun, MacroRunState};
use prost::Message as _;
use tokio::sync::watch;

const VALID_TOML: &str = r##"
[[macros]]
id = "open_terminal"
label = "  Open Terminal  "
description = "Open Windows Terminal"
group = "Daily"
icon = ">_"
color = "#5EEAD4"
confirm = false
command = "wt.exe"
args = ["-d", "."]
cwd = 'C:\Users\me'
timeout_secs = 30
env = { SECRET_TOKEN = "super-secret-env-value" }

[[macros]]
id = "second-macro_2"
label = "Second"
command = "echo"
"##;

fn invalid_message(toml: &str) -> String {
    match MacroRegistry::from_toml(toml) {
        Err(MacroError::InvalidConfig(message)) => message,
        other => panic!("expected InvalidConfig, got {other:?}"),
    }
}

fn single_macro(extra: &str) -> String {
    format!("[[macros]]\nid = \"demo\"\nlabel = \"Demo\"\ncommand = \"echo\"\n{extra}\n")
}

#[test]
fn registry_parses_valid_macros_and_applies_defaults() {
    let registry = MacroRegistry::from_toml(VALID_TOML).expect("valid macros file");
    assert_eq!(registry.macros().len(), 2);

    let first = registry.get("open_terminal").expect("first macro");
    assert_eq!(first.id, "open_terminal");
    assert_eq!(first.label, "Open Terminal");
    assert_eq!(first.description, "Open Windows Terminal");
    assert_eq!(first.group, "Daily");
    assert_eq!(first.icon, ">_");
    assert_eq!(first.color, "#5EEAD4");
    assert!(!first.confirm);
    assert_eq!(first.command, "wt.exe");
    assert_eq!(first.args, vec!["-d", "."]);
    assert_eq!(first.cwd.as_deref(), Some(r"C:\Users\me"));
    assert_eq!(first.timeout_secs, 30);
    assert_eq!(
        first.env,
        BTreeMap::from([(
            "SECRET_TOKEN".to_string(),
            "super-secret-env-value".to_string()
        )])
    );

    let second = registry.get("second-macro_2").expect("second macro");
    assert_eq!(second.label, "Second");
    assert_eq!(second.description, "");
    assert_eq!(second.group, "");
    assert_eq!(second.icon, "");
    assert_eq!(second.color, "#5EEAD4");
    assert!(!second.confirm);
    assert_eq!(second.command, "echo");
    assert!(second.args.is_empty());
    assert_eq!(second.cwd, None);
    assert_eq!(second.timeout_secs, 30);
    assert!(second.env.is_empty());
    assert!(registry.get("missing").is_none());

    assert!(registry.macros()[1].label == "Second");
}

#[test]
fn registry_empty_and_missing_file() {
    let empty = MacroRegistry::empty();
    assert!(empty.macros().is_empty());

    let dir = tempfile::tempdir().expect("temp dir");
    let missing = dir.path().join("does-not-exist.toml");
    let loaded = MacroRegistry::load(&missing).expect("missing file is empty");
    assert!(loaded.macros().is_empty());

    let path = dir.path().join("macros.toml");
    std::fs::write(&path, VALID_TOML).expect("write macros");
    let loaded = MacroRegistry::load(&path).expect("valid file loads");
    assert_eq!(loaded.macros().len(), 2);
}

#[test]
fn registry_rejects_duplicate_ids_with_index() {
    let message = invalid_message(
        r#"
[[macros]]
id = "dup"
label = "One"
command = "true"

[[macros]]
id = "dup"
label = "Two"
command = "true"
"#,
    );
    assert!(message.contains("dup"), "message: {message}");
    assert!(message.contains("[1]"), "message: {message}");
}

#[test]
fn registry_rejects_bad_ids() {
    let long_id = "a".repeat(65);
    for bad in ["Bad", "has space", "bad.dot", "bad/slash", long_id.as_str()] {
        let toml = format!("[[macros]]\nid = \"{bad}\"\nlabel = \"Demo\"\ncommand = \"echo\"\n");
        let message = invalid_message(&toml);
        assert!(message.contains("[0]"), "message: {message}");
        assert!(message.contains(bad), "message: {message}");
    }

    let missing = invalid_message("[[macros]]\nlabel = \"Demo\"\ncommand = \"echo\"\n");
    assert!(missing.contains("[0]"), "message: {missing}");

    let valid = MacroRegistry::from_toml(
        "[[macros]]\nid = \"a-b_c9\"\nlabel = \"Demo\"\ncommand = \"echo\"\n",
    )
    .expect("allowed id characters");
    assert_eq!(valid.macros()[0].id, "a-b_c9");

    let max_len = "a".repeat(64);
    let valid = MacroRegistry::from_toml(&format!(
        "[[macros]]\nid = \"{max_len}\"\nlabel = \"Demo\"\ncommand = \"echo\"\n"
    ))
    .expect("64-char id allowed");
    assert_eq!(valid.macros()[0].id, max_len);
}

#[test]
fn registry_rejects_empty_and_oversized_labels() {
    for label in ["", "   "] {
        let toml = format!("[[macros]]\nid = \"demo\"\nlabel = \"{label}\"\ncommand = \"echo\"\n");
        let message = invalid_message(&toml);
        assert!(message.contains("[0]"), "message: {message}");
        assert!(message.contains("demo"), "message: {message}");
    }

    let message = invalid_message("[[macros]]\nid = \"demo\"\ncommand = \"echo\"\n");
    assert!(message.contains("[0]"), "message: {message}");
    assert!(message.contains("demo"), "message: {message}");

    let too_long = "x".repeat(49);
    let message = invalid_message(
        "[[macros]]\nid = \"demo\"\nlabel = \"{{label}}\"\ncommand = \"echo\"\n"
            .replace("{{label}}", &too_long)
            .as_str(),
    );
    assert!(message.contains("[0]"), "message: {message}");
    assert!(message.contains("demo"), "message: {message}");

    let max = "x".repeat(48);
    let toml = format!("[[macros]]\nid = \"demo\"\nlabel = \"{max}\"\ncommand = \"echo\"\n");
    let valid = MacroRegistry::from_toml(&toml).expect("48-char label allowed");
    assert_eq!(valid.macros()[0].label.chars().count(), 48);
}

#[test]
fn registry_rejects_bad_colors() {
    for color in ["red", "#12345", "#1234567", "#12345G", "5EEAD4"] {
        let message = invalid_message(&single_macro(&format!("color = \"{color}\"")));
        assert!(message.contains("[0]"), "message: {message}");
        assert!(message.contains("demo"), "message: {message}");
    }

    let valid = single_macro("color = \"#aBcDeF\"");
    assert!(MacroRegistry::from_toml(&valid).is_ok());
}

#[test]
fn registry_rejects_out_of_range_timeouts() {
    for timeout in [0u64, 3601] {
        let message = invalid_message(&single_macro(&format!("timeout_secs = {timeout}")));
        assert!(message.contains("[0]"), "message: {message}");
        assert!(message.contains("demo"), "message: {message}");
    }

    assert!(MacroRegistry::from_toml(&single_macro("timeout_secs = 1")).is_ok());
    assert!(MacroRegistry::from_toml(&single_macro("timeout_secs = 3600")).is_ok());
}

#[test]
fn registry_rejects_missing_or_empty_command_without_leaking_env() {
    let secret = "do-not-leak-this-env-value";

    let missing =
        format!("[[macros]]\nid = \"demo\"\nlabel = \"Demo\"\nenv = {{ TOKEN = \"{secret}\" }}\n");
    let message = invalid_message(&missing);
    assert!(message.contains("[0]"), "message: {message}");
    assert!(message.contains("demo"), "message: {message}");
    assert!(message.contains("command"), "message: {message}");
    assert!(!message.contains(secret), "message leaked env: {message}");

    for command in ["", "   "] {
        let toml = format!(
            "[[macros]]\nid = \"demo\"\nlabel = \"Demo\"\ncommand = \"{command}\"\nenv = {{ TOKEN = \"{secret}\" }}\n"
        );
        let message = invalid_message(&toml);
        assert!(message.contains("[0]"), "message: {message}");
        assert!(!message.contains(secret), "message leaked env: {message}");
    }
}

#[test]
fn registry_type_errors_name_macro_without_echoing_scalar_values() {
    let numeric = "[[macros]]\nid = \"demo\"\nlabel = \"Demo\"\ncommand = \"echo\"\nenv = { TOKEN = 12345 }\n";
    let message = invalid_message(numeric);
    assert!(message.contains("[0]"), "message: {message}");
    assert!(message.contains("demo"), "message: {message}");
    assert!(message.contains("env"), "message: {message}");
    assert!(!message.contains("12345"), "message leaked env: {message}");

    let sentinel = "SENTINEL-9f3a7c";
    let cases = [
        (format!("timeout_secs = \"{sentinel}\""), "timeout_secs"),
        (format!("confirm = \"{sentinel}\""), "confirm"),
        (format!("args = [[\"{sentinel}\"]]"), "args"),
        ("cwd = 987654321".to_string(), "cwd"),
        (format!("env = \"{sentinel}\""), "env"),
        (format!("env = {{ TOKEN = [\"{sentinel}\"] }}"), "env"),
        (format!("description = [\"{sentinel}\"]"), "description"),
    ];
    for (field, field_name) in cases {
        let toml =
            format!("[[macros]]\nid = \"demo\"\nlabel = \"Demo\"\ncommand = \"echo\"\n{field}\n");
        let message = invalid_message(&toml);
        assert!(message.contains("[0]"), "message: {message}");
        assert!(message.contains("demo"), "message: {message}");
        assert!(message.contains(field_name), "message: {message}");
        assert!(
            !message.contains(sentinel),
            "message leaked value: {message}"
        );
        assert!(
            !message.contains("987654321"),
            "message leaked value: {message}"
        );
    }

    let malformed = format!(
        "[[macros]]\nid = \"demo\"\nlabel = \"Demo\"\ncommand = \"echo\"\nenv = {{ TOKEN = {sentinel} }}\n"
    );
    let message = invalid_message(&malformed);
    assert!(
        !message.contains(sentinel),
        "message leaked value: {message}"
    );
    assert!(!message.is_empty());
}

#[test]
fn registry_rejects_invalid_toml_and_invalid_loaded_file() {
    let message = invalid_message("[[macros]]\nid = ");
    assert!(!message.is_empty());

    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("bad.toml");
    std::fs::write(&path, "not = [valid").expect("write bad file");
    match MacroRegistry::load(&path) {
        Err(MacroError::InvalidConfig(message)) => assert!(!message.is_empty()),
        other => panic!("expected InvalidConfig, got {other:?}"),
    }
}

#[test]
fn registry_metadata_omits_command_data() {
    let registry = MacroRegistry::from_toml(VALID_TOML).expect("valid macros file");
    let metadata = registry.metadata();
    assert_eq!(metadata.len(), 2);
    assert_eq!(metadata[0].id, "open_terminal");
    assert_eq!(metadata[0].label, "Open Terminal");
    assert_eq!(metadata[0].description, "Open Windows Terminal");
    assert_eq!(metadata[0].group, "Daily");
    assert_eq!(metadata[0].icon, ">_");
    assert_eq!(metadata[0].color, "#5EEAD4");
    assert!(!metadata[0].confirm);

    let rendered = format!("{metadata:?}");
    for secret in [
        "wt.exe",
        "SECRET_TOKEN",
        "super-secret-env-value",
        r"C:\Users\me",
    ] {
        assert!(
            !rendered.contains(secret),
            "metadata leaked {secret}: {rendered}"
        );
    }
}

#[test]
fn macro_settings_defaults() {
    let settings = MacroSettings::default();
    assert_eq!(settings.max_concurrent, 4);
    assert_eq!(settings.max_recent_runs, 20);
    assert_eq!(settings.output_tail_bytes, 8192);
}

fn service_with(toml: &str, settings: MacroSettings) -> MacroService {
    let registry = MacroRegistry::from_toml(toml).expect("valid macros");
    MacroService::new(registry, settings)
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

#[test]
fn service_catalog_metadata_excludes_command_data() {
    let service = service_with(VALID_TOML, MacroSettings::default());
    let catalog = service.catalog();
    assert_eq!(catalog.macros.len(), 2);
    assert!(catalog.runs.is_empty());
    assert_eq!(catalog.macros[0].id, "open_terminal");
    assert_eq!(catalog.macros[0].label, "Open Terminal");
    assert_eq!(catalog.macros[0].description, "Open Windows Terminal");
    assert_eq!(catalog.macros[0].group, "Daily");
    assert_eq!(catalog.macros[0].icon, ">_");
    assert_eq!(catalog.macros[0].color, "#5EEAD4");
    assert!(!catalog.macros[0].confirm);

    let encoded = catalog.encode_to_vec();
    for secret in [
        "wt.exe",
        "SECRET_TOKEN",
        "super-secret-env-value",
        r"C:\Users\me",
    ] {
        assert!(
            !encoded
                .windows(secret.len())
                .any(|window| window == secret.as_bytes()),
            "encoded catalog leaked {secret}"
        );
        assert!(
            !format!("{catalog:?}").contains(secret),
            "debug catalog leaked {secret}"
        );
    }
}

#[test]
fn run_unknown_macro_returns_not_found() {
    let service = service_with("", MacroSettings::default());
    match service.run("missing", true) {
        Err(MacroError::NotFound(id)) => assert_eq!(id, "missing"),
        other => panic!("expected NotFound, got {other:?}"),
    }
    assert!(service.catalog().runs.is_empty());
}

#[cfg(unix)]
#[tokio::test]
async fn runs_successful_macro_and_updates_catalog() {
    let service = service_with(
        r#"
[[macros]]
id = "hello"
label = "Hello"
command = "sh"
args = ["-c", "printf hello"]
"#,
        MacroSettings::default(),
    );
    let mut rx = service.subscribe();
    assert!(rx.borrow_and_update().runs.is_empty());

    let ack = service.run("hello", false).expect("run accepted");
    let running = service.catalog();
    assert_eq!(running.runs.len(), 1);
    let run = &running.runs[0];
    assert_eq!(run.run_id, ack.run_id);
    assert_eq!(run.macro_id, "hello");
    assert_eq!(run.macro_label, "Hello");
    assert_eq!(run.state, MacroRunState::Running as i32);
    assert_eq!(run.exit_code, None);
    assert!(run.started_at_ms > 0);
    assert_eq!(run.finished_at_ms, 0);
    assert!(run.error.is_empty());

    rx.changed().await.expect("running update");
    let seen_running = rx.borrow_and_update().clone();
    assert_eq!(seen_running.runs[0].state, MacroRunState::Running as i32);

    rx.changed().await.expect("terminal update");
    let finished = rx.borrow_and_update().clone();
    let run = &finished.runs[0];
    assert_eq!(run.state, MacroRunState::Succeeded as i32);
    assert_eq!(run.exit_code, Some(0));
    assert!(
        run.output_tail.contains("hello"),
        "tail: {}",
        run.output_tail
    );
    assert!(run.error.is_empty());
    assert!(run.finished_at_ms >= run.started_at_ms);
    assert!(run.finished_at_ms > 0);
    assert_eq!(
        service.catalog().runs[0].state,
        MacroRunState::Succeeded as i32
    );
    assert!(!rx.has_changed().unwrap());
}

#[cfg(unix)]
#[tokio::test]
async fn runs_failing_macro_with_exit_code_and_stderr_tail() {
    let service = service_with(
        r#"
[[macros]]
id = "fails"
label = "Fails"
command = "sh"
args = ['-c', 'printf oops >&2; exit 2']
"#,
        MacroSettings::default(),
    );
    let mut rx = service.subscribe();
    rx.borrow_and_update();
    let ack = service.run("fails", false).expect("run accepted");
    let run = wait_terminal(&mut rx, &ack.run_id).await;
    assert_eq!(run.state, MacroRunState::Failed as i32);
    assert_eq!(run.exit_code, Some(2));
    assert!(
        run.output_tail.contains("oops"),
        "tail: {}",
        run.output_tail
    );
    assert!(!run.error.is_empty());
    assert!(run.finished_at_ms >= run.started_at_ms);
}

#[cfg(unix)]
#[tokio::test]
async fn nonexistent_command_fails_without_exit_code() {
    let service = service_with(
        r#"
[[macros]]
id = "missing"
label = "Missing"
command = "/definitely/not/a/real/deck-macro-command-xyz"
"#,
        MacroSettings::default(),
    );
    let mut rx = service.subscribe();
    rx.borrow_and_update();
    let ack = service.run("missing", false).expect("run accepted");
    let run = wait_terminal(&mut rx, &ack.run_id).await;
    assert_eq!(run.state, MacroRunState::Failed as i32);
    assert_eq!(run.exit_code, None);
    assert!(!run.error.is_empty());
    assert!(run.output_tail.is_empty());
    assert!(run.finished_at_ms >= run.started_at_ms);
    assert!(run.finished_at_ms > 0);
}

#[cfg(unix)]
#[tokio::test]
async fn confirm_required_macro_requires_acknowledgement() {
    let service = service_with(
        r#"
[[macros]]
id = "guarded"
label = "Guarded"
confirm = true
command = "sh"
args = ["-c", "printf ok"]
"#,
        MacroSettings::default(),
    );
    let mut rx = service.subscribe();
    rx.borrow_and_update();

    match service.run("guarded", false) {
        Err(MacroError::ConfirmRequired) => {}
        other => panic!("expected ConfirmRequired, got {other:?}"),
    }
    assert!(service.catalog().runs.is_empty());
    assert!(!rx.has_changed().unwrap());

    let ack = service
        .run("guarded", true)
        .expect("confirmed run accepted");
    assert_eq!(service.catalog().runs.len(), 1);
    let run = wait_terminal(&mut rx, &ack.run_id).await;
    assert_eq!(run.state, MacroRunState::Succeeded as i32);
}

#[cfg(unix)]
#[tokio::test]
async fn rejects_second_run_of_same_macro_while_running() {
    let service = service_with(
        r#"
[[macros]]
id = "sleeper"
label = "Sleeper"
command = "sh"
args = ["-c", "sleep 1"]
timeout_secs = 5
"#,
        MacroSettings::default(),
    );
    let mut rx = service.subscribe();
    rx.borrow_and_update();

    let first = service.run("sleeper", false).expect("first run accepted");
    match service.run("sleeper", false) {
        Err(MacroError::Busy) => {}
        other => panic!("expected Busy, got {other:?}"),
    }
    let catalog = service.catalog();
    assert_eq!(catalog.runs.len(), 1);
    assert_eq!(catalog.runs[0].run_id, first.run_id);
    assert_eq!(catalog.runs[0].state, MacroRunState::Running as i32);

    let run = wait_terminal(&mut rx, &first.run_id).await;
    assert_eq!(run.state, MacroRunState::Succeeded as i32);
}

#[cfg(unix)]
#[tokio::test]
async fn rejects_run_above_max_concurrent() {
    let service = service_with(
        r#"
[[macros]]
id = "one"
label = "One"
command = "sh"
args = ["-c", "sleep 0.5"]

[[macros]]
id = "two"
label = "Two"
command = "sh"
args = ["-c", "printf second"]
"#,
        MacroSettings {
            max_concurrent: 1,
            ..MacroSettings::default()
        },
    );
    let mut rx = service.subscribe();
    rx.borrow_and_update();

    let first = service.run("one", false).expect("first run accepted");
    match service.run("two", false) {
        Err(MacroError::Busy) => {}
        other => panic!("expected Busy, got {other:?}"),
    }
    let catalog = service.catalog();
    assert_eq!(catalog.runs.len(), 1);
    assert_eq!(catalog.runs[0].macro_id, "one");

    let run = wait_terminal(&mut rx, &first.run_id).await;
    assert_eq!(run.state, MacroRunState::Succeeded as i32);
}

#[cfg(unix)]
#[tokio::test]
async fn timeout_kills_process_tree_and_marks_timed_out() {
    let service = service_with(
        r#"
[[macros]]
id = "slow"
label = "Slow"
command = "sh"
args = ['-c', 'sleep 5 & wait']
timeout_secs = 1
"#,
        MacroSettings::default(),
    );
    let mut rx = service.subscribe();
    rx.borrow_and_update();

    let started = Instant::now();
    let ack = service.run("slow", false).expect("run accepted");
    let run = wait_terminal(&mut rx, &ack.run_id).await;
    let elapsed = started.elapsed();

    assert_eq!(run.state, MacroRunState::TimedOut as i32);
    assert_eq!(run.exit_code, None);
    assert!(run.finished_at_ms > 0);
    assert!(run.finished_at_ms >= run.started_at_ms);
    assert!(!run.error.is_empty());
    assert!(elapsed < Duration::from_secs(3), "timeout took {elapsed:?}");
}

#[cfg(unix)]
#[tokio::test]
async fn output_tail_is_bounded_and_keeps_ending_marker() {
    let service = service_with(
        r#"
[[macros]]
id = "chatty"
label = "Chatty"
command = "sh"
args = ['-c', 'i=0; while [ $i -lt 900 ]; do printf 1234567890; i=$((i+1)); done; printf END_MARKER']
"#,
        MacroSettings::default(),
    );
    let mut rx = service.subscribe();
    rx.borrow_and_update();
    let ack = service.run("chatty", false).expect("run accepted");
    let run = wait_terminal(&mut rx, &ack.run_id).await;
    assert_eq!(run.state, MacroRunState::Succeeded as i32);
    assert!(
        run.output_tail.len() <= 8192,
        "tail length {}",
        run.output_tail.len()
    );
    assert!(
        run.output_tail.ends_with("END_MARKER"),
        "tail: {}",
        run.output_tail
    );
}

#[cfg(unix)]
#[tokio::test]
async fn output_tail_honors_custom_byte_limit_and_utf8() {
    let service = service_with(
        r#"
[[macros]]
id = "unicode"
label = "Unicode"
command = "sh"
args = ['-c', 'i=0; while [ $i -lt 40 ]; do printf "é"; i=$((i+1)); done; printf END']
"#,
        MacroSettings {
            output_tail_bytes: 32,
            ..MacroSettings::default()
        },
    );
    let mut rx = service.subscribe();
    rx.borrow_and_update();
    let ack = service.run("unicode", false).expect("run accepted");
    let run = wait_terminal(&mut rx, &ack.run_id).await;
    assert_eq!(run.state, MacroRunState::Succeeded as i32);
    assert!(
        run.output_tail.len() <= 32,
        "tail length {}",
        run.output_tail.len()
    );
    assert!(
        run.output_tail.ends_with("END"),
        "tail: {}",
        run.output_tail
    );
}

#[cfg(unix)]
#[tokio::test]
async fn recent_runs_are_truncated_to_max_recent_runs() {
    let service = service_with(
        r#"
[[macros]]
id = "echo"
label = "Echo"
command = "sh"
args = ["-c", "printf run"]
"#,
        MacroSettings {
            max_recent_runs: 2,
            ..MacroSettings::default()
        },
    );
    let mut rx = service.subscribe();
    rx.borrow_and_update();

    let mut run_ids = Vec::new();
    for _ in 0..3 {
        let ack = service.run("echo", false).expect("run accepted");
        let run = wait_terminal(&mut rx, &ack.run_id).await;
        assert_eq!(run.state, MacroRunState::Succeeded as i32);
        run_ids.push(ack.run_id);
    }

    let catalog = service.catalog();
    assert_eq!(catalog.runs.len(), 2);
    assert!(catalog.runs[0].started_at_ms >= catalog.runs[1].started_at_ms);
    assert!(
        !catalog.runs.iter().any(|run| run.run_id == run_ids[0]),
        "oldest run should have been evicted"
    );
}

#[cfg(unix)]
#[tokio::test]
async fn watch_subscribers_observe_ordered_transitions_only() {
    let service = service_with(
        r#"
[[macros]]
id = "watched"
label = "Watched"
command = "sh"
args = ["-c", "sleep 0.1; printf hi"]
"#,
        MacroSettings::default(),
    );
    let mut rx1 = service.subscribe();
    let mut rx2 = service.subscribe();
    let initial1 = rx1.borrow_and_update().clone();
    let initial2 = rx2.borrow_and_update().clone();
    assert!(initial1.macros.len() == 1 && initial1.runs.is_empty());
    assert!(initial2.macros.len() == 1 && initial2.runs.is_empty());

    let ack = service.run("watched", false).expect("run accepted");

    rx1.changed().await.expect("rx1 running update");
    let first = rx1.borrow_and_update().clone();
    assert_eq!(first.runs[0].state, MacroRunState::Running as i32);
    rx2.changed().await.expect("rx2 running update");
    let second = rx2.borrow_and_update().clone();
    assert_eq!(second.runs[0].state, MacroRunState::Running as i32);

    rx1.changed().await.expect("rx1 terminal update");
    let first = rx1.borrow_and_update().clone();
    assert_eq!(first.runs[0].run_id, ack.run_id);
    assert_eq!(first.runs[0].state, MacroRunState::Succeeded as i32);
    rx2.changed().await.expect("rx2 terminal update");
    let second = rx2.borrow_and_update().clone();
    assert_eq!(second.runs[0].state, MacroRunState::Succeeded as i32);

    assert!(!rx1.has_changed().unwrap());
    assert!(!rx2.has_changed().unwrap());

    let late = service.subscribe();
    assert_eq!(late.borrow().runs[0].state, MacroRunState::Succeeded as i32);
}
