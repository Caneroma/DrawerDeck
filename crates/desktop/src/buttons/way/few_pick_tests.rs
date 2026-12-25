use super::*;

fn listed(name: &str, label: &str, there: bool) -> Offered {
    Offered {
        name: name.to_string(),
        port: None,
        label: label.to_string(),
        icon: ":speaker-high".to_string(),
        there,
        long: format!("{label} long name"),
    }
}

fn out(name: &str, label: &str) -> FewOutput {
    FewOutput {
        name: name.to_string(),
        port: None,
        label: label.to_string(),
        icon: ":speaker-high".to_string(),
    }
}

/// The tile is offered only where the PC lists two outputs and two of them are connected now.
#[test]
fn the_tile_is_offered_only_with_two_outputs_and_two_connected() {
    assert!(!offered(&[]), "nothing listed");
    assert!(
        !offered(&[listed("a", "Speakers", true)]),
        "one output is no choice"
    );
    assert!(
        !offered(&[listed("a", "Speakers", true), listed("b", "Headset", false)]),
        "one connected output is no choice either"
    );
    assert!(offered(&[
        listed("a", "Speakers", true),
        listed("b", "Headset", true)
    ]));
}

/// A new button starts with the connected outputs only, in the PC's order, at most four.
#[test]
fn a_new_button_starts_with_the_connected_outputs_at_most_four() {
    let listing = [
        listed("a", "Speakers", true),
        listed("b", "Headset", false),
        listed("c", "TV", true),
        listed("d", "Screen", true),
        listed("e", "Bluetooth", true),
        listed("f", "Dock", true),
    ];
    let names: Vec<String> = first(&listing).into_iter().map(|o| o.name).collect();
    assert_eq!(names, ["a", "c", "d", "e"]);
}

/// The connected outputs are rows; a stored output the PC does not list now is a row that is
/// not there. An output that is not connected and not chosen is no row: it appears when plugged in.
#[test]
fn the_rows_hold_the_connected_outputs_and_a_stored_one_that_is_gone() {
    let listing = [listed("a", "Speakers", true), listed("b", "Headset", false)];
    let stored = vec![out("a", "Speakers"), out("gone", "Old card")];
    let rows = rows(&listing, &stored);
    let shape: Vec<(&str, bool, bool)> = rows
        .iter()
        .map(|row| (row.name.as_str(), row.on, row.there))
        .collect();
    assert_eq!(shape, [("a", true, true), ("gone", true, false)]);
}

/// An output that is plugged in while "Which ones" is shown is a row, off, ready to be turned on.
#[test]
fn an_output_plugged_in_appears_as_a_row_that_is_off() {
    let before = [listed("a", "Speakers", true), listed("b", "Headset", false)];
    assert!(
        rows(&before, &[out("a", "Speakers")])
            .iter()
            .all(|row| row.name != "b")
    );
    let after = [listed("a", "Speakers", true), listed("b", "Headset", true)];
    let row = rows(&after, &[out("a", "Speakers")])
        .into_iter()
        .find(|row| row.name == "b")
        .expect("the headset is a row");
    assert!(!row.on && row.there);
}

/// Turning an output on or off keeps the PC's order; two are kept at least, four at most.
#[test]
fn a_switch_keeps_the_order_and_two_to_four_on() {
    let listing = [
        listed("a", "Speakers", true),
        listed("b", "Headset", true),
        listed("c", "TV", true),
    ];
    let mut outputs = vec![out("a", "Speakers"), out("b", "Headset")];
    switch(&mut outputs, &listing, "c", None, true).expect("a third one");
    let names: Vec<&str> = outputs.iter().map(|o| o.name.as_str()).collect();
    assert_eq!(names, ["a", "b", "c"]);
    switch(&mut outputs, &listing, "a", None, false).expect("two stay");
    assert_eq!(
        switch(&mut outputs, &listing, "b", None, false),
        Err(TWO_AT_LEAST),
        "two outputs at least"
    );
}

/// A fifth output is refused: four at most.
#[test]
fn a_fifth_output_is_refused() {
    let listing: Vec<Offered> = (0..5)
        .map(|n| listed(&format!("s{n}"), &format!("Out {n}"), true))
        .collect();
    let mut outputs: Vec<FewOutput> = listing[..4]
        .iter()
        .map(|o| out(&o.name, &o.label))
        .collect();
    assert_eq!(
        switch(&mut outputs, &listing, "s4", None, true),
        Err(FOUR_AT_MOST)
    );
    assert_eq!(outputs.len(), 4, "nothing changed");
}

