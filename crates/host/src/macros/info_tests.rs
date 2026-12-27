//! An info tile: `kind = "info"` with `[macros.info]` in `macros.toml`. It shows a
//! short text or number and is never run. Read, checked and written back the same;
//! the path, date, provider and zone are the PC's own and never reach a device.

use deck_protocol::Control;

use super::{INFO_NOT_RUN, Period, Shows};
use crate::macros::service::MacroService;
use crate::macros::tiles::{Size, sizes_for};
use crate::macros::{MacroKind, MacroRegistry, MacroSettings};

fn info(body: &str) -> String {
    format!("[[macros]]\nid = \"tile\"\nlabel = \"Tile\"\nkind = \"info\"\n{body}")
}

fn error_of(text: &str) -> String {
    MacroRegistry::from_toml(text)
        .expect_err("the file is refused")
        .to_string()
}

#[test]
fn disk_reads_with_its_path_and_warn_level_and_a_device_gets_an_info_control() {
    let registry = MacroRegistry::from_toml(&info(
        "\n[macros.info]\nshows = \"disk\"\npath = \"/srv/data\"\nwarn_over = 90\n",
    ))
    .expect("valid macros");
    let definition = registry.get("tile").expect("button");
    assert_eq!(definition.kind, MacroKind::Info);
    let spec = definition.info.as_ref().expect("an info table");
    assert_eq!(spec.shows, Shows::Disk);
    assert_eq!(spec.path.as_deref(), Some("/srv/data"));
    assert_eq!(spec.warn_over, Some(90));
    assert_eq!(sizes_for(definition), [Size::new(1, 1), Size::new(2, 1)]);

    let metadata = &registry.metadata()[0];
    assert_eq!(metadata.control, Control::Info as i32);
    assert_eq!(metadata.info_of, "disk");
    assert!(!metadata.is_switch);
    assert!(!metadata.blind);
    assert!(metadata.choices.is_empty());
    assert!(metadata.limits_of.is_empty());
    assert!(!format!("{metadata:?}").contains("/srv/data"));
}

#[test]
fn limit_reads_its_provider_and_period_and_says_limit_to_a_device() {
    let registry = MacroRegistry::from_toml(&info(
        "\n[macros.info]\nshows = \"limit\"\nprovider = \"claude\"\nperiod = \"five_hours\"\nwarn_over = 80\n",
    ))
    .expect("valid macros");
    let spec = registry.get("tile").unwrap().info.clone().unwrap();
    assert_eq!(spec.shows, Shows::Limit);
    assert_eq!(spec.provider.as_deref(), Some("claude"));
    assert_eq!(spec.period, Some(Period::FiveHours));
    let metadata = &registry.metadata()[0];
    assert_eq!(metadata.info_of, "limit");
    assert!(!format!("{metadata:?}").contains("claude"));
}

#[test]
fn limit_names_one_of_the_providers_and_one_of_three_periods() {
    for provider in ["claude", "opencode", "antigravity"] {
        for (word, period) in [
            ("five_hours", Period::FiveHours),
            ("week", Period::Week),
            ("month", Period::Month),
        ] {
            let text = info(&format!(
                "\n[macros.info]\nshows = \"limit\"\nprovider = \"{provider}\"\nperiod = \"{word}\"\n"
            ));
            let registry = MacroRegistry::from_toml(&text)
                .unwrap_or_else(|problem| panic!("{provider} {word}: {problem}"));
            let spec = registry.get("tile").unwrap().info.clone().unwrap();
            assert_eq!(spec.period, Some(period));
        }
    }
    let provider = error_of(&info(
        "\n[macros.info]\nshows = \"limit\"\nprovider = \"nobody\"\nperiod = \"week\"\n",
    ));
    assert!(provider.contains("provider"), "{provider}");
    let period = error_of(&info(
        "\n[macros.info]\nshows = \"limit\"\nprovider = \"claude\"\nperiod = \"day\"\n",
    ));
    assert!(period.contains("'info.period'"), "{period}");
    let missing = error_of(&info(
        "\n[macros.info]\nshows = \"limit\"\nprovider = \"claude\"\n",
    ));
    assert!(missing.contains("'info.period' is required"), "{missing}");
}

