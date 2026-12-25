//! How `macros.toml` says that a script may run as long as it likes, that it has
//! a limit, and that a button holds its keys.

use deck_host::macros::{MacroError, MacroRegistry};

fn script(extra: &str) -> String {
    format!(
        "[[macros]]\nid = \"a\"\nlabel = \"A\"\nkind = \"script\"\ninterpreter = \"sh\"\nscript = \"true\"\n{extra}"
    )
}

fn keys(extra: &str) -> String {
    format!(
        "[[macros]]\nid = \"a\"\nlabel = \"A\"\nkind = \"hotkey\"\nkeys = [\"ctrl\", \"a\"]\n{extra}"
    )
}

fn read(text: &str) -> MacroRegistry {
    MacroRegistry::from_toml(text).expect("valid file")
}

/// The file the app writes, without its header comment.
fn written(registry: &MacroRegistry) -> String {
    let text = registry.to_toml();
    text[text.find("\n[[macros]]").expect("a button")..]
        .trim_start()
        .to_string()
}

#[test]
fn a_button_without_a_written_limit_has_none_and_none_is_written() {
    for text in [
        script(""),
        keys(""),
        "[[macros]]\nid = \"a\"\nlabel = \"A\"\ncommand = \"x\"\n".to_string(),
    ] {
        let registry = read(&text);
        assert_eq!(registry.macros()[0].timeout_secs, 0, "{text}");
        assert_eq!(written(&registry), text);
    }
}

#[test]
fn a_written_limit_is_kept_also_the_one_of_thirty_seconds() {
    for secs in [1, 30, 3600] {
        let text = script(&format!("timeout_secs = {secs}\n"));
        let registry = read(&text);
        assert_eq!(registry.macros()[0].timeout_secs, secs);
        assert!(
            registry
                .to_toml()
                .contains(&format!("timeout_secs = {secs}\n"))
        );
        assert_eq!(read(&registry.to_toml()), registry);
    }
    assert!(MacroRegistry::from_toml(&script("timeout_secs = 0\n")).is_err());
}

#[test]
fn a_keys_button_can_hold_its_keys() {
    let text = keys("hold = true\n");
    let registry = read(&text);
    assert!(registry.macros()[0].hold);
    assert!(registry.metadata()[0].holds_keys);
    assert_eq!(written(&registry), text);
    assert!(!read(&keys("")).metadata()[0].holds_keys);
    assert_eq!(written(&read(&keys("hold = false\n"))), keys(""));
}

#[test]
fn only_a_keys_button_holds_and_one_that_holds_does_not_ask_first() {
    let refused = |text: String| match MacroRegistry::from_toml(&text) {
        Err(MacroError::InvalidConfig(message)) => message,
        other => panic!("{text}: {other:?}"),
    };
    assert!(refused(script("hold = true\n")).contains("hold"));
    assert!(refused(keys("hold = 1\n")).contains("hold"));
    assert!(refused(keys("hold = true\nconfirm = true\n")).contains("hold"));
}

#[test]
fn a_phone_is_told_that_a_script_can_be_stopped_and_nothing_more() {
    let metadata = &read(&script("")).metadata()[0];
    assert!(metadata.stoppable);
    assert!(!metadata.holds_keys);
    for other in [keys(""), keys("hold = true\n")] {
        assert!(!read(&other).metadata()[0].stoppable);
    }
}
