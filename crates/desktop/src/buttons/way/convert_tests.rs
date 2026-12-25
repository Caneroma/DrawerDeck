//! Changing a button into a control and back: what a change keeps of the button
//! (the name, picture and colour the person set, and its place) and what it drops
//! (what the new kind does not have: "Ask me first", the keys, the outputs).

use deck_host::levels::few::Offered;
use deck_host::macros::few::FewOutput;
use deck_host::macros::level::{LevelHow, LevelOf};

use super::change::made_form;
use super::few_pick;
use super::level::{self, Pick};
use super::results::{self, BLUE, CORAL, CYAN};
use crate::buttons::choices::{self, Choice};
use crate::macros::model::MacroForm;

fn listed(name: &str, label: &str) -> Offered {
    Offered {
        name: name.to_string(),
        port: None,
        label: label.to_string(),
        icon: ":speaker-high".to_string(),
        there: true,
        long: String::new(),
    }
}

fn two_outputs() -> Vec<FewOutput> {
    few_pick::first(&[listed("a", "Speakers"), listed("b", "Headset")])
}

/// An ordinary keys button the person has named, coloured and asked about.
fn keys_button() -> MacroForm {
    let (mut form, from) = results::blank();
    choices::change(&mut form, &from, Choice::Keys);
    form.id = "keys-1".into();
    form.chord = vec!["ctrl".into(), "v".into()];
    form.label = "Paste it".into();
    form.icon = ":star".into();
    form.colour = CORAL.into();
    form.confirm = true;
    form
}

/// The app's look of a form before the person sets one: its name, picture and colour.
fn filled_of(form: &MacroForm) -> choices::Filled {
    choices::filled(choices::of_form(form), form, None)
}

fn taken_keys(chord: &[&str]) -> MacroForm {
    let (mut form, from) = results::blank();
    choices::change(&mut form, &from, Choice::Keys);
    form.chord = chord.iter().map(|key| key.to_string()).collect();
    form
}

/// An ordinary button becomes one of a few and back: the name, picture and colour stay,
/// "Ask me first" goes, and the outputs go when it is a button again.
#[test]
fn an_ordinary_button_becomes_one_of_a_few_and_back_keeping_its_look() {
    let current = keys_button();
    let few = made_form(
        &current,
        &filled_of(&current),
        &results::few_form(two_outputs()),
        Choice::Few,
    );
    assert_eq!(few.kind, deck_host::macros::registry::MacroKind::Few);
    assert_eq!(few.few.as_ref().map(|spec| spec.outputs.len()), Some(2));
    assert_eq!(
        (few.id.as_str(), few.label.as_str()),
        ("keys-1", "Paste it")
    );
    assert_eq!((few.icon.as_str(), few.colour.as_str()), (":star", CORAL));
    assert!(!few.confirm, "one of a few is never asked first");
    assert!(few.chord.is_empty(), "the keys went with the keys button");

    let back = made_form(
        &few,
        &filled_of(&few),
        &taken_keys(&["ctrl", "c"]),
        Choice::Keys,
    );
    assert_eq!(back.kind, deck_host::macros::registry::MacroKind::Hotkey);
    assert!(
        back.few.is_none(),
        "the outputs go when it is a button again"
    );
    assert_eq!(back.chord, ["ctrl", "c"]);
    assert_eq!(
        (back.label.as_str(), back.icon.as_str()),
        ("Paste it", ":star")
    );
    assert_eq!(back.colour, CORAL);
}

/// One of a few changed to another one keeps the outputs the person has chosen and named.
#[test]
fn one_of_a_few_changed_to_another_keeps_its_outputs() {
    let mut current = results::few_form(two_outputs());
    current.id = "few-1".into();
    if let Some(spec) = current.few.as_mut() {
        spec.outputs[1].label = "Cans".into();
    }
    let kept = made_form(
        &current,
        &filled_of(&current),
        &results::few_form(two_outputs()),
        Choice::Few,
    );
    assert_eq!(kept.few, current.few, "the outputs the person chose stay");
    assert_eq!(kept.id, "few-1");
}

/// A wheel of keys becomes a wheel of this PC's volume: its keys go, its name goes when it
/// was never named (the app's "My wheel" is not the person's), and the PC's look comes.
#[test]
fn a_wheel_of_keys_becomes_the_pc_volume_and_drops_its_keys() {
    let mut current = results::blank_form(Choice::Level);
    current.id = "wheel-1".into();
    current.level = level::wheel_of_keys_form(
        vec!["ctrl".into(), "plus".into()],
        vec!["ctrl".into(), "minus".into()],
    )
    .level;
    current.label = "My wheel".into();
    current.icon = ":faders".into();
    current.colour = BLUE.into();
    let pick: Pick = level::kind_pick(LevelOf::Pc);
    let volume = made_form(
        &current,
        &filled_of(&current),
        &level::form_of(&pick, LevelHow::Wheel),
        Choice::Level,
    );
    let level = volume.level.expect("a level");
    assert_eq!(level.of, LevelOf::Pc);
    assert!(
        level.right.is_empty() && level.left.is_empty(),
        "the keys go"
    );
    assert_eq!(volume.label, "Volume", "a name nobody gave is the new one");
    assert_eq!(volume.icon, ":speaker-high");
    assert_eq!(volume.colour, CYAN);
}

/// A name the person typed stays through a change of control, as it does for a button.
#[test]
fn a_name_the_person_typed_stays_when_a_wheel_of_keys_becomes_a_volume() {
    let mut current = level::wheel_of_keys_form(Vec::new(), Vec::new());
    current.id = "wheel-2".into();
    current.label = "Zoom".into();
    let pick = level::kind_pick(LevelOf::Pc);
    let volume = made_form(
        &current,
        &filled_of(&current),
        &level::form_of(&pick, LevelHow::Wheel),
        Choice::Level,
    );
    assert_eq!(volume.label, "Zoom");
}
