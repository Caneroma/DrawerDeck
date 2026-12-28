use super::*;
use crate::buttons::choices::Choice;
use crate::buttons::way::{Page, find, results};
use deck_host::programs::Program;
use find::Lead;

fn program(name: &str) -> Program {
    Program {
        name: name.into(),
        command: format!("/opt/sample/{}", name.to_lowercase().replace(' ', "-")),
        ..Program::default()
    }
}

fn found(lead: Lead) -> find::Found {
    find::Found {
        picture: find::Picture::Symbol("star"),
        colour: "blue",
        title: "Sample".into(),
        line: String::new(),
        lead,
        inside: None,
    }
}

#[test]
fn a_program_a_website_and_a_folder_are_taken_here_with_their_form() {
    let folder = find::PersonFolder {
        icon: "folder-open",
        colour: "amber",
        path: std::path::PathBuf::from("/home/sample/Stories"),
    };
    let cases = [
        (
            Choice::Program,
            results::program_found(0, &program("Sample Player")),
        ),
        (Choice::Website, results::site_found(&results::SITES[0])),
        (Choice::Folder, results::folder_found(&folder, "Stories")),
    ];
    for (choice, result) in cases {
        let Lead::Form(form) = result.lead.clone() else {
            panic!("{choice:?} is a form");
        };
        match took(result) {
            Taken::Here(taken, taken_form) => {
                assert_eq!(taken, choice);
                assert_eq!(*taken_form, *form);
            }
            Taken::Page(_) | Taken::Connections => panic!("{choice:?} is taken in the way"),
        }
    }
}

#[test]
fn keys_the_sound_and_the_pc_things_are_made_in_the_way_now() {
    for choice in [
        Choice::Keys,
        Choice::Mic,
        Choice::Sound,
        Choice::PlayPause,
        Choice::Next,
        Choice::Previous,
        Choice::Volume,
        Choice::Lock,
        Choice::Sleep,
        Choice::Screenshot,
    ] {
        let form = results::blank_form(choice);
        assert_eq!(
            took(found(Lead::Form(Box::new(form.clone())))),
            Taken::Here(choice, Box::new(form)),
            "{choice:?}"
        );
    }
}

/// A result that leads to a page of the way is followed to it.
#[test]
fn a_result_that_is_a_page_is_followed_to_it() {
    let keys = Page::Keys {
        only: None,
        then: None,
    };
    assert_eq!(took(found(Lead::Page(keys.clone()))), Taken::Page(keys));
    assert_eq!(
        took(found(Lead::Page(Page::Script))),
        Taken::Page(Page::Script)
    );
}

#[test]
fn a_website_typed_as_a_name_is_guessed_as_its_address() {
    assert_eq!(guess_address("Sample Site"), "samplesite.com");
    assert_eq!(guess_address("  Video  "), "video.com");
    assert_eq!(guess_address(""), ".com");
}

#[test]
fn the_programs_open_now_come_first_then_all_the_others_from_a_to_z() {
    let list = vec![
        program("Zeta"),
        program("alpha"),
        program("Mail"),
        program("Beta"),
    ];
    let (now, all) = open_lists(&list, &[2, 0]);
    assert_eq!(now, vec![2, 0], "the open ones keep their given order");
    assert_eq!(all, vec![1, 3], "the rest from A to Z, without capitals");
}

#[test]
fn an_open_program_is_listed_once_only() {
    let list = vec![program("Alpha"), program("Beta")];
    let (now, all) = open_lists(&list, &[1]);
    assert_eq!(now, vec![1]);
    assert_eq!(all, vec![0]);
}

#[test]
fn three_hundred_programs_are_listed_from_a_to_z_without_the_open_ones() {
    let list: Vec<Program> = (0..300)
        .map(|n| program(&format!("Program {:03}", 299 - n)))
        .collect();
    let (now, all) = open_lists(&list, &[5]);
    assert_eq!(now, vec![5]);
    assert_eq!(all.len(), 299);
    assert_eq!(list[all[0]].name, "Program 000");
    assert_eq!(list[all[298]].name, "Program 299");
}

#[test]
fn an_empty_list_has_no_programs_to_show() {
    let (now, all) = open_lists(&[], &[]);
    assert!(now.is_empty() && all.is_empty());
}
