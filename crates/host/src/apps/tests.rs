use deck_protocol::{InfoRow, InfoValue, RowCan};

use super::tap::{Refusal, Tap, refusal};
use super::{AppName, AppSpec, Does};
use crate::macros::MacroRegistry;
use deck_protocol::Control;

fn listed(id: &str, can: RowCan, ask: &str) -> InfoRow {
    InfoRow {
        id: id.into(),
        title: "Scene".into(),
        can: can as i32,
        ask: ask.into(),
        ..Default::default()
    }
}

fn value(rows: Vec<InfoRow>, ask: &str) -> InfoValue {
    InfoValue {
        rows,
        ask: ask.into(),
        ..Default::default()
    }
}

fn tile<'a>(row: Option<&'a str>, confirm: bool, asked: &'a str, can: RowCan) -> Tap<'a> {
    Tap {
        row,
        confirm,
        asked,
        can: can as i32,
    }
}

#[test]
fn a_target_is_short_plain_and_belongs_to_its_program() {
    assert!(AppSpec::new(AppName::Obs, Does::Scenes, &"a".repeat(200)).is_ok());
    assert!(AppSpec::new(AppName::Obs, Does::Scenes, &"a".repeat(201)).is_err());
    assert!(AppSpec::new(AppName::Obs, Does::Scenes, "Game\u{7}").is_err());
    assert!(AppSpec::new(AppName::Docker, Does::Scenes, "Game").is_err());
    assert_eq!(AppName::parse("steam"), Some(AppName::Steam));
    assert_eq!(Does::parse("record").map(Does::app), Some(AppName::Obs));
}

#[test]
fn the_discord_devices_and_levels_parse_and_devices_need_two_to_four_names() {
    for (word, does) in [
        ("mic_level", Does::MicLevel),
        ("sound_level", Does::SoundLevel),
        ("mic_device", Does::MicDevice),
        ("sound_device", Does::SoundDevice),
        ("push_to_talk", Does::PushToTalk),
    ] {
        assert_eq!(Does::parse(word), Some(does));
        assert_eq!(does.as_str(), word);
        assert_eq!(does.app(), AppName::Discord);
    }
    let names = |count: usize| {
        (0..count)
            .map(|n| format!("Device {n}"))
            .collect::<Vec<_>>()
    };
    let device = AppSpec::new(AppName::Discord, Does::MicDevice, "").expect("spec");
    assert!(device.clone().with_targets(names(1)).is_err());
    assert!(device.clone().with_targets(names(5)).is_err());
    assert!(device.clone().with_targets(vec![]).is_err());
    assert_eq!(
        device
            .with_targets(names(3))
            .expect("two to four")
            .targets
            .len(),
        3
    );
}

#[test]
fn scenes_need_one_to_four_names_and_only_scenes_have_them() {
    let scenes = AppSpec::new(AppName::Obs, Does::Scenes, "").expect("spec");
    assert!(scenes.clone().with_targets(vec![]).is_err());
    assert!(scenes.clone().with_targets(vec!["a".into(); 5]).is_err());
    assert!(
        scenes
            .clone()
            .with_targets(vec!["Game".into(), "Break".into()])
            .is_ok()
    );
    let record = AppSpec::new(AppName::Obs, Does::Record, "").expect("spec");
    assert!(record.clone().with_targets(vec!["Game".into()]).is_err());
    assert!(record.with_targets(vec![]).is_ok());
}

