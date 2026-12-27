//! A button of several steps as the file has it: what is read, what is refused, the
//! names the PC makes, and the file written back.

use super::steps::{self, Action, OnFail};
use crate::macros::MacroRegistry;

const ALL_KINDS: &str = r#"
[[macros]]
id = "work-start"
label = "Start work"
kind = "steps"
if_a_step_fails = "go_on"

[[macros.step]]
kind = "open"
command = "/usr/bin/OBS.exe"
args = ["--minimized"]

[[macros.step]]
kind = "keys"
keys = ["ctrl", "1"]
name = "Scene one"

[[macros.step]]
kind = "keys"
keys = ["ctrl", "2"]
to = { command = "obs", args = ["--scene"] }

[[macros.step]]
kind = "volume"
volume = 60

[[macros.step]]
kind = "wait"
seconds = 3

[[macros.step]]
kind = "script"
interpreter = "sh"
script = "echo hello\necho bye\n"

[[macros.step]]
kind = "open"
url = "https://example.com/a?b=c"
"#;

fn refused(text: &str) -> String {
    match MacroRegistry::from_toml(text) {
        Ok(_) => panic!("the file should be refused"),
        Err(error) => error.to_string(),
    }
}

fn button(steps: &str) -> String {
    format!("[[macros]]\nid = \"work\"\nlabel = \"Work\"\nkind = \"steps\"\n{steps}")
}

#[test]
fn every_kind_of_step_is_read_in_order_and_written_back_the_same() {
    let registry = MacroRegistry::from_toml(ALL_KINDS).expect("valid macros");
    let definition = registry.get("work-start").expect("the button");
    assert_eq!(definition.if_a_step_fails, OnFail::GoOn);
    assert_eq!(definition.steps.len(), 7);
    assert!(matches!(
        definition.steps[0].action,
        Action::Open { ref command, ref args } if command == "/usr/bin/OBS.exe" && args == &["--minimized"]
    ));
    assert!(matches!(definition.steps[6].action, Action::Url { .. }));

    let text = registry.to_toml();
    assert_eq!(text.matches("[[macros.step]]").count(), 7, "{text}");
    assert!(text.contains("if_a_step_fails = \"go_on\""), "{text}");
    let again = MacroRegistry::from_toml(&text).expect("the written file reads back");
    assert_eq!(again.get("work-start"), registry.get("work-start"));
    assert_eq!(again.to_toml(), text);
}

#[test]
fn stop_is_the_default_and_is_not_written() {
    let registry =
        MacroRegistry::from_toml(&button("\n[[macros.step]]\nkind = \"wait\"\nseconds = 1\n"))
            .expect("valid macros");
    let definition = registry.get("work").expect("the button");
    assert_eq!(definition.if_a_step_fails, OnFail::Stop);
    assert!(!registry.to_toml().contains("if_a_step_fails"));
}

#[test]
fn the_names_are_the_pcs_own_sentences_unless_a_step_has_a_name() {
    let registry = MacroRegistry::from_toml(ALL_KINDS).expect("valid macros");
    let names = registry.metadata();
    let work = names
        .iter()
        .find(|macro_| macro_.id == "work-start")
        .expect("the button");
    assert_eq!(
        work.step_names,
        [
            "Open OBS",
            "Scene one",
            "Press Ctrl + 2",
            "Volume 60%",
            "Wait 3 s",
            "Run a script",
            "Open example.com",
        ]
    );
    // A button that is not a steps button has no names.
    let other =
        MacroRegistry::from_toml("[[macros]]\nid = \"a\"\nlabel = \"A\"\ncommand = \"x\"\n")
            .expect("valid macros");
    assert!(other.metadata()[0].step_names.is_empty());
}

#[test]
fn a_name_never_shows_a_path_an_argument_or_a_link_path() {
    let step = steps::Step {
        name: String::new(),
        program: String::new(),
        action: Action::Open {
            command: "/home/me/secret tools/a b/c$d".to_string(),
            args: vec!["--token=abc".to_string()],
        },
    };
    assert_eq!(steps::name_of(&step), "Open a program");
    assert_eq!(steps::program_name("C:\\Apps\\obs64.exe"), "obs64");
    assert_eq!(steps::program_name("obs"), "obs");
    let link = steps::Step {
        name: String::new(),
        program: String::new(),
        action: Action::Url {
            url: "https://user:pw@host.example/private/path?token=1".to_string(),
        },
    };
    assert_eq!(steps::name_of(&link), "Open host.example");
}

