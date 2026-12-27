//! Tests of `controls.rs`: what a control shows, what it sends, and what a key does on it.

use super::*;
use deck_host::macros::MacroRegistry;
use deck_protocol::MacroState;

fn def(toml: &str) -> MacroDefinition {
    MacroRegistry::from_toml(toml)
        .expect("valid button")
        .macros()[0]
        .clone()
}

#[test]
fn a_level_is_a_wheel_or_a_slider_and_keys_are_a_blind_wheel() {
    let wheel = def(
        "[[macros]]\nid = \"w\"\nlabel = \"Volume\"\nkind = \"level\"\n\n[macros.level]\nof = \"pc\"\nhow = \"wheel\"\n",
    );
    assert_eq!(kind_of(&wheel), Some(Kind::Wheel { blind: false }));
    let slider = def(
        "[[macros]]\nid = \"s\"\nlabel = \"Light\"\nkind = \"level\"\n\n[macros.level]\nof = \"light\"\nhow = \"slider\"\n",
    );
    assert_eq!(kind_of(&slider), Some(Kind::Slider));
    let keys = def(
        "[[macros]]\nid = \"k\"\nlabel = \"Zoom\"\nkind = \"level\"\n\n[macros.level]\nof = \"keys\"\nhow = \"wheel\"\nright = [\"right\"]\nleft = [\"left\"]\n",
    );
    assert_eq!(kind_of(&keys), Some(Kind::Wheel { blind: true }));
}

#[test]
fn one_of_a_few_is_a_control_of_its_outputs_and_a_button_is_none() {
    let few = def(
        "[[macros]]\nid = \"f\"\nlabel = \"Output\"\nkind = \"few\"\n\n[macros.few]\noutputs = [{ name = \"a\", label = \"Speakers\" }, { name = \"b\", label = \"Headset\" }, { name = \"c\", label = \"TV\" }]\n",
    );
    assert_eq!(kind_of(&few), Some(Kind::Few(3)));
    let button =
        def("[[macros]]\nid = \"b\"\nlabel = \"Mic\"\nkind = \"command\"\ncommand = \"true\"\n");
    assert_eq!(kind_of(&button), None);
}

fn state(state: SwitchState, value: Option<f64>) -> MacroState {
    MacroState {
        macro_id: "level".into(),
        state: state as i32,
        since_ms: 0,
        closed_at_ms: 0,
        opening: false,
        value,
        chosen: None,
        gone: Vec::new(),
        closed_by_link: false,
        info: None,
    }
}

fn few(chosen: Option<u32>, gone: &[u32], default_known: bool) -> MacroState {
    MacroState {
        macro_id: "few".into(),
        state: if default_known {
            SwitchState::On
        } else {
            SwitchState::Unknown
        } as i32,
        since_ms: 0,
        closed_at_ms: 0,
        opening: false,
        value: None,
        chosen,
        gone: gone.to_vec(),
        closed_by_link: false,
        info: None,
    }
}

#[test]
fn enter_gives_the_keys_to_a_control_and_escape_takes_them_back() {
    assert_eq!(key_route(false, false, Key::Enter, true), KeyRoute::Take);
    assert_eq!(
        key_route(false, false, Key::Enter, false),
        KeyRoute::Deck,
        "with Shift it is the deck's"
    );
    assert_eq!(key_route(false, true, Key::Escape, true), KeyRoute::Give);
    assert_eq!(key_route(false, false, Key::Escape, true), KeyRoute::Deck);
}

#[test]
fn while_a_control_has_the_keys_its_arrows_and_page_keys_are_its_own() {
    for key in [
        Key::ArrowLeft,
        Key::ArrowRight,
        Key::ArrowUp,
        Key::ArrowDown,
        Key::PageUp,
        Key::PageDown,
        Key::Home,
        Key::End,
    ] {
        assert_eq!(
            key_route(false, true, key, true),
            KeyRoute::Control,
            "{key:?}"
        );
    }
    assert_eq!(
        key_route(false, true, Key::Enter, true),
        KeyRoute::Deck,
        "Enter is the deck's again"
    );
    assert_eq!(
        key_route(false, false, Key::ArrowRight, true),
        KeyRoute::Deck,
        "without the keys, the arrows move through the deck"
    );
}

#[test]
fn a_wheel_takes_a_step_for_each_arrow_key_pressed() {
    assert_eq!(wheel_key_steps(&[Key::ArrowRight]), 1);
    assert_eq!(wheel_key_steps(&[Key::ArrowUp]), 1);
    assert_eq!(wheel_key_steps(&[Key::ArrowLeft]), -1);
    assert_eq!(wheel_key_steps(&[Key::ArrowDown]), -1);
    assert_eq!(
        wheel_key_steps(&[Key::ArrowRight, Key::ArrowRight, Key::ArrowLeft]),
        1
    );
    assert_eq!(wheel_key_steps(&[Key::Enter]), 0);
    assert_eq!(wheel_key_steps(&[]), 0);
}

