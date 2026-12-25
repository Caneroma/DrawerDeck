use super::*;
use deck_host::programs::Program;

fn program(name: &str) -> Program {
    Program {
        name: name.into(),
        command: format!("/opt/sample/{}", name.to_lowercase().replace(' ', "-")),
        ..Program::default()
    }
}

fn list() -> Vec<Program> {
    vec![program("Sample Player"), program("Sample Mail")]
}

#[test]
fn a_query_is_searched_once_while_the_query_and_the_list_stay() {
    let list = list();
    let mut search = Search::with_folders(Vec::new());
    let first: Vec<String> = search
        .found("sample", &list, 1, Scope::Openable, Reach::default())
        .iter()
        .map(|f| f.title.clone())
        .collect();
    assert_eq!(first.len(), 2);
    for _ in 0..200 {
        search.found("sample", &list, 1, Scope::Openable, Reach::default());
    }
    assert_eq!(
        search.made, 1,
        "the frames in between are answered from what was kept"
    );
}

#[test]
fn a_new_query_is_searched_again() {
    let list = list();
    let mut search = Search::with_folders(Vec::new());
    search.found("sample", &list, 1, Scope::Openable, Reach::default());
    let found = search.found("mail", &list, 1, Scope::Openable, Reach::default());
    assert_eq!(found.len(), 1);
    assert_eq!(search.made, 2);
}

#[test]
fn a_changed_list_is_searched_again() {
    let mut list = list();
    let mut search = Search::with_folders(Vec::new());
    assert_eq!(
        search
            .found("sample", &list, 1, Scope::Openable, Reach::default())
            .len(),
        2
    );
    list.push(program("Sample Notes"));
    let found = search.found("sample", &list, 2, Scope::Openable, Reach::default());
    assert_eq!(found.len(), 3, "the new list is what is searched");
    assert_eq!(search.made, 2);
}

#[test]
fn a_changed_scope_is_searched_again() {
    let list = list();
    let mut search = Search::with_folders(Vec::new());
    search.found("mute", &list, 1, Scope::Openable, Reach::default());
    let found = search.found("mute", &list, 1, Scope::Everything, Reach::default());
    assert!(
        !found.is_empty(),
        "mute is a thing that is found by the whole search"
    );
    assert_eq!(search.made, 2);
}

#[test]
fn surrounding_spaces_do_not_make_a_new_search() {
    let list = list();
    let mut search = Search::with_folders(Vec::new());
    search.found("sample", &list, 1, Scope::Openable, Reach::default());
    search.found("  sample ", &list, 1, Scope::Openable, Reach::default());
    assert_eq!(search.made, 1);
}

#[test]
fn the_folders_given_are_the_ones_searched() {
    let folder = PersonFolder {
        icon: "folder-open",
        colour: "amber",
        path: std::path::PathBuf::from("/home/sample/Stories"),
    };
    let mut search = Search::with_folders(vec![folder]);
    let found = search.found("stories", &[], 1, Scope::Openable, Reach::default());
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].title, "Open Stories");
}

#[test]
fn an_empty_query_finds_nothing_and_keeps_nothing_to_search_again() {
    let list = list();
    let mut search = Search::with_folders(Vec::new());
    assert!(
        search
            .found("   ", &list, 1, Scope::Openable, Reach::default())
            .is_empty()
    );
    assert_eq!(search.made, 1);
}