#[test]
fn every_action_is_saved_and_read_back() {
    let all = [
        ("obs", "record", ""),
        ("obs", "live", ""),
        ("obs", "replay", ""),
        ("obs", "source", "Game/Camera"),
        ("obs", "scenes", ""),
        ("obs", "sound", "Mic in OBS"),
        ("obs", "source_mute", "Mic in OBS"),
        ("docker", "container", "web-shop-db"),
        ("docker", "project", "web-shop"),
        ("steam", "play", "1091500"),
    ];
    let text: String = all
        .iter()
        .enumerate()
        .map(|(index, (app, does, target))| {
            let target_line = if target.is_empty() {
                String::new()
            } else {
                format!("target = \"{target}\"\n")
            };
            let scenes_line = if *does == "scenes" {
                "targets = [\"Game\", \"Break\"]\n"
            } else {
                ""
            };
            format!(
                "[[macros]]\nid = \"b{index}\"\nlabel = \"B\"\nkind = \"app\"\napp = \"{app}\"\ndoes = \"{does}\"\n{target_line}{scenes_line}\n"
            )
        })
        .collect();
    let registry = MacroRegistry::from_toml(&text).expect("valid app buttons");
    let again = MacroRegistry::from_toml(&registry.to_toml()).expect("saved text reads back");
    assert_eq!(again, registry);
    assert_eq!(again.macros().len(), all.len());
    for (index, (app, does, target)) in all.iter().enumerate() {
        let spec = again.macros()[index].app.clone().expect("an app spec");
        assert_eq!(spec.app.as_str(), *app);
        assert_eq!(spec.does.as_str(), *does);
        assert_eq!(spec.target, *target);
    }
    let metadata = again.metadata();
    for (tile, (_, does, _)) in metadata.iter().zip(all.iter()) {
        assert!(tile.acts);
        let control = match *does {
            "scenes" => Control::OneOfAFew,
            "sound" => Control::Wheel,
            _ => Control::Info,
        };
        assert_eq!(tile.control, control as i32, "{does}");
    }
    let scenes = metadata
        .iter()
        .find(|tile| tile.id == "b4")
        .expect("scenes");
    let names: Vec<&str> = scenes
        .choices
        .iter()
        .map(|choice| choice.label.as_str())
        .collect();
    assert_eq!(names, vec!["Game", "Break"]);
}

#[test]
fn app_keys_are_refused_where_they_do_not_belong_and_missing_where_needed() {
    let on_a_command = "[[macros]]\nid = \"a\"\nlabel = \"A\"\ncommand = \"x\"\napp = \"obs\"\n";
    assert!(MacroRegistry::from_toml(on_a_command).is_err());
    let no_action = "[[macros]]\nid = \"a\"\nlabel = \"A\"\nkind = \"app\"\napp = \"obs\"\n";
    assert!(MacroRegistry::from_toml(no_action).is_err());
    let wrong_program = "[[macros]]\nid = \"a\"\nlabel = \"A\"\nkind = \"app\"\napp = \"docker\"\ndoes = \"record\"\n";
    assert!(MacroRegistry::from_toml(wrong_program).is_err());
}

#[test]
fn a_tap_is_refused_while_off_or_when_the_row_is_gone_or_cannot_run() {
    let rows = vec![
        listed("row-1", RowCan::Start, ""),
        listed("row-2", RowCan::None, ""),
    ];
    let now = value(rows, "");
    assert_eq!(
        refusal(false, &now, &tile(None, false, "", RowCan::None)),
        Some(Refusal::Off)
    );
    assert_eq!(
        refusal(true, &now, &tile(Some("row-3"), false, "", RowCan::Start)),
        Some(Refusal::Gone)
    );
    assert_eq!(
        refusal(true, &now, &tile(Some("row-2"), false, "", RowCan::None)),
        Some(Refusal::Gone)
    );
    assert_eq!(
        refusal(true, &now, &tile(Some("row-1"), false, "", RowCan::Start)),
        None
    );
}