#[test]
fn a_slider_moves_by_the_arrows_by_a_fifth_on_the_page_keys_and_to_the_ends_on_home_and_end() {
    assert_eq!(slider_key(Key::ArrowRight), Some(Nudge::Small(1)));
    assert_eq!(slider_key(Key::ArrowDown), Some(Nudge::Small(-1)));
    assert_eq!(slider_key(Key::PageUp), Some(Nudge::Page(1)));
    assert_eq!(slider_key(Key::PageDown), Some(Nudge::Page(-1)));
    assert_eq!(slider_key(Key::Home), Some(Nudge::Home));
    assert_eq!(slider_key(Key::End), Some(Nudge::End));
    assert_eq!(slider_key(Key::Enter), None);
}

#[test]
fn one_of_a_few_moves_to_the_next_or_the_one_before_and_stops_at_the_ends() {
    assert_eq!(few_key_choice(Some(1), 3, Key::ArrowRight), Some(2));
    assert_eq!(few_key_choice(Some(2), 3, Key::ArrowDown), Some(3));
    assert_eq!(
        few_key_choice(Some(3), 3, Key::ArrowRight),
        Some(3),
        "the last stays"
    );
    assert_eq!(few_key_choice(Some(2), 3, Key::ArrowLeft), Some(1));
    assert_eq!(
        few_key_choice(Some(1), 3, Key::ArrowUp),
        Some(1),
        "the first stays"
    );
    assert_eq!(
        few_key_choice(None, 3, Key::ArrowRight),
        Some(1),
        "none chosen: the first"
    );
    assert_eq!(few_key_choice(Some(1), 3, Key::Enter), None);
}

#[test]
fn nothing_read_yet_is_pending_and_claims_nothing() {
    assert_eq!(level_shown(None), Shown::Pending);
    assert_eq!(Shown::Pending.word(), None, "no word for a state not known");
}

#[test]
fn a_reading_with_a_number_is_a_level_and_is_clamped() {
    assert_eq!(
        level_shown(Some(&state(SwitchState::On, Some(0.7)))),
        Shown::Level(0.7)
    );
    assert_eq!(
        level_shown(Some(&state(SwitchState::On, Some(1.4)))),
        Shown::Level(1.0)
    );
    assert_eq!(
        level_shown(Some(&state(SwitchState::On, Some(-0.2)))),
        Shown::Level(0.0)
    );
}

#[test]
fn off_is_not_playing_and_unknown_is_not_here_and_on_without_a_number_cannot_be_read() {
    assert_eq!(
        level_shown(Some(&state(SwitchState::Off, None))),
        Shown::NotPlaying
    );
    assert_eq!(Shown::NotPlaying.word(), Some("Not playing"));
    assert_eq!(
        level_shown(Some(&state(SwitchState::Unknown, None))),
        Shown::NotHere
    );
    assert_eq!(Shown::NotHere.word(), Some("Not here"));
    assert_eq!(
        level_shown(Some(&state(SwitchState::On, None))),
        Shown::Unreadable
    );
    assert_eq!(
        Shown::Unreadable.word(),
        None,
        "an ON with no number is not claimed: no word"
    );
}

#[test]
fn a_wheel_of_keys_shows_no_number_and_no_word() {
    assert_eq!(Shown::Blind.word(), None);
}

#[test]
fn while_a_finger_is_on_it_or_a_change_is_with_the_pc_the_pc_does_not_move_it() {
    let from_pc = Shown::Level(0.2);
    assert_eq!(showing(true, false, 0.6, from_pc), Shown::Level(0.6));
    assert_eq!(showing(false, true, 0.6, from_pc), Shown::Level(0.6));
    assert_eq!(
        showing(false, false, 0.6, from_pc),
        from_pc,
        "after it, the PC's value"
    );
}

#[test]
fn the_sender_keeps_one_send_at_a_time_and_the_newest_value_always_arrives() {
    let mut sender = Sender::default();
    assert_eq!(sender.offer(Send::Level(0.1)), Some(Send::Level(0.1)));
    assert!(sender.sending());
    assert_eq!(
        sender.offer(Send::Level(0.2)),
        None,
        "one is with the PC: this one waits"
    );
    assert_eq!(
        sender.offer(Send::Level(0.3)),
        None,
        "the waiting one is replaced"
    );
    assert_eq!(
        sender.answered(),
        Some(Send::Level(0.3)),
        "the newest goes next"
    );
    assert!(sender.sending());
    assert_eq!(sender.answered(), None, "nothing waits: the sender is idle");
    assert!(!sender.sending());
    assert_eq!(sender.offer(Send::Level(0.4)), Some(Send::Level(0.4)));
}

