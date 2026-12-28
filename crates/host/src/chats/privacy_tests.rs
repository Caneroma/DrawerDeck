//! What the code of this module may and may not do, checked on its source text. The
//! checks read only the code above each file's test module and skip comments.

const FILES: [(&str, &str); 12] = [
    ("source.rs", include_str!("source.rs")),
    ("codex.rs", include_str!("codex.rs")),
    ("title.rs", include_str!("title.rs")),
    ("tracker.rs", include_str!("tracker.rs")),
    ("run.rs", include_str!("run.rs")),
    ("claude.rs", include_str!("claude.rs")),
    ("opencode.rs", include_str!("opencode.rs")),
    ("antigravity.rs", include_str!("antigravity.rs")),
    ("pretend.rs", include_str!("pretend.rs")),
    ("service.rs", include_str!("service.rs")),
    ("mod.rs", include_str!("mod.rs")),
    ("privacy_tests.rs", include_str!("privacy_tests.rs")),
];

/// The code of a file: the lines before its test module, without comments.
fn code(text: &str) -> String {
    let before_tests = text.split("#[cfg(test)]").next().unwrap_or_default();
    before_tests
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn no_code_opens_the_claude_folder_or_the_opencode_service_file() {
    for (name, text) in FILES {
        if name == "privacy_tests.rs" {
            continue;
        }
        let code = code(text);
        assert!(!code.contains(".claude"), "{name} names the Claude folder");
        assert!(
            !code.contains("service.json"),
            "{name} names the service file"
        );
        assert!(
            !code.contains("permission.request.list") || name == "opencode.rs",
            "{name}"
        );
    }
}

#[test]
fn the_databases_are_only_opened_read_only_and_never_created() {
    for (name, text) in FILES {
        let code = code(text);
        assert!(
            !code.contains("SQLITE_OPEN_READ_WRITE"),
            "{name} opens for writing"
        );
        assert!(
            !code.contains("SQLITE_OPEN_CREATE"),
            "{name} may create a database"
        );
        assert!(
            !code.contains("execute("),
            "{name} runs a statement that may write"
        );
    }
}

#[test]
fn no_title_or_chat_text_is_logged() {
    for (name, text) in FILES {
        for line in code(text).lines() {
            if line.contains("tracing::") {
                let lowered = line.to_ascii_lowercase();
                assert!(
                    !lowered.contains("title")
                        && !lowered.contains("summary")
                        && !lowered.contains("key"),
                    "{name} logs a chat text: {line}"
                );
            }
        }
    }
}

#[test]
fn the_program_is_started_without_a_shell() {
    for (name, text) in FILES {
        let code = code(text);
        assert!(
            !code.contains("sh -c") && !code.contains("cmd /C"),
            "{name} starts a shell"
        );
    }
}

#[test]
fn only_the_named_columns_are_selected() {
    let opencode = code(include_str!("opencode.rs"));
    assert!(opencode.contains("SESSION_COLUMNS.join"));
    assert!(!opencode.contains("SELECT *"));
    let antigravity = code(include_str!("antigravity.rs"));
    assert!(antigravity.contains("SUMMARY_COLUMNS.join"));
    assert!(!antigravity.contains("SELECT *"));
}

#[test]
fn codex_reads_no_prompt_message_or_transcript_path() {
    let code = code(include_str!("codex.rs"));
    for word in [
        "prompt",
        "last_assistant_message",
        "transcript_path",
        "tool_response",
    ] {
        assert!(!code.contains(word), "codex.rs must not name {word}");
    }
    let event: super::codex::HookEvent = serde_json::from_str(
        r#"{"hook_event_name":"Stop","session_id":"s-1","cwd":"/w/p",
            "prompt":"prompt-SENTINEL-5b1e","last_assistant_message":"message-SENTINEL-8c2f",
            "transcript_path":"/home/x/transcript-SENTINEL-9d3a.jsonl"}"#,
    )
    .expect("an event");
    let debug = format!("{event:?}");
    for secret in ["SENTINEL", "prompt", "transcript"] {
        assert!(!debug.contains(secret), "{debug}");
    }
}