#[test]
fn days_reads_a_real_date_and_refuses_the_others() {
    let registry = MacroRegistry::from_toml(&info(
        "\n[macros.info]\nshows = \"days\"\ndate = \"2028-02-29\"\n",
    ))
    .expect("valid macros");
    let spec = registry.get("tile").unwrap().info.clone().unwrap();
    assert_eq!(spec.shows, Shows::Days);
    assert_eq!(spec.date.as_deref(), Some("2028-02-29"));
    assert_eq!(registry.metadata()[0].info_of, "days");

    for date in [
        "2026-02-29",
        "2026-13-01",
        "2026-00-10",
        "2026-04-31",
        "26-01-01",
        "2026/01/01",
        "2026-1-01",
        "20260101",
        "",
    ] {
        let problem = error_of(&info(&format!(
            "\n[macros.info]\nshows = \"days\"\ndate = \"{date}\"\n"
        )));
        assert!(problem.contains("'info.date'"), "{date}: {problem}");
    }
}

#[test]
fn city_reads_a_zone_name_of_one_to_three_parts() {
    for zone in [
        "UTC",
        "Europe/Paris",
        "America/Port-au-Prince",
        "Etc/GMT+5",
        "America/Argentina/Buenos_Aires",
    ] {
        let registry = MacroRegistry::from_toml(&info(&format!(
            "\n[macros.info]\nshows = \"city\"\nzone = \"{zone}\"\n"
        )))
        .unwrap_or_else(|problem| panic!("{zone}: {problem}"));
        let spec = registry.get("tile").unwrap().info.clone().unwrap();
        assert_eq!(spec.zone.as_deref(), Some(zone));
        assert_eq!(registry.metadata()[0].info_of, "city");
    }
    for zone in [
        "",
        "Europe//Paris",
        "/Paris",
        "Europe/",
        "a/b/c/d",
        "../etc",
        "Europe/Paris Town",
        "Europe/Paris.x",
    ] {
        let problem = error_of(&info(&format!(
            "\n[macros.info]\nshows = \"city\"\nzone = \"{zone}\"\n"
        )));
        assert!(problem.contains("'info.zone'"), "{zone}: {problem}");
    }
    let long = "a".repeat(65);
    let problem = error_of(&info(&format!(
        "\n[macros.info]\nshows = \"city\"\nzone = \"{long}\"\n"
    )));
    assert!(problem.contains("'info.zone'"), "{problem}");
}

#[test]
fn a_disk_path_must_be_absolute() {
    let problem = error_of(&info(
        "\n[macros.info]\nshows = \"disk\"\npath = \"disks/main\"\n",
    ));
    assert!(problem.contains("'info.path'"), "{problem}");
}

#[test]
fn warn_over_is_a_whole_number_from_one_to_one_hundred() {
    for value in ["0", "101", "-3", "1.5", "\"90\""] {
        let problem = error_of(&info(&format!(
            "\n[macros.info]\nshows = \"disk\"\nwarn_over = {value}\n"
        )));
        assert!(problem.contains("'info.warn_over'"), "{value}: {problem}");
    }
    for value in ["1", "100"] {
        MacroRegistry::from_toml(&info(&format!(
            "\n[macros.info]\nshows = \"disk\"\nwarn_over = {value}\n"
        )))
        .unwrap_or_else(|problem| panic!("{value}: {problem}"));
    }
}

#[test]
fn a_field_that_does_not_belong_to_shows_is_refused() {
    let days_with_path = error_of(&info(
        "\n[macros.info]\nshows = \"days\"\ndate = \"2028-01-01\"\npath = \"/srv\"\n",
    ));
    assert!(
        days_with_path.contains("'info.path' is not valid for shows 'days'"),
        "{days_with_path}"
    );
    let disk_with_zone = error_of(&info("\n[macros.info]\nshows = \"disk\"\nzone = \"UTC\"\n"));
    assert!(
        disk_with_zone.contains("'info.zone' is not valid for shows 'disk'"),
        "{disk_with_zone}"
    );
    let limit_with_warn = error_of(&info(
        "\n[macros.info]\nshows = \"limit\"\nprovider = \"claude\"\nperiod = \"week\"\npath = \"/\"\n",
    ));
    assert!(
        limit_with_warn.contains("'info.path' is not valid for shows 'limit'"),
        "{limit_with_warn}"
    );
    let city_with_date = error_of(&info(
        "\n[macros.info]\nshows = \"city\"\nzone = \"UTC\"\ndate = \"2028-01-01\"\n",
    ));
    assert!(
        city_with_date.contains("'info.date' is not valid for shows 'city'"),
        "{city_with_date}"
    );
}