#[test]
fn steps_of_a_wheel_of_keys_add_up_while_they_wait_and_none_is_lost() {
    let mut sender = Sender::default();
    assert_eq!(sender.offer(Send::Steps(2)), Some(Send::Steps(2)));
    assert_eq!(sender.offer(Send::Steps(3)), None);
    assert_eq!(sender.offer(Send::Steps(-1)), None);
    assert_eq!(sender.answered(), Some(Send::Steps(2)));
}

#[test]
fn a_choice_replaces_the_one_waiting() {
    let mut sender = Sender::default();
    assert_eq!(sender.offer(Send::Choice(1)), Some(Send::Choice(1)));
    assert_eq!(sender.offer(Send::Choice(3)), None);
    assert_eq!(sender.answered(), Some(Send::Choice(3)));
}

#[test]
fn a_failure_is_said_in_two_words_at_most() {
    for error in [
        LevelError::NotPlaying,
        LevelError::NotThere,
        LevelError::Failed,
        LevelError::Invalid("x"),
    ] {
        let words = failure_words(&error, false);
        assert!(
            !words.is_empty() && words.split_whitespace().count() <= 2,
            "{words:?}"
        );
    }
    assert_eq!(failure_words(&LevelError::NotPlaying, false), "Not playing");
    assert_eq!(failure_words(&LevelError::NotThere, false), "Not here");
}

#[test]
fn a_drag_across_the_whole_wheel_is_the_whole_range_and_it_is_clamped_by_the_caller() {
    assert!((wheel_after_drag(0.0, WHEEL_SPAN_PX) - 1.0).abs() < 1e-9);
    assert!((wheel_after_drag(0.5, -WHEEL_SPAN_PX / 2.0) - 0.0).abs() < 1e-9);
    assert!((wheel_after(0.5, 3) - 0.56).abs() < 1e-9);
    assert!((wheel_after(0.5, -2) - 0.46).abs() < 1e-9);
}

#[test]
fn the_slider_follows_the_pointer_and_its_keys_move_it_in_steps() {
    // A knob 26 points wide on a track of 226: the middle of the knob is at the pointer.
    assert!((slider_at(13.0, 226.0, 26.0) - 0.0).abs() < 1e-9);
    assert!((slider_at(213.0, 226.0, 26.0) - 1.0).abs() < 1e-9);
    assert!((slider_at(113.0, 226.0, 26.0) - 0.5).abs() < 1e-9);
    assert!((slider_after(0.5, Nudge::Small(1)) - 0.55).abs() < 1e-9);
    assert!((slider_after(0.5, Nudge::Page(-1)) - 0.3).abs() < 1e-9);
    assert_eq!(slider_after(0.9, Nudge::End), 1.0);
    assert_eq!(slider_after(0.1, Nudge::Home), 0.0);
    assert_eq!(
        slider_after(0.98, Nudge::Small(1)),
        1.0,
        "kept between 0 and 1"
    );
}

#[test]
fn a_wheel_of_keys_takes_a_step_every_seven_points_and_keeps_what_is_left() {
    assert_eq!(steps_after_drag(0.0, 20.0), (2, 6.0));
    assert_eq!(steps_after_drag(6.0, 1.0), (1, 0.0));
    assert_eq!(steps_after_drag(0.0, -15.0), (-2, -1.0));
    assert_eq!(steps_after_drag(0.0, 3.0), (0, 3.0));
}

#[test]
fn each_notch_of_the_mouse_wheel_is_one_step_and_the_rest_waits() {
    assert_eq!(steps_after_notches(0.0, NOTCH), (1, 0.0));
    assert_eq!(steps_after_notches(0.0, -2.0 * NOTCH), (-2, 0.0));
    assert_eq!(steps_after_notches(0.0, 10.0), (0, 10.0));
    assert_eq!(steps_after_notches(40.0, 10.0), (1, 0.0));
}

#[test]
fn one_of_a_few_lights_the_chosen_output_and_nothing_when_the_default_is_another() {
    let reading = few(Some(2), &[], true);
    assert!(output_lit(Some(&reading), 2));
    assert!(!output_lit(Some(&reading), 1));
    let other = few(None, &[], true);
    assert!(
        !output_lit(Some(&other), 1),
        "another output is in use: nothing is lit"
    );
    assert!(!output_lit(None, 1), "nothing read: nothing is lit");
}

#[test]
fn an_output_that_is_not_there_cannot_be_chosen() {
    let reading = few(Some(1), &[3], true);
    assert!(!output_can_choose(Some(&reading), 3));
    assert!(output_can_choose(Some(&reading), 2));
    assert!(
        output_can_choose(None, 3),
        "not known is not claimed as gone"
    );
}

