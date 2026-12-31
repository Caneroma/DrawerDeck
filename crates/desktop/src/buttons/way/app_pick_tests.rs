//! The pure parts of the app pages: what a card needs, the form it makes, the search and
//! the choice of scenes.

use super::*;
use deck_host::apps::AppName;

fn named(name: &str) -> Row {
    Row {
        id: name.into(),
        name: name.into(),
        line: String::new(),
    }
}

fn names(pick: &Pick) -> Vec<&str> {
    pick.chosen.iter().map(|row| row.name.as_str()).collect()
}

#[test]
fn the_cards_that_act_at_once_need_no_target() {
    for does in [Does::Record, Does::Live, Does::Replay] {
        assert!(!needs_target(does));
        assert!(matches!(lead(does), Some(Lead::Form(_))));
    }
    for does in [
        Does::Scenes,
        Does::Source,
        Does::Sound,
        Does::SourceMute,
        Does::Container,
        Does::Project,
        Does::Play,
    ] {
        assert!(needs_target(does));
        assert_eq!(lead(does), Some(Lead::Page(Page::App(does))));
    }
}

#[test]
fn a_card_form_is_an_app_button_of_its_program() {
    let made = form(Does::Record, "", "").expect("a form");
    assert_eq!(made.kind, MacroKind::App);
    assert_eq!(made.label, "Record");
    let spec = made.app.expect("the app");
    assert_eq!(spec.app, AppName::Obs);
    assert_eq!(spec.does, Does::Record);
    assert!(spec.target.is_empty());
}

#[test]
fn a_scene_button_chooses_up_to_four_scenes_and_a_second_press_takes_one_off() {
    let mut pick = Pick::default();
    for name in ["Game", "Break", "Starting soon", "Just talking"] {
        assert!(choose(&mut pick, Does::Scenes, &named(name)));
    }
    assert!(!choose(&mut pick, Does::Scenes, &named("Extra")));
    assert_eq!(pick.chosen.len(), MAX_SCENES);
    assert!(choose(&mut pick, Does::Scenes, &named("Break")));
    assert_eq!(names(&pick), ["Game", "Starting soon", "Just talking"]);
}

#[test]
fn a_container_or_game_keeps_only_the_last_row_chosen() {
    let mut pick = Pick::default();
    assert!(choose(&mut pick, Does::Container, &named("web-shop-db")));
    assert!(choose(&mut pick, Does::Container, &named("notes")));
    assert_eq!(names(&pick), ["notes"]);
}

#[test]
fn the_made_button_names_its_first_target_and_keeps_scenes() {
    let mut pick = Pick::default();
    choose(&mut pick, Does::Scenes, &named("Game"));
    choose(&mut pick, Does::Scenes, &named("Break"));
    let made = button_of(Does::Scenes, &pick).expect("a button");
    let spec = made.app.expect("the app");
    assert_eq!(spec.target, "Game");
    assert_eq!(spec.targets, ["Game", "Break"]);
    assert_eq!(made.label, "Switch the scene");
    assert!(button_of(Does::Container, &Pick::default()).is_none());
}

#[test]
fn the_search_finds_names_whatever_the_case() {
    let rows = vec![
        Row {
            id: "1".into(),
            name: "Tidewright".into(),
            line: String::new(),
        },
        Row {
            id: "2".into(),
            name: "Moss Keep".into(),
            line: String::new(),
        },
    ];
    assert_eq!(matching(&rows, "").len(), 2);
    assert_eq!(matching(&rows, " moss ").len(), 1);
    assert_eq!(matching(&rows, "missing").len(), 0);
}

#[test]
fn a_program_answer_makes_its_rows_or_its_own_words() {
    let target = Target {
        id: "scene-1".to_string(),
        name: "Main".to_string(),
        line: "Scene".to_string(),
        picture: None,
    };
    assert_eq!(
        answer_of(Ok(vec![target])),
        Listing::Got(vec![Row {
            id: "scene-1".to_string(),
            name: "Main".to_string(),
            line: "Scene".to_string(),
        }])
    );
    assert_eq!(
        answer_of(Err(Problem("Docker is not running."))),
        Listing::Failed("Docker is not running.")
    );
}