#[test]
fn a_question_must_be_the_one_confirmed_and_is_refused_when_it_changed() {
    let asked = value(vec![], "Go live now?");
    assert_eq!(
        refusal(true, &asked, &tile(None, true, "", RowCan::None)),
        Some(Refusal::Asks)
    );
    assert_eq!(
        refusal(true, &asked, &tile(None, true, "Stop now?", RowCan::None)),
        Some(Refusal::Changed)
    );
    assert_eq!(
        refusal(
            true,
            &asked,
            &tile(None, false, "Go live now?", RowCan::None)
        ),
        Some(Refusal::Asks)
    );
    assert_eq!(
        refusal(
            true,
            &asked,
            &tile(None, true, "Go live now?", RowCan::None)
        ),
        None
    );
    // The question went away before the tap: an answer to a question that is gone is refused.
    assert_eq!(
        refusal(
            true,
            &value(vec![], ""),
            &tile(None, false, "Go live now?", RowCan::None)
        ),
        Some(Refusal::Changed)
    );
    assert_eq!(
        refusal(
            true,
            &value(vec![], ""),
            &tile(None, false, "", RowCan::None)
        ),
        None
    );
}

#[test]
fn a_row_needs_only_its_own_question_and_its_offer_must_be_the_same() {
    let row_asks = value(
        vec![
            listed("row-1", RowCan::Stop, "Stop it now?"),
            listed("row-2", RowCan::Start, ""),
        ],
        "Go live now?",
    );
    // The tile's question does not stop a row.
    assert_eq!(
        refusal(
            true,
            &row_asks,
            &tile(Some("row-2"), false, "", RowCan::Start)
        ),
        None
    );
    assert_eq!(
        refusal(
            true,
            &row_asks,
            &tile(Some("row-1"), false, "", RowCan::Stop)
        ),
        Some(Refusal::Asks)
    );
    assert_eq!(
        refusal(
            true,
            &row_asks,
            &tile(Some("row-1"), true, "Stop it now?", RowCan::Stop)
        ),
        None
    );
    assert_eq!(
        refusal(
            true,
            &row_asks,
            &tile(Some("row-1"), true, "Go live now?", RowCan::Stop)
        ),
        Some(Refusal::Changed)
    );
    // The row offers something else now than the device saw.
    assert_eq!(
        refusal(
            true,
            &row_asks,
            &tile(Some("row-1"), true, "Stop it now?", RowCan::Start)
        ),
        Some(Refusal::Changed)
    );
}

#[test]
fn the_first_obs_tile_of_each_deck_opens_obs_when_it_is_closed() {
    let text = "[[macros]]\nid = \"a\"\nlabel = \"A\"\nkind = \"app\"\napp = \"obs\"\ndoes = \"live\"\ngroup = \"Stream\"\n\n\
                [[macros]]\nid = \"b\"\nlabel = \"B\"\nkind = \"app\"\napp = \"obs\"\ndoes = \"record\"\ngroup = \"Stream\"\n\n\
                [[macros]]\nid = \"c\"\nlabel = \"C\"\nkind = \"app\"\napp = \"obs\"\ndoes = \"record\"\ngroup = \"Games\"\n\n\
                [[macros]]\nid = \"d\"\nlabel = \"D\"\nkind = \"app\"\napp = \"docker\"\ndoes = \"container\"\ntarget = \"web\"\ngroup = \"Stream\"\n";
    let registry = MacroRegistry::from_toml(text).expect("valid");
    let openers: Vec<&str> = registry
        .macros()
        .iter()
        .filter(|definition| definition.app.as_ref().is_some_and(|spec| spec.opener))
        .map(|definition| definition.id.as_str())
        .collect();
    assert_eq!(openers, vec!["a", "c"]);
}

#[test]
fn a_pretended_join_without_a_channel_says_to_choose_it_on_the_pc_as_a_container_does() {
    use super::AppLink;
    use super::pretend::PretendApp;
    let join = AppSpec::new(AppName::Discord, Does::Join, "").expect("a join");
    let container = AppSpec::new(AppName::Docker, Does::Container, "").expect("a container");
    let on_pc = super::docker::CHOOSE_ON_PC;
    assert_eq!(PretendApp::new(AppName::Discord).value(&join).line, on_pc);
    assert_eq!(
        PretendApp::new(AppName::Docker).value(&container).line,
        on_pc
    );
}
