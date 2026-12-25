use super::*;
use crate::buttons::choices::Choice;
use crate::macros::colour::SWATCHES;
use crate::macros::model::MacroForm;

fn way() -> Way {
    Way::open(Field::default(), Search::with_folders(Vec::new()))
}

#[test]
fn the_way_opens_on_what_should_the_button_do_with_nothing_made() {
    let way = way();
    assert_eq!(way.page(), &Page::What);
    assert_eq!(way.depth(), 1);
    assert!(way.made.is_none());
    assert_eq!(way.tab, Tab::Programs);
    assert!(!way.backwards);
}

#[test]
fn forward_goes_on_to_the_page_and_the_page_before_stays_for_back() {
    let mut way = way();
    way.forward(Page::Open);
    assert_eq!(way.page(), &Page::Open);
    assert_eq!(way.depth(), 2);
    assert!(!way.backwards);
}

#[test]
fn back_goes_to_the_page_before_and_says_the_page_comes_from_the_left() {
    let mut way = way();
    way.forward(Page::Open);
    assert_eq!(way.back(), Backed::Moved);
    assert_eq!(way.page(), &Page::What);
    assert_eq!(way.depth(), 1);
    assert!(way.backwards);
}

#[test]
fn back_on_the_first_page_closes_and_changes_nothing() {
    let mut way = way();
    way.field.query = "discord".into();
    assert_eq!(way.back(), Backed::Closes);
    assert_eq!(way.page(), &Page::What);
    assert_eq!(way.depth(), 1);
    assert_eq!(
        way.field.query, "discord",
        "the typing is not thrown away by Esc"
    );
    assert!(!way.backwards);
}

#[test]
fn a_forward_after_a_back_turns_the_slide_round_again() {
    let mut way = way();
    way.forward(Page::Open);
    way.back();
    way.forward(Page::Script);
    assert!(!way.backwards);
    assert_eq!(way.page(), &Page::Script);
}

#[test]
fn going_back_keeps_the_typing_of_the_first_page() {
    let mut way = way();
    way.field.query = "chrome".into();
    way.forward(Page::Open);
    way.back();
    assert_eq!(way.field.query, "chrome");
}

#[test]
fn choosing_makes_the_button_as_far_as_the_way_has_got() {
    let mut way = way();
    let form = MacroForm::default();
    way.choose(Choice::Program, form.clone());
    let made = way.made.as_ref().expect("a made button");
    assert_eq!(made.choice, Choice::Program);
    assert_eq!(made.form, form);
}

#[test]
fn closing_in_the_middle_leaves_no_made_button_behind() {
    // A way that is left after a page was gone forward to and a tab changed,
    // before anything was chosen, has made nothing: dropping it stores nothing.
    let mut way = way();
    way.forward(Page::Open);
    way.tab = Tab::Folders;
    assert!(way.made.is_none());
    drop(way);
}

#[test]
fn the_last_choice_made_is_the_one_kept() {
    let mut way = way();
    way.choose(Choice::Program, MacroForm::default());
    way.choose(Choice::Website, MacroForm::default());
    assert_eq!(way.made.as_ref().map(|m| m.choice), Some(Choice::Website));
}

#[test]
fn the_third_page_of_a_made_button_is_the_last_page_and_back_from_it_forgets_the_made_button() {
    // "This is your button" is reached from the choice; Back from it goes to the
    // page before and nothing made is kept, as the way has not added it.
    let mut way = way();
    way.forward(Page::Open);
    way.choose(Choice::Program, MacroForm::default());
    way.forward(Page::Last);
    assert_eq!(way.page(), &Page::Last);
    assert_eq!(way.back(), Backed::Moved);
    assert_eq!(way.page(), &Page::Open);
    assert!(way.made.is_none());
}

#[test]
fn choosing_a_picture_goes_back_to_the_last_page_and_keeps_the_made_button() {
    // "Choose a picture" is opened from the last page; its Back returns there
    // with the button as it was.
    let mut way = way();
    way.choose(Choice::Website, MacroForm::default());
    way.forward(Page::Last);
    way.forward(Page::Pictures);
    assert_eq!(way.back(), Backed::Moved);
    assert_eq!(way.page(), &Page::Last);
    assert!(way.made.is_some());
}

#[test]
fn the_first_picture_a_made_button_has_is_kept_as_its_base() {
    // The picture row starts with the one the button has, then the one the way gave it.
    let mut way = way();
    let form = MacroForm {
        icon: ":discord-logo".into(),
        ..MacroForm::default()
    };
    way.choose(Choice::Program, form);
    let made = way.made.as_ref().expect("a made button");
    assert_eq!(made.base, "discord-logo");
    assert!(!made.nameless, "a program is named by its own name");
}

/// The three dots show the step of the page: the last page is the third step
/// however short the way there was, and the first page is the first.
#[test]
fn the_three_dots_show_the_step_of_the_page_not_the_depth_of_the_way() {
    let mut way = way();
    assert_eq!(way.step(), 1);
    way.forward(Page::Last);
    assert_eq!(way.depth(), 2);
    assert_eq!(way.step(), 3, "a short way still ends on the third step");
    way.back();
    way.forward(Page::Keys {
        only: None,
        then: None,
    });
    assert_eq!(way.step(), 2);
    way.forward(Page::Pictures);
    assert_eq!(way.step(), 3, "all pictures is the third step");
}