#[test]
fn the_obs_cards_stand_as_drawn() {
    let titles: Vec<&str> = crate::buttons::way::connection::Connection::Obs
        .cards()
        .iter()
        .map(|card| look_of_card(card).expect("an app card").title)
        .collect();
    assert_eq!(
        titles,
        [
            "Switch the scene",
            "Start or stop recording",
            "Go live or stop",
            "Mute a source",
            "Change the volume of a source",
            "Save the last minute",
            "Show or hide a source",
            "Show or hide the camera",
        ]
    );
}

#[test]
fn a_made_button_is_named_by_its_target_and_the_camera_card_looks_its_own() {
    let row = |id: &str, name: &str| Row {
        id: id.into(),
        name: name.into(),
        line: String::new(),
    };
    let mut pick = Pick::default();
    choose(&mut pick, Does::Play, &row("1001", "Moss Keep"));
    let game = button_of(Does::Play, &pick).expect("a game");
    assert_eq!(game.label, "Moss Keep");
    assert_eq!(game.app.expect("the app").target, "1001");

    let mut camera = Pick {
        camera: true,
        ..Pick::default()
    };
    choose(&mut camera, Does::Source, &row("Game/Webcam", "Webcam"));
    let made = button_of(Does::Source, &camera).expect("a camera");
    assert_eq!(
        (made.label.as_str(), made.icon.as_str()),
        ("Camera", ":video-camera")
    );
    assert_eq!(made.app.expect("the app").target, "Game/Webcam");
}

#[test]
fn games_stand_two_or_three_in_a_row() {
    assert_eq!(columns(300.0), 2);
    assert_eq!(columns(480.0), 3);
    assert_eq!(columns(900.0), 3);
}

#[test]
fn a_games_picture_is_read_off_the_drawing_and_then_kept() {
    let runtime = tokio::runtime::Runtime::new().expect("a runtime");
    let link: Arc<dyn AppLink> =
        Arc::new(deck_host::apps::pretend::PretendApp::new(AppName::Steam));
    let (art, ctx) = (Art::default(), Context::default());
    assert!(
        art.load("1001", link.clone(), runtime.handle(), &ctx)
            .is_none(),
        "not there on the drawing thread"
    );
    let until = Instant::now() + Duration::from_secs(10);
    let picture = loop {
        if let Some(picture) = art.load("1001", link.clone(), runtime.handle(), &ctx) {
            break picture;
        }
        assert!(Instant::now() < until, "the picture never came");
        std::thread::sleep(Duration::from_millis(10));
    };
    assert_eq!(picture.resolution(), [460, 215]);
}

#[test]
fn every_made_button_has_a_picture_of_the_library() {
    for does in [
        Does::Record,
        Does::Live,
        Does::Replay,
        Does::Scenes,
        Does::Source,
        Does::Sound,
        Does::SourceMute,
        Does::Container,
        Does::Project,
        Does::Play,
    ] {
        let made = form(does, "", "").expect("a form");
        assert_eq!(
            crate::macros::picture::picture_for(&made.icon, false),
            made_look(does).1,
            "{does:?}"
        );
        assert!(deck_host::macros::icon::valid_icon(&made.icon), "{does:?}");
    }
}

#[test]
fn change_opens_the_list_with_what_the_button_has_chosen() {
    let mut made = form(Does::Scenes, "Game", "").expect("a form");
    made.app.as_mut().expect("the app").targets = vec!["Game".into(), "Break".into()];
    let mut pick = Pick::default();
    assert_eq!(changing(&mut pick, &made), Some(Page::App(Does::Scenes)));
    assert_eq!(names(&pick), ["Game", "Break"]);

    let empty = form(Does::Container, "", "").expect("a form");
    assert_eq!(
        changing(&mut pick, &empty),
        Some(Page::App(Does::Container))
    );
    assert!(pick.chosen.is_empty());
    assert!(unchosen(&empty).is_some());

    let record = form(Does::Record, "", "").expect("a form");
    assert_eq!(changing(&mut pick, &record), None);
    assert!(unchosen(&record).is_none());

    let game = form(Does::Play, "1001", "Moss Keep").expect("a form");
    assert_eq!(
        own_look(&game).expect("a look").0,
        "1001",
        "no list here: a number says nothing about the name"
    );
}

#[test]
fn the_discord_cards_act_at_once_but_join_asks_its_channel_first() {
    for does in [Does::Voice, Does::Mute, Does::Deafen, Does::Leave] {
        assert!(!needs_target(does));
        assert!(matches!(lead(does), Some(Lead::Form(_))));
    }
    assert!(needs_target(Does::Join));
    assert_eq!(lead(Does::Join), Some(Lead::Page(Page::App(Does::Join))));
    assert_eq!(question(Does::Join), "Which channel?");
}

