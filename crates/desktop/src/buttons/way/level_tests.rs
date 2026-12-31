use super::super::Made;
use super::super::Page;
use super::*;
use deck_host::macros::MacroKind;

fn words(pieces: &[Piece]) -> String {
    pieces
        .iter()
        .map(|piece| match piece {
            Piece::Plain(text) | Piece::Strong(text) => text.as_str(),
            Piece::Gap => "_____",
        })
        .collect()
}

fn offers_all() -> Offers {
    Offers {
        pc: true,
        mic: true,
        program: true,
        light: true,
        keys: true,
        few: true,
    }
}

/// A level is offered only when this PC offers its kind; a kind not known yet is not.
#[test]
fn a_level_is_offered_only_for_the_kind_this_pc_offers() {
    assert!(!offered(LevelOf::Pc, Offers::default()), "not known yet");
    let only_pc = Offers {
        pc: true,
        ..Offers::default()
    };
    assert!(offered(LevelOf::Pc, only_pc));
    assert!(!offered(LevelOf::Mic, only_pc));
    assert!(!offered(LevelOf::Program, only_pc));
    assert!(!offered(LevelOf::Light, only_pc));
    assert!(
        !offered(LevelOf::Keys, offers_all()),
        "the keys have their own page"
    );
    assert!(offered(LevelOf::Light, offers_all()));
}

/// The ways follow their order; two buttons is only for the PC's volume.
#[test]
fn the_ways_follow_the_mock_up_and_two_buttons_is_only_for_the_pc_volume() {
    assert_eq!(
        hows(LevelOf::Pc, false),
        [How::Wheel, How::Slider, How::Two]
    );
    assert_eq!(hows(LevelOf::Mic, false), [How::Wheel, How::Slider]);
    assert_eq!(hows(LevelOf::Light, false), [How::Slider, How::Wheel]);
    assert_eq!(hows(LevelOf::Program, false), [How::Wheel, How::Slider]);
}

/// A change of a stored level keeps its wheel or slider: two buttons is not one of its ways.
#[test]
fn a_change_of_a_stored_level_offers_only_the_wheel_or_the_slider() {
    assert_eq!(hows(LevelOf::Pc, true), [How::Wheel, How::Slider]);
    assert_eq!(hows(LevelOf::Light, true), [How::Slider, How::Wheel]);
}

#[test]
fn the_cards_of_the_ways_have_the_words_of_the_mock_up() {
    assert_eq!(
        card(How::Wheel),
        ("Wheel", "Turn it without looking", "faders")
    );
    assert_eq!(
        card(How::Slider),
        ("Slider", "Set it to a place at once", "equalizer")
    );
    assert_eq!(
        card(How::Two),
        ("Two buttons", "One for more, one for less", "squares-four")
    );
}

#[test]
fn the_tiles_of_the_levels_have_the_titles_and_lines_of_the_mock_up() {
    assert_eq!(tile_title(LevelOf::Pc), "Volume of the PC");
    assert_eq!(tile_title(LevelOf::Program), "Volume of one program");
    assert_eq!(tile_title(LevelOf::Mic), "How loud my mic is");
    assert_eq!(
        tile_line(LevelOf::Pc),
        "As a wheel, a slider or two buttons"
    );
    assert_eq!(
        tile_line(LevelOf::Program),
        "Experimental. Game louder, voice chat quieter"
    );
    assert_eq!(tile_line(LevelOf::Mic), "As a wheel or a slider");
    assert_eq!(tile_line(LevelOf::Light), "As a slider or a wheel");
}

/// The sentences are fixed, word for word.
#[test]
fn the_sentence_of_each_level_is_the_mock_up_sentence() {
    assert_eq!(
        words(&said(LevelOf::Pc, LevelHow::Wheel, None)),
        "Turning it changes the volume of your PC."
    );
    assert_eq!(
        words(&said(LevelOf::Pc, LevelHow::Slider, None)),
        "Sliding it sets the volume of your PC."
    );
    assert_eq!(
        words(&said(LevelOf::Program, LevelHow::Wheel, Some("Discord"))),
        "Turning it changes the volume of Discord."
    );
    assert_eq!(
        words(&said(LevelOf::Mic, LevelHow::Wheel, None)),
        "Turning it changes how loud your mic is."
    );
    assert_eq!(
        words(&said(LevelOf::Light, LevelHow::Slider, None)),
        "Sliding it sets the brightness of your screen."
    );
}

