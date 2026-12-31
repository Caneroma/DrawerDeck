//! Why a run failed: one case for each fault, from a button that really runs in its own temporary
//! folder. Only `sh` on Unix is needed, and only by the case that ends with a code.

use std::io::{self, ErrorKind};
use std::path::Path;
use std::time::Duration;

use deck_protocol::{MacroRun, MacroRunState, RunFault};

use super::service::{
    fault_of_start, needs_administrator, opener_target_gone, plain_absolute_path,
};
use super::{MacroRegistry, MacroService, MacroSettings};

fn service(toml: &str) -> MacroService {
    let registry = MacroRegistry::from_toml(toml).expect("valid macros");
    MacroService::new(registry, MacroSettings::default())
}

fn command_button(command: &str, args: &[&str], cwd: Option<&Path>) -> String {
    let args: Vec<String> = args.iter().map(|arg| format!("\"{arg}\"")).collect();
    let cwd = cwd.map_or(String::new(), |cwd| {
        format!("cwd = \"{}\"\n", cwd.display())
    });
    format!(
        "[[macros]]\nid = \"b\"\nlabel = \"B\"\nkind = \"command\"\ncommand = \"{command}\"\nargs = [{}]\n{cwd}",
        args.join(", ")
    )
}

/// Presses the button and returns its run once it has ended.
async fn ended_run(toml: &str) -> MacroRun {
    let macros = service(toml);
    let ack = macros.run("b", true).expect("the button runs");
    let mut watch = macros.subscribe();
    loop {
        let found = watch
            .borrow_and_update()
            .runs
            .iter()
            .find(|run| run.run_id == ack.run_id)
            .cloned();
        if let Some(run) = found.filter(|run| run.state != MacroRunState::Running as i32) {
            return run;
        }
        tokio::time::timeout(Duration::from_secs(60), watch.changed())
            .await
            .expect("the run ends in time")
            .expect("the list is kept");
    }
}

fn fault_of(run: &MacroRun) -> i32 {
    assert_eq!(run.state, MacroRunState::Failed as i32, "{run:?}");
    run.fault
}

#[test]
fn a_start_that_fails_says_why_without_a_path_in_the_answer() {
    let dir = tempfile::tempdir().expect("a folder");
    let gone = dir.path().join("gone");
    let plain = "drawerdeck-no-such-program";
    let fault = |kind: ErrorKind, program: &str, cwd: Option<&Path>| {
        fault_of_start(&io::Error::from(kind), program, cwd, false)
    };
    assert_eq!(
        fault(ErrorKind::NotFound, plain, Some(&gone)),
        RunFault::FolderGone
    );
    assert_eq!(
        fault(ErrorKind::NotFound, plain, Some(dir.path())),
        RunFault::NoProgram
    );
    assert_eq!(
        fault(ErrorKind::NotFound, "/nope/tool", None),
        RunFault::FileGone
    );
    assert_eq!(
        fault(ErrorKind::NotFound, r"C:\nope\tool.exe", None),
        RunFault::FileGone
    );
    assert_eq!(
        fault(ErrorKind::PermissionDenied, plain, None),
        RunFault::NotAllowed
    );
    assert_eq!(fault(ErrorKind::Other, plain, None), RunFault::Unspecified);
}

#[test]
fn needs_an_administrator_is_not_allowed_on_windows_only() {
    assert!(needs_administrator(Some(740), true));
    assert!(!needs_administrator(Some(740), false));
    assert!(!needs_administrator(Some(2), true));
    assert_eq!(
        fault_of_start(&io::Error::from_raw_os_error(740), "tool", None, true),
        RunFault::NotAllowed
    );
}

#[test]
fn only_a_plain_absolute_path_is_checked_as_a_file() {
    // The four starts of the opener that are no files: they are started as before.
    for not_a_file in [
        r"shell:AppsFolder\Microsoft.Windows.Photos",
        "ms-settings:display",
        r"/select,C:\Users\x\a.txt",
        "mailto:someone@example.com",
    ] {
        assert!(!plain_absolute_path(not_a_file, true), "{not_a_file}");
        assert!(!plain_absolute_path(not_a_file, false), "{not_a_file}");
    }
    assert!(plain_absolute_path(r"C:\Users\x\a.txt", true));
    assert!(plain_absolute_path("C:/Users/x/a.txt", true));
    assert!(plain_absolute_path(r"\\server\share\a.txt", true));
    assert!(!plain_absolute_path(r"C:\Users\x\a.txt", false));
    assert!(plain_absolute_path("/home/x/a.pdf", false));
}