/// An output that is not connected now is not turned on (it is no row); one chosen before stays
/// on, dimmed, and goes from the list when it is turned off.
#[test]
fn a_chosen_output_that_is_not_connected_stays_and_a_plain_one_is_not_turned_on() {
    let listing = [
        listed("a", "Speakers", true),
        listed("b", "Headset", true),
        listed("c", "TV", false),
    ];
    let mut outputs = vec![out("a", "Speakers"), out("b", "Headset"), out("c", "TV")];
    let shown = rows(&listing, &outputs);
    assert!(
        shown
            .iter()
            .any(|row| row.name == "c" && row.on && !row.there)
    );
    switch(&mut outputs, &listing, "c", None, false).expect("two stay");
    assert!(rows(&listing, &outputs).iter().all(|row| row.name != "c"));
    assert_eq!(
        switch(&mut outputs, &listing, "c", None, true),
        Err("This output is not listed."),
        "an output that is not connected is no row to turn on"
    );
}

/// Labels are compared as the host compares them: Unicode case folding, so "é" is the label of "É".
#[test]
fn a_label_that_differs_only_in_unicode_case_is_the_same_label() {
    let mut outputs = vec![out("a", "Écouteurs"), out("b", "Headset")];
    assert_eq!(
        rename(&mut outputs, "b", None, "écouteurs"),
        Err(LABEL_SAME)
    );
    assert_eq!(
        unique("ÉCOUTEURS", &["écouteurs".to_string()]),
        "ÉCOUTEURS 2"
    );
}

/// A label is never empty, never longer than 14 characters, and never the same as another output's.
#[test]
fn a_label_is_one_to_fourteen_characters_and_never_the_same_twice() {
    let mut outputs = vec![out("a", "Speakers"), out("b", "Headset")];
    assert_eq!(rename(&mut outputs, "a", None, "   "), Err(LABEL_EMPTY));
    assert_eq!(
        rename(&mut outputs, "a", None, "123456789012345"),
        Err(LABEL_LONG),
        "fifteen characters"
    );
    assert_eq!(
        rename(&mut outputs, "a", None, " headset "),
        Err(LABEL_SAME),
        "the same word, whatever its case or spaces"
    );
    rename(&mut outputs, "a", None, " 12345678901234 ").expect("fourteen is kept");
    assert_eq!(outputs[0].label, "12345678901234");
}

/// Two outputs that share a word get a number after the second, and the label still fits in 14 characters.
#[test]
fn a_shared_label_gets_a_number_and_still_fits() {
    let taken = vec!["Speakers".to_string(), "Built-in audio 1".to_string()];
    assert_eq!(unique("Headset", &taken), "Headset");
    assert_eq!(unique("Speakers", &taken), "Speakers 2");
    let long = unique("Built-in audio", &["Built-in audio".to_string()]);
    assert_eq!(long, "Built-in aud 2");
    assert!(long.chars().count() <= 14);
}

/// The line that says what a press does names the outputs.
#[test]
fn the_sentence_names_the_outputs_in_order() {
    let two = vec![out("a", "Speakers"), out("b", "Headset")];
    assert_eq!(
        sentence_text(&two),
        "Tap to switch between Speakers and Headset."
    );
    let three = vec![out("a", "Speakers"), out("b", "Headset"), out("c", "TV")];
    assert_eq!(
        sentence_text(&three),
        "Tap to switch between Speakers, Headset and TV."
    );
}

/// Outputs of the listing that are not connected are never turned on by the start.
#[test]
fn nothing_is_chosen_for_the_person_except_the_connected_outputs() {
    let listing = [
        listed("a", "Speakers", true),
        listed("b", "Headset", false),
        listed("c", "TV", true),
    ];
    let start = first(&listing);
    assert!(start.iter().all(|o| o.name != "b"));
}

/// A name is changed in its own field: the edit belongs to one button, and only what the
/// person typed into it may rename an output. Nothing else of another button changes.
#[test]
fn a_name_edit_is_stored_only_for_its_own_button_and_only_when_typed() {
    let mut mine = vec![out("a", "Speakers"), out("b", "Headset")];
    let mut edit = NameEdit::begin("first", &mine[1]);
    assert_eq!(
        commit(&mut edit, "first", &mut mine),
        Ended::Unchanged,
        "nothing typed: nothing stored"
    );
    assert_eq!(mine[1].label, "Headset");

    edit.text = "Cans".into();
    edit.typed = true;
    assert_eq!(
        commit(&mut edit, "second", &mut mine),
        Ended::Unchanged,
        "another button's edit"
    );
    assert_eq!(mine[1].label, "Headset", "the other button is not renamed");

    assert_eq!(commit(&mut edit, "first", &mut mine), Ended::Stored);
    assert_eq!(mine[1].label, "Cans");
}

/// A refused name stays in the field, with why; the output keeps its old name.
#[test]
fn a_refused_name_stays_in_the_field_and_says_why() {
    let mut outputs = vec![out("a", "Écouteurs"), out("b", "Headset")];
    let mut edit = NameEdit::begin("made", &outputs[1]);
    edit.text = "écouteurs".into();
    edit.typed = true;
    assert_eq!(commit(&mut edit, "made", &mut outputs), Ended::Refused);
    assert_eq!(edit.refused, Some(LABEL_SAME));
    assert_eq!(edit.text, "écouteurs", "the text stays in the field");
    assert_eq!(outputs[1].label, "Headset");
}