#[test]
fn a_step_name_is_trimmed_and_limited() {
    let registry = MacroRegistry::from_toml(&button(
        "\n[[macros.step]]\nkind = \"wait\"\nseconds = 1\nname = \"  Pause  \"\n",
    ))
    .expect("valid macros");
    assert_eq!(
        registry.get("work").expect("the button").steps[0].name,
        "Pause"
    );
    let long = "x".repeat(steps::NAME_MAX_CHARS + 1);
    let problem = refused(&button(&format!(
        "\n[[macros.step]]\nkind = \"wait\"\nseconds = 1\nname = \"{long}\"\n"
    )));
    assert!(
        problem.contains("name must be at most 40 characters"),
        "{problem}"
    );
}

#[test]
fn a_button_has_between_one_and_twelve_steps() {
    let one = "\n[[macros.step]]\nkind = \"wait\"\nseconds = 1\n";
    assert!(MacroRegistry::from_toml(&button(&one.repeat(12))).is_ok());
    let problem = refused(&button(&one.repeat(13)));
    assert!(
        problem.contains("a button of several steps has 1 to 12 steps"),
        "{problem}"
    );
    let problem = refused(&button(""));
    assert!(
        problem.contains("a button of several steps has 1 to 12 steps"),
        "{problem}"
    );
}

#[test]
fn an_unknown_step_kind_is_refused_as_an_unknown_kind_is() {
    let problem = refused(&button("\n[[macros.step]]\nkind = \"fly\"\n"));
    assert!(
        problem.contains("step 1: field 'kind' must be open, keys, volume, wait, or script"),
        "{problem}"
    );
    let problem = refused(&button("\n[[macros.step]]\nseconds = 1\n"));
    assert!(problem.contains("field 'kind' is required"), "{problem}");
}

#[test]
fn a_step_field_of_another_kind_or_an_unknown_one_is_refused() {
    let problem = refused(&button(
        "\n[[macros.step]]\nkind = \"volume\"\nvolume = 5\nkeys = [\"ctrl\", \"1\"]\n",
    ));
    assert!(
        problem.contains("field 'keys' is not valid for kind 'volume'"),
        "{problem}"
    );
    let problem = refused(&button(
        "\n[[macros.step]]\nkind = \"wait\"\nseconds = 1\ncolour = \"red\"\n",
    ));
    assert!(problem.contains("unknown field 'colour'"), "{problem}");
}

#[test]
fn the_numbers_of_a_step_are_in_range() {
    let problem = refused(&button(
        "\n[[macros.step]]\nkind = \"volume\"\nvolume = 101\n",
    ));
    assert!(
        problem.contains("volume must be a whole number 0 to 100"),
        "{problem}"
    );
    let problem = refused(&button("\n[[macros.step]]\nkind = \"wait\"\nseconds = 0\n"));
    assert!(
        problem.contains("seconds must be a whole number 1 to 60"),
        "{problem}"
    );
    let problem = refused(&button(
        "\n[[macros.step]]\nkind = \"wait\"\nseconds = 61\n",
    ));
    assert!(
        problem.contains("seconds must be a whole number 1 to 60"),
        "{problem}"
    );
}

#[test]
fn an_open_step_has_a_command_or_a_link_and_not_both() {
    let problem = refused(&button(
        "\n[[macros.step]]\nkind = \"open\"\ncommand = \"obs\"\nurl = \"https://example.com\"\n",
    ));
    assert!(
        problem.contains("give command or url, not both"),
        "{problem}"
    );
    let problem = refused(&button("\n[[macros.step]]\nkind = \"open\"\n"));
    assert!(
        problem.contains("an open step needs command or url"),
        "{problem}"
    );
    let problem = refused(&button(
        "\n[[macros.step]]\nkind = \"open\"\nurl = \"ftp://example.com\"\n",
    ));
    assert!(
        problem.contains("url must start with http:// or https://"),
        "{problem}"
    );
}

#[test]
fn a_script_step_needs_an_interpreter_and_a_script() {
    let problem = refused(&button(
        "\n[[macros.step]]\nkind = \"script\"\nscript = \"echo\"\n",
    ));
    assert!(
        problem.contains("field 'interpreter' is required"),
        "{problem}"
    );
    let problem = refused(&button(
        "\n[[macros.step]]\nkind = \"script\"\ninterpreter = \"sh\"\nscript = \"  \"\n",
    ));
    assert!(problem.contains("script is required"), "{problem}");
}

#[test]
fn the_failure_choice_is_stop_or_go_on_and_only_for_a_steps_button() {
    let problem = refused(&button(
        "if_a_step_fails = \"maybe\"\n\n[[macros.step]]\nkind = \"wait\"\nseconds = 1\n",
    ));
    assert!(
        problem.contains("field 'if_a_step_fails' must be stop or go_on"),
        "{problem}"
    );
    let problem = refused(
        "[[macros]]\nid = \"a\"\nlabel = \"A\"\ncommand = \"x\"\n\n[[macros.step]]\nkind = \"wait\"\nseconds = 1\n",
    );
    assert!(
        problem.contains("field 'step' is not valid for kind 'command'"),
        "{problem}"
    );
}