#[test]
fn an_unknown_field_or_shows_is_refused_as_the_other_tables_refuse_them() {
    let unknown_field = error_of(&info(
        "\n[macros.info]\nshows = \"disk\"\ncolour = \"red\"\n",
    ));
    assert!(
        unknown_field.contains("unknown field 'info.colour'"),
        "{unknown_field}"
    );
    let unknown_shows = error_of(&info("\n[macros.info]\nshows = \"weather\"\n"));
    assert!(unknown_shows.contains("'info.shows'"), "{unknown_shows}");
    let missing_shows = error_of(&info("\n[macros.info]\npath = \"/\"\n"));
    assert!(
        missing_shows.contains("field 'info.shows' is required"),
        "{missing_shows}"
    );
    let missing_table = error_of(&info(""));
    assert!(
        missing_table.contains("the table [macros.info] is required for kind 'info'"),
        "{missing_table}"
    );
}

#[test]
fn an_info_tile_takes_no_command_keys_switch_hold_device_or_confirm() {
    let table = "\n[macros.info]\nshows = \"disk\"\n";
    let fields = [
        "command = \"app\"\n",
        "args = [\"x\"]\n",
        "keys = [\"a\"]\n",
        "url = \"https://example.com\"\n",
        "device = \"out\"\n",
        "hold = true\n",
        "timeout_secs = 5\n",
        "limits = \"claude\"\n",
    ];
    for body in fields {
        let problem = error_of(&info(&format!("{body}{table}")));
        assert!(problem.contains("not valid"), "{body}: {problem}");
    }
    let confirm = error_of(&info(&format!("confirm = true\n{table}")));
    assert!(confirm.contains("confirm"), "{confirm}");
}

#[test]
fn the_info_table_belongs_to_info_only() {
    let other = error_of(
        "[[macros]]\nid = \"a\"\nlabel = \"A\"\ncommand = \"app\"\n[macros.info]\nshows = \"disk\"\n",
    );
    assert!(
        other.contains("'info' is not valid for kind 'command'"),
        "{other}"
    );
}

#[test]
fn every_shows_reads_back_the_same_when_written() {
    let texts = [
        "\n[macros.info]\nshows = \"disk\"\npath = \"/srv/data\"\nwarn_over = 90\n",
        "\n[macros.info]\nshows = \"disk\"\n",
        "\n[macros.info]\nshows = \"limit\"\nprovider = \"opencode\"\nperiod = \"month\"\n",
        "\n[macros.info]\nshows = \"days\"\ndate = \"2028-02-29\"\n",
        "\n[macros.info]\nshows = \"city\"\nzone = \"Europe/Paris\"\n",
    ];
    for body in texts {
        let registry = MacroRegistry::from_toml(&info(body))
            .unwrap_or_else(|problem| panic!("{body}: {problem}"));
        let written = registry.to_toml();
        assert!(written.contains("[macros.info]"), "{written}");
        let again = MacroRegistry::from_toml(&written).expect("the written file loads");
        assert_eq!(again.macros(), registry.macros(), "{body}");
    }
}

#[test]
fn an_info_tile_is_refused_a_run_and_says_it_only_shows() {
    let service = MacroService::new(
        MacroRegistry::from_toml(&info("\n[macros.info]\nshows = \"city\"\nzone = \"UTC\"\n"))
            .expect("valid macros"),
        MacroSettings::default(),
    );
    let refused = service
        .run("tile", false)
        .expect_err("an info tile is not run");
    assert!(refused.to_string().contains(INFO_NOT_RUN), "{refused}");
    assert!(INFO_NOT_RUN.contains("only shows"), "{INFO_NOT_RUN}");
}

const SECRET: &str = "echo SECRET-LINE-1234";

fn script_body(extra: &str) -> String {
    format!(
        "\n[macros.info]\nshows = \"script\"\ninterpreter = \"sh\"\nscript = \"{SECRET}\"\n{extra}"
    )
}

#[test]
fn reviews_build_and_meeting_read_with_no_field_of_their_own() {
    for shows in ["reviews", "build", "meeting"] {
        let registry =
            MacroRegistry::from_toml(&info(&format!("\n[macros.info]\nshows = \"{shows}\"\n")))
                .unwrap_or_else(|problem| panic!("{shows}: {problem}"));
        let metadata = &registry.metadata()[0];
        assert_eq!(metadata.info_of, shows);
        assert_eq!(metadata.control, Control::Info as i32);
        for field in ["warn_over = 5", "path = \"/\"", "every = 60"] {
            let problem = error_of(&info(&format!(
                "\n[macros.info]\nshows = \"{shows}\"\n{field}\n"
            )));
            assert!(
                problem.contains("is not valid for shows"),
                "{shows} {field}: {problem}"
            );
        }
    }
}

