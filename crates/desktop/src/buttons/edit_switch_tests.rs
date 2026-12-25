//! The line under "Show on and off": the way the button knows it, or that it
//! remembers its last press.

use super::*;
use crate::macros::model::MacroForm;

#[test]
fn a_switch_that_knows_its_way_says_it_knows_it_by_that_way() {
    let mut form = MacroForm::default();
    switch_form::set_way(&mut form, 2);
    assert_eq!(
        switch_line(&form, &[]),
        "It knows it by: the program you chose is running."
    );
    switch_form::set_way(&mut form, 4);
    assert_eq!(switch_line(&form, &[]), "It knows it by: your own check.");
}

#[test]
fn a_switch_that_remembers_its_last_press_or_knows_no_way_says_so() {
    let mut form = MacroForm::default();
    switch_form::set_way(&mut form, 5);
    assert_eq!(switch_line(&form, &[]), "It remembers your last press.");
    assert_eq!(
        switch_line(&MacroForm::default(), &[]),
        "It remembers your last press."
    );
}