#[tokio::test]
async fn the_opener_checks_only_a_plain_path_that_the_pc_says_is_gone() {
    let dir = tempfile::tempdir().expect("a folder");
    let present = dir.path().join("here.txt");
    std::fs::write(&present, "x").expect("a file");
    let gone = dir.path().join("missing.txt");
    let opener = |arg: &str| {
        let toml = format!(
            "[[macros]]\nid = \"b\"\nlabel = \"B\"\nkind = \"command\"\ncommand = \"{}\"\nargs = [\"{}\"]\n",
            crate::programs::OPENER,
            arg.replace('\\', "\\\\")
        );
        MacroRegistry::from_toml(&toml).expect("valid macros")
    };
    let check = |arg: String| async move {
        let registry = opener(&arg);
        let definition = registry.get("b").expect("the button").clone();
        opener_target_gone(&definition).await
    };
    assert!(check(gone.display().to_string()).await);
    assert!(!check(present.display().to_string()).await);
    // The four starts that are no files are never taken as gone.
    for not_a_file in [
        "shell:AppsFolder\\Microsoft.Windows.Photos",
        "ms-settings:display",
        "/select,/nope/a.txt",
        "mailto:someone@example.com",
    ] {
        assert!(!check(not_a_file.to_string()).await, "{not_a_file}");
    }
}

#[tokio::test]
async fn a_file_or_shortcut_that_is_gone_is_not_opened() {
    let dir = tempfile::tempdir().expect("a folder");
    let gone = dir.path().join("missing.pdf");
    let run = ended_run(&command_button(
        crate::programs::OPENER,
        &[gone.to_str().expect("utf-8 path")],
        None,
    ))
    .await;
    assert_eq!(fault_of(&run), RunFault::FileGone as i32);
    assert_eq!(run.error, "The file or shortcut is gone.");
    assert!(!run.error.contains(dir.path().to_str().expect("utf-8 path")));
}

#[tokio::test]
async fn a_file_of_the_other_system_is_gone() {
    let other = if cfg!(windows) {
        "/invented/a.pdf"
    } else {
        r"C:\invented\a.pdf"
    };
    let run = ended_run(&format!(
        "[[macros]]\nid = \"b\"\nlabel = \"B\"\nkind = \"open\"\nfile = '{other}'\n"
    ))
    .await;
    assert_eq!(fault_of(&run), RunFault::FileGone as i32);
}

#[tokio::test]
async fn a_program_whose_path_is_gone_is_a_file_that_is_gone() {
    let dir = tempfile::tempdir().expect("a folder");
    let tool = dir.path().join("gone").join("tool");
    let run = ended_run(&command_button(
        tool.to_str().expect("utf-8 path"),
        &[],
        None,
    ))
    .await;
    assert_eq!(fault_of(&run), RunFault::FileGone as i32);
}

#[tokio::test]
async fn a_program_that_is_not_on_this_pc_is_no_program() {
    let run = ended_run(&command_button("drawerdeck-no-such-program", &[], None)).await;
    assert_eq!(fault_of(&run), RunFault::NoProgram as i32);
}

#[tokio::test]
async fn a_folder_it_starts_in_that_is_gone_is_folder_gone() {
    let dir = tempfile::tempdir().expect("a folder");
    let run = ended_run(&command_button(
        "drawerdeck-no-such-program",
        &[],
        Some(&dir.path().join("gone")),
    ))
    .await;
    assert_eq!(fault_of(&run), RunFault::FolderGone as i32);
}

#[cfg(unix)]
#[tokio::test]
async fn a_program_without_permission_to_start_is_not_allowed() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().expect("a folder");
    let file = dir.path().join("tool");
    std::fs::write(&file, "#!/bin/sh\n").expect("a file");
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o644)).expect("a mode");
    let run = ended_run(&command_button(
        file.to_str().expect("utf-8 path"),
        &[],
        None,
    ))
    .await;
    assert_eq!(fault_of(&run), RunFault::NotAllowed as i32);
}

#[cfg(unix)]
#[tokio::test]
async fn a_program_that_ends_with_a_code_ended_badly_and_says_the_code() {
    let run = ended_run(&command_button("sh", &["-c", "exit 3"], None)).await;
    assert_eq!(fault_of(&run), RunFault::EndedBadly as i32);
    assert_eq!(run.exit_code, Some(3));
    assert_eq!(run.error, "exited with code 3");
}

#[tokio::test]
async fn a_script_whose_interpreter_is_not_on_this_pc_names_it() {
    // A command interpreter does not exist on Unix, so it is missing here.
    let toml = "[[macros]]\nid = \"b\"\nlabel = \"B\"\nkind = \"script\"\ninterpreter = \"cmd\"\nscript = \"echo hi\"\n";
    let run = ended_run(toml).await;
    assert_eq!(fault_of(&run), RunFault::NoInterpreter as i32);
    assert_eq!(run.needs, "Command Prompt");
}