/// A button that is named already reaches its last page with the keyboard on
/// "Add to my deck", so that Enter adds it; a button that needs a name puts the
/// keyboard in the name field instead.
#[test]
fn a_named_button_that_reaches_the_last_page_has_the_keyboard_on_add() {
    let mut named = way();
    let form = MacroForm {
        label: "Video site".into(),
        ..MacroForm::default()
    };
    named.choose(Choice::Website, form);
    named.forward(Page::Last);
    assert!(named.focus_add, "Add to my deck takes the keyboard");
    assert!(!named.name_focus);

    let mut nameless = way();
    nameless.choose(Choice::Keys, MacroForm::default());
    nameless.forward(Page::Last);
    assert!(!nameless.focus_add, "the name field has it instead");
    assert!(nameless.name_focus);
}

/// A stored website, as the column has it, for a Change.
fn stored_website() -> change::Change {
    change::Change {
        item: crate::buttons::model::Item::Stored("shop".into()),
        choice: Choice::Website,
        form: MacroForm {
            id: "shop".into(),
            label: "Shop".into(),
            icon: ":globe".into(),
            kind: deck_host::macros::registry::MacroKind::Url,
            url: "https://shop.example".into(),
            ..MacroForm::default()
        },
    }
}

#[test]
fn change_opens_at_the_page_of_the_kind_with_the_way_behind_it_and_the_button_as_it_is() {
    let way = Way::changing(
        stored_website(),
        Field::default(),
        Search::with_folders(Vec::new()),
    );
    assert_eq!(way.page(), &Page::Open);
    assert_eq!(
        way.depth(),
        2,
        "What should your button do? is the page Back goes to"
    );
    assert_eq!(way.tab, Tab::Websites, "a website is changed on its tab");
    assert_eq!(
        way.field.query, "https://shop.example",
        "its address is in the field"
    );
    assert!(
        way.select_field,
        "the address is selected, to be typed over"
    );
    assert_eq!(
        way.made.as_ref().map(|made| made.choice),
        Some(Choice::Website)
    );
    assert!(way.change.is_some());
    assert_eq!(way.step(), 2, "a change is the second step");
}

#[test]
fn change_starts_a_script_with_its_text_and_keys_with_the_keys_it_has() {
    let mut script = stored_website();
    script.choice = Choice::Script;
    script.form.kind = deck_host::macros::registry::MacroKind::Script;
    script.form.script = "echo hi".into();
    let way = Way::changing(script, Field::default(), Search::with_folders(Vec::new()));
    assert_eq!(way.page(), &Page::Script);
    assert_eq!(way.script, "echo hi");

    let mut keys = stored_website();
    keys.choice = Choice::Keys;
    keys.form.kind = deck_host::macros::registry::MacroKind::Hotkey;
    keys.form.chord = vec!["ctrl".into(), "k".into()];
    let way = Way::changing(keys, Field::default(), Search::with_folders(Vec::new()));
    assert_eq!(
        way.page(),
        &Page::Keys {
            only: None,
            then: None,
        }
    );
    assert_eq!(way.keys.keys(), &["ctrl".to_string(), "k".to_string()][..]);
    assert!(way.keys.is_listening(), "the page listens at once");
    assert!(
        !way.keys.recorded(),
        "the keys it has are shown until a key is pressed, and Use these keys is not there yet"
    );
}

#[test]
fn back_from_a_changed_page_goes_to_what_should_your_button_do() {
    let mut way = Way::changing(
        stored_website(),
        Field::default(),
        Search::with_folders(Vec::new()),
    );
    assert_eq!(way.back(), Backed::Moved);
    assert_eq!(
        way.page(),
        &Page::What,
        "a button can become something else"
    );
    assert!(
        way.change.is_some(),
        "the change is still open on the first page"
    );
}

/// "Two buttons": the colour chosen on the last page is the colour of both buttons,
/// and the name and the picture are the shown button's only.
#[test]
fn a_colour_chosen_for_two_buttons_holds_for_both_and_a_name_or_picture_for_the_shown_one() {
    let mut way = way();
    let louder = MacroForm {
        label: "Louder".into(),
        icon: ":speaker-high".into(),
        colour: "#52CDEB".into(),
        ..MacroForm::default()
    };
    let quieter = MacroForm {
        label: "Quieter".into(),
        icon: ":speaker-high".into(),
        colour: "#52CDEB".into(),
        ..MacroForm::default()
    };
    way.choose(Choice::Volume, louder);
    way.also = Some(Made::new(Choice::Volume, quieter));
    way.set_colour(SWATCHES[5]);
    assert_eq!(way.made.as_ref().expect("made").form.colour, SWATCHES[5]);
    let second = &way.also.as_ref().expect("the second button").form;
    assert_eq!(second.colour, SWATCHES[5], "the colour holds for both");
    assert_eq!(second.label, "Quieter", "the name is the second's own");
    assert_eq!(second.icon, ":speaker-high", "and its picture too");
}
