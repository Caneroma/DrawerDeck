//! The lists of the project and workflow pages: the short name, the search and the
//! order of the projects, and the answer before any source is joined.

use super::*;
use deck_host::connections::github::lists::ProjectEntry;

fn project(name: &str, at: Option<u64>) -> Project {
    Project {
        name: name.to_string(),
        last: at.map(|at| Release {
            version: "0.3.0".into(),
            when: "today".into(),
            at,
        }),
    }
}

#[test]
fn the_short_name_is_the_part_after_the_slash() {
    assert_eq!(short_name("river/drawer-shop"), "drawer-shop");
    assert_eq!(short_name("drawer-shop"), "drawer-shop");
}

#[test]
fn a_search_keeps_the_names_that_hold_the_text_in_any_case_newest_first() {
    let all = [
        project("river/web-shop", Some(100)),
        project("river/drawer-shop", Some(300)),
        project("river/notes", None),
        project("river/dotfiles", Some(50)),
    ];
    let names: Vec<String> = matching(&all, "  SHOP ")
        .into_iter()
        .map(|project| project.name)
        .collect();
    assert_eq!(names, ["river/drawer-shop", "river/web-shop"]);
    let everything: Vec<String> = matching(&all, "")
        .into_iter()
        .map(|project| project.name)
        .collect();
    assert_eq!(
        everything,
        [
            "river/drawer-shop",
            "river/web-shop",
            "river/dotfiles",
            "river/notes"
        ]
    );
}

#[test]
fn before_any_source_is_joined_every_list_is_waiting() {
    let source = Joining;
    assert_eq!(source.project_list(), Listing::Waiting);
    assert_eq!(source.workflow_list("river/drawer-shop"), Listing::Waiting);
}

#[test]
fn a_test_source_answers_its_lists_and_counts_the_asks() {
    let source = Arc::new(pretend::Pretend {
        projects: Listing::Failed,
        workflows: Listing::Got(Vec::new()),
        asked: Mutex::new(0),
    });
    answer_for_this_test(source.clone());
    let answer = super::source();
    assert_eq!(answer.project_list(), Listing::Failed);
    answer.ask_projects();
    answer.ask_workflows("river/drawer-shop");
    assert_eq!(*source.asked.lock().unwrap(), 2);
}

#[test]
fn a_release_says_today_within_a_day_and_the_window_words_after() {
    const DAY: u64 = 24 * 60 * 60 * 1000;
    let now = 10 * DAY;
    assert_eq!(when_released(now, now - 1000), "today");
    assert_eq!(when_released(now, now - DAY - 1000), "yesterday");
    assert_eq!(when_released(now, now - 3 * DAY), "3 days ago");
}

#[test]
fn a_workflow_line_says_only_that_it_is_turned_off() {
    assert_eq!(state_words("active"), "");
    assert_eq!(state_words(""), "");
    assert_eq!(state_words("disabled_manually"), "Turned off");
}

#[test]
fn a_host_entry_is_a_project_with_its_release_or_none() {
    let now = 10 * 24 * 60 * 60 * 1000;
    let released = ProjectEntry {
        project: "river/drawer-shop".into(),
        release_tag: Some("0.3.0".into()),
        release_ms: Some(now - 5000),
    };
    let project = project_of(released, now);
    assert_eq!(
        project.last,
        Some(Release {
            version: "0.3.0".into(),
            when: "today".into(),
            at: (now - 5000) / 1000,
        })
    );
    let none = ProjectEntry {
        project: "river/notes".into(),
        release_tag: None,
        release_ms: None,
    };
    assert_eq!(project_of(none, now).last, None);
}