/// The bold part of a sentence is the thing that changes.
#[test]
fn the_bold_part_of_a_sentence_is_what_changes() {
    assert_eq!(
        said(LevelOf::Mic, LevelHow::Wheel, None)[1],
        Piece::Strong("mic".into())
    );
}

#[test]
fn the_last_page_has_the_title_and_the_line_of_a_real_turn() {
    assert_eq!(last_title(LevelHow::Wheel), "This is your wheel");
    assert_eq!(last_title(LevelHow::Slider), "This is your slider");
    assert_eq!(last_line(LevelHow::Wheel), "Turn it, it works already.");
    assert_eq!(
        starts_when("Discord"),
        "It works as soon as Discord plays something."
    );
}

fn pick(of: LevelOf, only: Option<&str>) -> Pick {
    Pick {
        of,
        only: only.map(|name| KeysTo {
            command: name.to_lowercase(),
            args: vec!["--game".into()],
        }),
        name: only.unwrap_or("Volume").to_string(),
        picture: "speaker-high",
        colour: "#00C2D1",
    }
}

/// A new level button starts with its name, picture and colour, and the program it is for.
#[test]
fn a_new_level_button_is_a_level_of_its_kind_named_as_the_pick_says() {
    let form = form_of(&pick(LevelOf::Program, Some("Discord")), LevelHow::Slider);
    assert_eq!(form.kind, MacroKind::Level);
    let level = form.level.clone().expect("a level table");
    assert_eq!(level.of, LevelOf::Program);
    assert_eq!(level.how, LevelHow::Slider);
    assert_eq!(level.command, "discord");
    assert_eq!(level.args, ["--game"]);
    assert_eq!(form.label, "Discord");
    assert_eq!(form.icon, ":speaker-high");
    assert_eq!(form.colour, "#00C2D1");
}

/// "Wheel to slider" keeps everything else: the name, picture, colour and the level's program.
#[test]
fn changing_a_wheel_to_a_slider_keeps_everything_else() {
    let wheel = form_of(&pick(LevelOf::Program, Some("Discord")), LevelHow::Wheel);
    let mut slider = wheel.clone();
    assert!(set_how(&mut slider, LevelHow::Slider));
    assert_eq!(
        slider.level.as_ref().map(|level| level.how),
        Some(LevelHow::Slider)
    );
    let mut back = slider.clone();
    back.level.as_mut().expect("level").how = LevelHow::Wheel;
    assert_eq!(back, wheel, "only the way of use is different");
}

#[test]
fn a_button_that_is_not_a_level_has_no_way_of_use_to_set() {
    let mut plain = MacroForm::default();
    assert!(!set_how(&mut plain, LevelHow::Slider));
    assert_eq!(plain, MacroForm::default());
}

/// "How you use it" on the last page and in the column: a wheel or a slider, and
/// the words that say what each does are fixed.
#[test]
fn the_way_of_use_is_offered_for_a_wheel_or_a_slider_only_and_is_not_asked_first() {
    let made = Made::new(
        crate::buttons::choices::Choice::Level,
        form_of(&kind_pick(LevelOf::Pc), LevelHow::Wheel),
    );
    let wishes = crate::buttons::way::options::wishes_of_at(
        crate::buttons::choices::Choice::Level,
        &made.form,
        crate::buttons::way::reach::Reach::default(),
    );
    assert_eq!(wishes, [crate::buttons::way::options::Wish::How]);
}

fn kind_pick(of: LevelOf) -> Pick {
    Pick {
        of,
        only: None,
        name: "Volume".into(),
        picture: "speaker-high",
        colour: "#00C2D1",
    }
}