#[test]
fn a_failure_on_a_wheel_or_slider_says_the_phones_words() {
    assert_eq!(failure_words(&LevelError::NotPlaying, false), "Not playing");
    assert_eq!(failure_words(&LevelError::NotThere, false), "Not here");
    assert_eq!(failure_words(&LevelError::Failed, false), "Went wrong");
    assert_eq!(
        failure_words(&LevelError::Invalid("x"), false),
        "Went wrong"
    );
}

#[test]
fn a_failure_on_one_of_a_few_says_not_connected_for_an_output_that_is_not_there() {
    assert_eq!(failure_words(&LevelError::NotThere, true), "Not connected");
    assert_eq!(failure_words(&LevelError::NotPlaying, true), "Not playing");
    assert_eq!(failure_words(&LevelError::Failed, true), "Went wrong");
}

#[test]
fn a_state_word_is_soft_grey_and_a_failure_is_coral_and_nothing_else_is_coloured() {
    assert_eq!(word_style(Shown::NotPlaying, false), WordStyle::Soft);
    assert_eq!(word_style(Shown::NotHere, false), WordStyle::Soft);
    assert_eq!(
        word_style(Shown::Level(0.5), true),
        WordStyle::Bad,
        "a failure, even over a number"
    );
    assert_eq!(
        word_style(Shown::Level(0.5), false),
        WordStyle::Plain,
        "the number is white"
    );
    assert_eq!(word_style(Shown::Unreadable, false), WordStyle::Plain);
    assert_eq!(word_style(Shown::Pending, false), WordStyle::Plain);
}

#[test]
fn a_control_that_is_covered_takes_no_key_at_all() {
    // With the sheet or a menu open the deck's controls are behind it: no key reaches them.
    for key in [Key::Enter, Key::ArrowRight, Key::Escape, Key::PageUp] {
        assert_eq!(
            key_route(true, true, key, true),
            KeyRoute::Deck,
            "{key:?} while covered"
        );
        assert_eq!(
            key_route(true, false, key, true),
            KeyRoute::Deck,
            "{key:?} while covered"
        );
    }
}

#[test]
fn a_scroll_over_a_wheel_turns_that_wheel_when_nothing_covers_the_deck() {
    let mut owner = ScrollOwner::default();
    assert_eq!(
        owner.take(1.0, true, true, Some(Scroller::Wheel(7))),
        Some(Scroller::Wheel(7))
    );
    assert_eq!(
        owner.take(1.1, false, true, Some(Scroller::Wheel(7))),
        Some(Scroller::Wheel(7)),
        "still owned until the scroll ends"
    );
}

#[test]
fn a_scroll_under_a_sheet_or_a_menu_is_nobodys_and_no_wheel_takes_it() {
    // `allowed` is false when a sheet or a menu covers the deck, or the top layer at the pointer is not the deck's.
    let mut owner = ScrollOwner::default();
    assert_eq!(
        owner.take(1.0, true, false, Some(Scroller::Wheel(7))),
        None,
        "sheet or menu open"
    );
    assert_eq!(owner.take(1.1, true, false, Some(Scroller::Wheel(7))), None);
}

#[test]
fn a_scroll_that_began_on_the_tray_keeps_the_tray_when_a_wheel_comes_under_the_pointer() {
    let mut owner = ScrollOwner::default();
    assert_eq!(
        owner.take(1.0, true, true, Some(Scroller::Tray)),
        Some(Scroller::Tray)
    );
    // The deck scrolls on; a wheel comes under the pointer: it does not take the scroll.
    assert_eq!(
        owner.take(1.2, true, true, Some(Scroller::Wheel(7))),
        Some(Scroller::Tray)
    );
    assert_eq!(
        owner.take(1.4, true, true, Some(Scroller::Wheel(7))),
        Some(Scroller::Tray)
    );
}

#[test]
fn three_hundred_milliseconds_without_a_scroll_end_the_owner() {
    let mut owner = ScrollOwner::default();
    owner.take(1.0, true, true, Some(Scroller::Tray));
    assert_eq!(
        owner.take(1.29, false, true, None),
        Some(Scroller::Tray),
        "not yet"
    );
    assert_eq!(
        owner.take(1.31, true, true, Some(Scroller::Wheel(7))),
        Some(Scroller::Wheel(7)),
        "ended: the wheel takes the next one"
    );
}

#[test]
fn a_wheel_takes_only_its_own_scroll() {
    let mut owner = ScrollOwner::default();
    assert_eq!(
        owner.take(1.0, true, true, Some(Scroller::Wheel(7))),
        Some(Scroller::Wheel(7))
    );
    // A scroll that goes on over another wheel (the first one still owns it) is not that wheel's.
    assert_eq!(
        owner.take(1.1, true, true, Some(Scroller::Wheel(9))),
        Some(Scroller::Wheel(7))
    );
}