#[test]
fn a_script_tile_needs_an_interpreter_and_a_script() {
    let no_interpreter = error_of(&info(&format!(
        "\n[macros.info]\nshows = \"script\"\nscript = \"{SECRET}\"\n"
    )));
    assert!(
        no_interpreter.contains("'info.interpreter'"),
        "{no_interpreter}"
    );
    let no_script = error_of(&info(
        "\n[macros.info]\nshows = \"script\"\ninterpreter = \"sh\"\nscript = \"   \"\n",
    ));
    assert!(no_script.contains("'info.script'"), "{no_script}");
    let bad_interpreter = error_of(&info(
        "\n[macros.info]\nshows = \"script\"\ninterpreter = \"ruby\"\nscript = \"echo 1\"\n",
    ));
    assert!(
        bad_interpreter.contains("'info.interpreter'"),
        "{bad_interpreter}"
    );
}

#[test]
fn a_script_is_at_most_as_long_as_a_script_button_text() {
    let long = "x".repeat(crate::macros::script::MAX_SCRIPT_BYTES + 1);
    let problem = error_of(&info(&format!(
        "\n[macros.info]\nshows = \"script\"\ninterpreter = \"sh\"\nscript = \"{long}\"\n"
    )));
    assert!(problem.contains("'info.script'"), "{problem}");
    assert!(!problem.contains(&long), "the text is in no error");
}

#[test]
fn every_is_10_60_or_300_seconds_and_60_when_none() {
    for value in ["10", "60", "300"] {
        MacroRegistry::from_toml(&info(&script_body(&format!("every = {value}\n"))))
            .unwrap_or_else(|problem| panic!("{value}: {problem}"));
    }
    for value in ["0", "30", "301", "\"60\""] {
        let problem = error_of(&info(&script_body(&format!("every = {value}\n"))));
        assert!(problem.contains("'info.every'"), "{value}: {problem}");
    }
    let registry = MacroRegistry::from_toml(&info(&script_body(""))).expect("valid");
    let spec = registry.get("tile").unwrap().info.clone().unwrap();
    assert_eq!(spec.every_secs(), 60);
}

#[test]
fn a_script_warn_over_is_a_whole_number_from_zero_to_a_million() {
    for value in ["0", "1000000"] {
        MacroRegistry::from_toml(&info(&script_body(&format!("warn_over = {value}\n"))))
            .unwrap_or_else(|problem| panic!("{value}: {problem}"));
    }
    for value in ["-1", "1000001", "1.5"] {
        let problem = error_of(&info(&script_body(&format!("warn_over = {value}\n"))));
        assert!(problem.contains("'info.warn_over'"), "{value}: {problem}");
    }
    let problem = error_of(&info("\n[macros.info]\nshows = \"disk\"\nwarn_over = 0\n"));
    assert!(
        problem.contains("'info.warn_over'"),
        "disk keeps 1 to 100: {problem}"
    );
}

#[test]
fn a_script_text_is_in_no_debug_output_and_no_error() {
    let registry = MacroRegistry::from_toml(&info(&script_body("every = 10\n"))).expect("valid");
    let definition = registry.get("tile").unwrap();
    assert!(!format!("{definition:?}").contains(SECRET));
    assert!(!format!("{:?}", definition.info).contains(SECRET));
    let metadata = &registry.metadata()[0];
    assert_eq!(metadata.info_of, "script");
    assert!(!format!("{metadata:?}").contains(SECRET));
}

#[test]
fn script_and_the_new_kinds_read_back_the_same_when_written() {
    let texts = [
        "\n[macros.info]\nshows = \"reviews\"\n",
        "\n[macros.info]\nshows = \"build\"\n",
        "\n[macros.info]\nshows = \"meeting\"\n",
        "\n[macros.info]\nshows = \"script\"\ninterpreter = \"python\"\nscript = \"print(1)\\nprint(2)\\n\"\n",
        "\n[macros.info]\nshows = \"script\"\ninterpreter = \"bash\"\nscript = \"echo 'a \\\"b\\\"'\"\nevery = 300\nwarn_over = 0\n",
    ];
    for body in texts {
        let registry = MacroRegistry::from_toml(&info(body))
            .unwrap_or_else(|problem| panic!("{body}: {problem}"));
        let written = registry.to_toml();
        let again = MacroRegistry::from_toml(&written).expect("the written file loads");
        assert_eq!(again.macros(), registry.macros(), "{body}");
    }
}
