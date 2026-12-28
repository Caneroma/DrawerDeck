use super::*;
use serde_json::json;

#[test]
fn both_windows_are_read_with_their_length_and_reset_in_milliseconds() {
    let result = json!({
        "rateLimits": {
            "primary": {"usedPercent": 42, "windowDurationMins": 300, "resetsAt": 1_800_000_000u64},
            "secondary": {"usedPercent": 100.0, "windowDurationMins": 10080, "resetsAt": null},
        }
    });
    let reading = parse_response(&result).expect("two windows");
    let group = &reading.groups[0];
    assert_eq!(group.id, "codex");
    assert_eq!(group.label, "Codex");
    let [five, week] = group.windows.as_slice() else {
        panic!("two windows expected");
    };
    assert_eq!(five.id, "primary");
    assert_eq!(five.label, "5 hours");
    assert_eq!(five.kind, WindowKind::FiveHour as i32);
    assert_eq!(five.used_percent, 42.0);
    assert_eq!(five.resets_at_ms, 1_800_000_000_000);
    assert_eq!(five.status, WindowStatus::Ok as i32);
    assert_eq!(week.label, "This week");
    assert_eq!(week.kind, WindowKind::Weekly as i32);
    assert_eq!(week.resets_at_ms, 0);
    assert_eq!(week.status, WindowStatus::LimitReached as i32);
}

#[test]
fn null_windows_are_skipped_and_none_at_all_is_an_error() {
    let one = json!({"rateLimits": {"primary": null, "secondary": {"usedPercent": 7, "windowDurationMins": 1440}}});
    let reading = parse_response(&one).expect("one window");
    assert_eq!(reading.groups[0].windows.len(), 1);
    assert_eq!(reading.groups[0].windows[0].id, "secondary");
    assert_eq!(reading.groups[0].windows[0].label, "1 day");

    let none = json!({"rateLimits": {"primary": null, "secondary": null}});
    assert!(matches!(
        parse_response(&none),
        Err(UsageFetchError::Transient(_))
    ));
    assert!(matches!(
        parse_response(&json!({})),
        Err(UsageFetchError::Transient(_))
    ));
}

#[test]
fn window_lengths_read_as_hours_days_or_minutes() {
    assert_eq!(window_kind_and_label(Some(120)).1, "2 hours");
    assert_eq!(window_kind_and_label(Some(2880)).1, "2 days");
    assert_eq!(window_kind_and_label(Some(45)).1, "45 minutes");
    assert_eq!(window_kind_and_label(None).1, "Limit");
}

#[test]
fn a_sign_in_error_asks_to_sign_in_and_other_errors_echo_nothing() {
    let login = json!({"message": "Not logged in, please log in first: secret-SENTINEL"});
    assert_eq!(classify_error(&login).message(), SIGN_IN_MESSAGE,);
    let other = json!({"message": "boom secret-SENTINEL"});
    let error = classify_error(&other);
    assert!(matches!(error, UsageFetchError::Transient(_)));
    assert!(!error.message().contains("SENTINEL"));
}

#[test]
fn a_missing_program_is_unavailable_with_the_install_words() {
    let adapter = CodexAdapter::new(
        "/nonexistent/drawerdeck-codex-test".to_string(),
        Duration::from_secs(300),
    );
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime");
    let error = runtime.block_on(adapter.fetch()).expect_err("no program");
    assert_eq!(
        error,
        UsageFetchError::Unavailable(MISSING_BINARY_MESSAGE.into())
    );
    assert_eq!(adapter.provider_id(), "codex");
    assert_eq!(adapter.display_name(), "Codex");
}

#[cfg(unix)]
#[test]
fn a_fake_app_server_answers_the_question_and_is_ended() {
    use std::os::unix::fs::PermissionsExt;
    use std::sync::Mutex;
    // Spawning a script that was just written can race with another test's fork (ETXTBSY).
    static SPAWN_LOCK: Mutex<()> = Mutex::new(());
    let _guard = SPAWN_LOCK
        .lock()
        .unwrap_or_else(|poison| poison.into_inner());

    let dir = tempfile::tempdir().expect("temp dir");
    let script = dir.path().join("fake-codex");
    let body = "#!/bin/sh\n\
        read -r first\n\
        echo '{\"id\":0,\"result\":{\"userAgent\":\"fake\"}}'\n\
        read -r second\n\
        read -r third\n\
        echo '{\"method\":\"account/rateLimits/updated\",\"params\":{}}'\n\
        echo '{\"id\":1,\"result\":{\"rateLimits\":{\"primary\":{\"usedPercent\":13,\"windowDurationMins\":300,\"resetsAt\":1800000000},\"secondary\":null}}}'\n\
        sleep 60\n";
    std::fs::write(&script, body).expect("write script");
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o700)).expect("chmod");

    let adapter = CodexAdapter::with_args(
        script.to_string_lossy().into_owned(),
        Vec::new(),
        Duration::from_secs(300),
    );
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime");
    let started = std::time::Instant::now();
    let reading = runtime.block_on(adapter.fetch()).expect("answer");
    assert!(
        started.elapsed() < Duration::from_secs(8),
        "the program is ended after the answer"
    );
    assert_eq!(reading.groups[0].windows[0].used_percent, 13.0);
    assert_eq!(reading.groups[0].windows[0].label, "5 hours");
}
