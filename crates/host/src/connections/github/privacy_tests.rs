//! What the GitHub code may and may not do with the text GitHub answers: a title, a project
//! name or an account's login never reaches a log line or an error's Debug. Checked on the
//! source text (the code above each file's test module, without comments), and at run time with
//! a fake `gh` whose failure names an invented project and login.

const FILES: [(&str, &str); 12] = [
    ("github.rs", include_str!("../github.rs")),
    ("cli.rs", include_str!("cli.rs")),
    ("lists.rs", include_str!("lists.rs")),
    ("projects.rs", include_str!("projects.rs")),
    ("runs.rs", include_str!("runs.rs")),
    ("parse.rs", include_str!("parse.rs")),
    ("source.rs", include_str!("source.rs")),
    ("state.rs", include_str!("state.rs")),
    ("signin.rs", include_str!("signin.rs")),
    (
        "../../infos/project_values.rs",
        include_str!("../../infos/project_values.rs"),
    ),
    ("../../infos/open.rs", include_str!("../../infos/open.rs")),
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
fn no_code_logs_or_prints_and_no_format_shows_a_debug_text() {
    for (name, text) in FILES {
        if name == "privacy_tests.rs" {
            continue;
        }
        let code = code(text);
        for macro_name in [
            "tracing::",
            "log::",
            "println!",
            "eprintln!",
            "dbg!",
            "print!",
        ] {
            assert!(
                !code.contains(macro_name),
                "{name} writes out with {macro_name}"
            );
        }
        assert!(!code.contains(":?}"), "{name} formats a Debug text");
        assert!(!code.contains(":#?}"), "{name} formats a pretty Debug text");
    }
}

#[cfg(unix)]
#[tokio::test]
async fn a_failure_that_names_a_project_and_a_login_shows_neither_in_any_debug_output() {
    use crate::connections::github::projects::{ReadError, read_project};
    use crate::connections::github::test_program::write_program;

    let dir = tempfile::tempdir().expect("a temp folder");
    let secret = "acme/quiet-project example-login";
    let script = format!("#!/bin/sh\necho 'failed for {secret}: HTTP 500' >&2\nexit 1\n");
    let program = dir.path().join("gh");
    write_program(&program, &script);
    let result = read_project(&program, "acme/quiet-project", 0).await;
    assert!(matches!(result, Err(ReadError::Failed(_))), "{result:?}");
    let shown = format!("{result:?}");
    assert!(!shown.contains("quiet-project"), "{shown}");
    assert!(!shown.contains("example-login"), "{shown}");
    let failure = crate::connections::github::cli::CliError::Exit {
        code: Some(1),
        stderr: format!("failed for {secret}"),
        stdout: crate::connections::github::cli::Withheld(String::new()),
    };
    let debug = format!("{failure:?}");
    assert!(
        !debug.contains("quiet-project") && !debug.contains("example-login"),
        "{debug}"
    );
}
