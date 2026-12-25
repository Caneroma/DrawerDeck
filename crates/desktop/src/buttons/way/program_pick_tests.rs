use super::*;

fn program(name: &str) -> Program {
    Program {
        name: name.into(),
        ..Program::default()
    }
}

fn names(list: &[Program], places: &[usize]) -> Vec<String> {
    places.iter().map(|at| list[*at].name.clone()).collect()
}

/// The programs using the mic come first, then the ones open, then all the others
/// from A to Z; a program is listed once, in the first list it fits.
#[test]
fn the_mic_users_come_first_then_the_open_then_all_from_a_to_z() {
    let list = [
        program("Chrome"),
        program("Discord"),
        program("Calendar"),
        program("Spotify"),
        program("Mail"),
    ];
    let (mic, open, all) = sections(&list, &[1], &[3, 1]);
    assert_eq!(names(&list, &mic), ["Discord"]);
    assert_eq!(names(&list, &open), ["Spotify"]);
    assert_eq!(names(&list, &all), ["Calendar", "Chrome", "Mail"]);
}

/// Places that the list does not have are left out, and nothing is listed twice.
#[test]
fn places_the_list_does_not_have_are_left_out() {
    let list = [program("Mail"), program("Calendar")];
    let (mic, open, all) = sections(&list, &[7], &[7, 0]);
    assert!(mic.is_empty());
    assert_eq!(names(&list, &open), ["Mail"]);
    assert_eq!(names(&list, &all), ["Calendar"]);
}

/// With nothing typed, every program is listed from A to Z, whatever its place in the list.
#[test]
fn with_nothing_typed_every_program_is_listed_from_a_to_z() {
    let list = vec![program("Zeta"), program("alpha"), program("Beta")];
    assert_eq!(
        names(&list, &programs_for(&list, "")),
        ["alpha", "Beta", "Zeta"]
    );
    assert_eq!(
        names(&list, &programs_for(&list, "   ")),
        ["alpha", "Beta", "Zeta"]
    );
}

/// A name that begins with what is typed comes before a word of a name that does.
#[test]
fn a_search_finds_the_name_that_begins_with_it_before_a_later_word() {
    let list = vec![
        program("Sample Plan"),
        program("Calendar"),
        program("Planner"),
    ];
    assert_eq!(
        names(&list, &programs_for(&list, "plan")),
        ["Planner", "Sample Plan"]
    );
}

/// A search that finds nothing lists nothing: the page then says so.
#[test]
fn a_search_that_finds_nothing_lists_nothing() {
    let list = vec![program("Calendar")];
    assert!(programs_for(&list, "zzz").is_empty());
}