/// A stored brightness is changed on "Control this PC"; a volume on the sound's or the mic's page.
#[test]
fn a_stored_level_is_changed_on_the_page_of_its_kind() {
    use super::super::change::{Change, page_of_change};
    use crate::buttons::choices::Choice;
    use crate::buttons::model::Item;
    let stored = |of: LevelOf| Change {
        item: Item::Stored("vol".into()),
        choice: Choice::Level,
        form: form_of(&kind_pick(of), LevelHow::Wheel),
    };
    assert_eq!(page_of_change(&stored(LevelOf::Light)), (Page::Pc, None));
    assert_eq!(
        page_of_change(&stored(LevelOf::Pc)),
        (Page::Speaker(None), None)
    );
    assert_eq!(page_of_change(&stored(LevelOf::Mic)), (Page::Mic, None));
}

/// A level's tile is marked "Now" when the stored button is that level, and for a
/// volume of one program only when it is that program.
#[test]
fn the_tile_of_the_level_a_button_is_marks_now() {
    use super::super::change::{Change, now_of};
    use super::super::find::{Found, Lead, Picture};
    use crate::buttons::choices::Choice;
    use crate::buttons::model::Item;
    let tile = |page: Page| Found {
        picture: Picture::Symbol("speaker-high"),
        colour: "#52CDEB",
        title: "Tile".into(),
        line: String::new(),
        lead: Lead::Page(page),
        inside: None,
    };
    let stored = |form: MacroForm| Change {
        item: Item::Stored("vol".into()),
        choice: Choice::Level,
        form,
    };
    let pc = stored(form_of(&kind_pick(LevelOf::Pc), LevelHow::Wheel));
    assert!(now_of(&tile(Page::Use(kind_pick(LevelOf::Pc))), Some(&pc)));
    assert!(!now_of(
        &tile(Page::Use(kind_pick(LevelOf::Mic))),
        Some(&pc)
    ));
    let program = program_pick_for("Calculator", "calc");
    let calc = stored(form_of(&program, LevelHow::Slider));
    assert!(now_of(&tile(Page::VolumeOf), Some(&calc)));
    assert!(now_of(&tile(Page::Use(program.clone())), Some(&calc)));
    let other = stored(form_of(
        &program_pick_for("Browser", "web"),
        LevelHow::Slider,
    ));
    assert!(!now_of(&tile(Page::Use(program)), Some(&other)));
}

fn program_pick_for(name: &str, command: &str) -> Pick {
    Pick {
        of: LevelOf::Program,
        only: Some(KeysTo {
            command: command.into(),
            args: Vec::new(),
        }),
        name: name.into(),
        picture: "faders",
        colour: "#52CDEB",
    }
}

/// A volume of a web app is its browser's, and the last page is told so.
#[test]
fn a_web_app_is_taken_as_its_browser_and_that_is_said_about_the_browser_s_button() {
    let program = |name: &str, command: &str, args: &[&str]| {
        let args: Vec<String> = args.iter().map(|arg| arg.to_string()).collect();
        Program {
            name: name.into(),
            runs_as: deck_host::programs::runs_as(command, &args, None),
            command: command.into(),
            args,
            ..Program::default()
        }
    };
    let app = program("YouTube", "/opt/made/made-browser", &["--app-id=abc"]);
    let list = [
        program("Google Made", "/usr/bin/made-browser-stable", &[]),
        app.clone(),
    ];
    let (target, inside) = stands_for(&app, &list);
    assert_eq!(target.name, "Made");
    assert_eq!(target.command, "/usr/bin/made-browser-stable");
    let inside = inside.expect("said");
    assert_eq!(
        inside.words(),
        "YouTube plays inside Made. This changes the sound of all of Made."
    );
    assert!(inside.is_about(&form_of(&program_pick(&target), LevelHow::Wheel)));
    assert!(!inside.is_about(&form_of(&kind_pick(LevelOf::Pc), LevelHow::Wheel)));
    assert_eq!(stands_for(&list[0], &list).1, None);
}

/// The volume of one program has one line, on the sound page and in the search.
#[test]
fn the_volume_of_one_program_says_the_same_line_on_the_page_and_in_the_search() {
    let thing = crate::buttons::way::results::THINGS
        .iter()
        .find(|thing| thing.title == tile_title(LevelOf::Program))
        .expect("the search has the volume of one program");
    assert_eq!(thing.line, tile_line(LevelOf::Program));
    assert_eq!(thing.line, "Experimental. Game louder, voice chat quieter");
}