#[test]
fn the_discord_buttons_are_named_and_pictured_as_drawn() {
    let mute = form(Does::Mute, "", "").expect("a form");
    assert_eq!(mute.label, "Mute");
    assert_eq!(mute.icon, ":microphone");
    assert_eq!(mute.colour, GREEN);
    let voice = form(Does::Voice, "", "").expect("a form");
    assert_eq!(voice.label, "Voice");
    assert_eq!(voice.icon, ":discord-logo");
    assert_eq!(voice.colour, VIOLET);
    let leave = form(Does::Leave, "", "").expect("a form");
    assert_eq!(leave.label, "Leave");
    assert_eq!(leave.icon, ":phone-disconnect");
}

#[test]
fn a_join_button_is_named_by_its_channel_and_keeps_its_id() {
    let mut pick = Pick::default();
    pick.open(Does::Join, false);
    let channel = Row {
        id: "c1".into(),
        name: "Game night".into(),
        line: "Night Owls".into(),
    };
    choose(&mut pick, Does::Join, &channel);
    choose(&mut pick, Does::Join, &named("c2"));
    let made = button_of(Does::Join, &pick).expect("a join button");
    assert_eq!(made.label, "c2");
    assert_eq!(made.icon, ":arrow-right");
    assert_eq!(made.app.expect("the app").target, "c2");
}

#[test]
fn the_recording_card_says_only_what_it_does() {
    let card = crate::buttons::way::connection::Connection::Obs
        .cards()
        .iter()
        .find(|card| matches!(card, Card::App(Does::Record)))
        .expect("the recording card");
    assert_eq!(
        look_of_card(card).expect("an app card").line,
        "Shows how long it runs"
    );
}

#[test]
fn the_search_finds_a_channel_by_its_server_and_by_both_words() {
    let rows = vec![Row {
        id: "1".into(),
        name: "Lounge".into(),
        line: "River Hall".into(),
    }];
    assert_eq!(matching(&rows, "hall").len(), 1);
    assert_eq!(matching(&rows, "river lounge").len(), 1);
    assert_eq!(matching(&rows, "lounge HALL river").len(), 1);
    assert_eq!(matching(&rows, "river gaming").len(), 0);
}

#[test]
fn a_device_list_of_one_says_so_and_a_choice_needs_two() {
    assert_eq!(
        short_of(Does::MicDevice, 1),
        Some("Discord lists only one mic.")
    );
    assert_eq!(
        short_of(Does::SoundDevice, 1),
        Some("Discord lists only one headset.")
    );
    assert_eq!(short_of(Does::MicDevice, 2), None);
    assert_eq!(short_of(Does::Scenes, 1), None);
}

#[test]
fn a_project_says_how_many_of_its_containers_run() {
    let line = |tile: &str| project_line("3 containers", tile);
    assert_eq!(line("3 of 3 running"), "3 containers, all running");
    assert_eq!(line("0 of 3 running"), "3 containers, stopped");
    assert_eq!(line("2 of 3 running"), "3 containers, 2 running");
    assert_eq!(
        project_line("1 containers", "0 of 1 running"),
        "1 container, stopped"
    );
    // A tile with nothing to say leaves the list's words.
    assert_eq!(line(""), "3 containers");
}

#[test]
fn cameras_stand_first_and_a_camera_picked_as_a_source_looks_as_one() {
    let row = |name: &str| Row {
        id: format!("Game/{name}"),
        name: name.into(),
        line: String::new(),
    };
    let sorted = cameras_first(["Overlay", "Webcam", "Chat", "Facecam"].map(row).to_vec());
    let names: Vec<&str> = sorted.iter().map(|row| row.name.as_str()).collect();
    assert_eq!(names, ["Webcam", "Facecam", "Overlay", "Chat"]);
    let mut pick = Pick {
        chosen: vec![row("Webcam")],
        ..Pick::default()
    };
    let made = button_of(Does::Source, &pick).expect("a button");
    assert_eq!(
        (made.label.as_str(), made.icon.as_str()),
        ("Camera", ":video-camera")
    );
    pick.chosen = vec![row("Overlay")];
    let made = button_of(Does::Source, &pick).expect("a button");
    assert_eq!(
        (made.label.as_str(), made.icon.as_str()),
        ("Overlay", ":app-window")
    );
}