#[test]
fn a_steps_button_has_no_program_of_its_own() {
    let problem = refused(
        "[[macros]]\nid = \"a\"\nlabel = \"A\"\nkind = \"steps\"\ncommand = \"x\"\n\n[[macros.step]]\nkind = \"wait\"\nseconds = 1\n",
    );
    assert!(
        problem.contains("field 'command' is not valid for kind 'steps'"),
        "{problem}"
    );
}

#[test]
fn a_launcher_is_named_a_program_unless_the_button_gives_the_name() {
    let text = button(
        "\n[[macros.step]]\nkind = \"open\"\ncommand = \"flatpak\"\nargs = [\"run\", \"com.obsproject.Studio\"]\n\n[[macros.step]]\nkind = \"open\"\ncommand = \"flatpak\"\nargs = [\"run\", \"com.obsproject.Studio\"]\nprogram = \"OBS\"\n",
    );
    let registry = MacroRegistry::from_toml(&text).expect("valid macros");
    let names = steps::names(&registry.get("work").expect("the button").steps);
    assert_eq!(names, ["Open a program", "Open OBS"]);
    // An empty name is no name: the launcher's name is used.
    let registry = MacroRegistry::from_toml(&button(
        "\n[[macros.step]]\nkind = \"open\"\ncommand = \"flatpak\"\nprogram = \"\"\n",
    ))
    .expect("valid macros");
    assert_eq!(
        steps::names(&registry.get("work").expect("button").steps),
        ["Open a program"]
    );
}

#[test]
fn every_launcher_name_is_a_program_whatever_its_case_or_extension() {
    for command in [
        "flatpak",
        "snap",
        "gtk-launch",
        "xdg-open",
        "gio",
        "env",
        "sh",
        "bash",
        "python",
        "python3",
        "cmd",
        "powershell",
        "explorer",
        "/usr/bin/Flatpak",
        "C:\\Windows\\explorer.exe",
        "CMD.EXE",
    ] {
        assert_eq!(steps::program_name(command), "a program", "{command}");
    }
    assert_eq!(steps::program_name("/usr/bin/obs"), "obs");
}

#[test]
fn the_program_name_is_cleaned_and_at_most_forty_characters() {
    let registry = MacroRegistry::from_toml(&button(
        "\n[[macros.step]]\nkind = \"open\"\ncommand = \"flatpak\"\nprogram = \"  OBS\\u0007 \"\n",
    ))
    .expect("valid macros");
    assert_eq!(
        steps::names(&registry.get("work").expect("button").steps),
        ["Open OBS"]
    );
    let long = "x".repeat(60);
    let registry = MacroRegistry::from_toml(&button(&format!(
        "\n[[macros.step]]\nkind = \"keys\"\nkeys = [\"ctrl\", \"1\"]\nto = {{ command = \"/bin/sh\" }}\nprogram = \"{long}\"\n"
    )))
    .expect("valid macros");
    let program = registry.get("work").expect("button").steps[0]
        .program
        .clone();
    assert_eq!(program.chars().count(), steps::NAME_MAX_CHARS);
}

#[test]
fn a_program_name_goes_only_with_a_command_or_a_program_target() {
    let problem = refused(&button(
        "\n[[macros.step]]\nkind = \"keys\"\nkeys = [\"ctrl\", \"1\"]\nprogram = \"OBS\"\n",
    ));
    assert!(
        problem.contains("field 'program' needs a 'to' table"),
        "{problem}"
    );
    let problem = refused(&button(
        "\n[[macros.step]]\nkind = \"open\"\nurl = \"https://example.com\"\nprogram = \"OBS\"\n",
    ));
    assert!(
        problem.contains("field 'program' needs a command"),
        "{problem}"
    );
    let problem = refused(&button(
        "\n[[macros.step]]\nkind = \"wait\"\nseconds = 1\nprogram = \"OBS\"\n",
    ));
    assert!(
        problem.contains("field 'program' is not valid for kind 'wait'"),
        "{problem}"
    );
}

#[test]
fn a_program_name_is_written_back_the_same() {
    let registry = MacroRegistry::from_toml(&button(
        "\n[[macros.step]]\nkind = \"open\"\ncommand = \"flatpak\"\nargs = [\"run\", \"com.obsproject.Studio\"]\nprogram = \"OBS\"\n\n[[macros.step]]\nkind = \"keys\"\nkeys = [\"ctrl\", \"1\"]\nto = { command = \"flatpak\", args = [\"run\", \"com.obsproject.Studio\"] }\nprogram = \"OBS\"\n",
    ))
    .expect("valid macros");
    let text = registry.to_toml();
    assert_eq!(text.matches("program = \"OBS\"").count(), 2, "{text}");
    let again = MacroRegistry::from_toml(&text).expect("the written file reads back");
    assert_eq!(again.get("work"), registry.get("work"));
}
