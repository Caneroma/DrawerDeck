//! The connections on the first page of the way: the line "From your connections",
//! the key that opens Connections, the chips of the connections that are on, and the
//! row that says none is on. Each chip leads to its connection's page.

use std::sync::{Arc, Mutex};

use super::*;
use crate::buttons::way::Page;
use crate::buttons::way::connection::{Connection, answer_for_this_test};
use crate::buttons::way::project_pick;
use crate::connections::lists::{self, Listing, Project, Release, Workflow, pretend};
use crate::sections::Section;
use eframe::egui::Id;

const DECK: &[(&str, &str)] = &[("aa", "One"), ("bb", "One")];
/// Two words of one row sit within this many px of each other: their own heights differ by a pixel or two.
const SAME_ROW: f32 = 4.0;
/// The words of one card sit within this many px of each other: a card has its title and its key on two lines.
const SAME_CARD: f32 = 30.0;
const LINE: &str = "From your connections";
const ADD: &str = "Add a connection";
const NONE: &str = "Connect GitHub, your calendar or your AI chats, and their buttons appear here.";

/// The way open on its first page, with the connections the test gives.
fn first_page(active: Vec<Connection>) -> Screen {
    answer_for_this_test(active);
    let mut screen = Screen::with(DECK);
    screen.press(Key::N);
    screen.settle();
    screen
}

/// The word of a screen's frame, found as painted.
fn shows(screen: &Screen, text: &str) -> bool {
    screen.find(text).is_some()
}

#[test]
fn with_none_on_the_line_has_the_row_and_its_connections_key_and_no_add() {
    let screen = first_page(Vec::new());
    assert!(shows(&screen, LINE), "{:?}", screen.shown());
    assert!(shows(&screen, NONE), "{:?}", screen.shown());
    assert!(shows(&screen, "Connections"), "{:?}", screen.shown());
    assert!(!shows(&screen, ADD), "{:?}", screen.shown());
}

#[test]
fn with_some_on_the_line_has_add_and_each_chip_by_its_name() {
    let screen = first_page(vec![Connection::GitHub, Connection::Calendar]);
    assert!(shows(&screen, LINE));
    assert!(shows(&screen, ADD), "{:?}", screen.shown());
    assert!(shows(&screen, "GitHub"), "{:?}", screen.shown());
    assert!(shows(&screen, "Google Calendar"), "{:?}", screen.shown());
    assert!(!shows(&screen, NONE), "{:?}", screen.shown());
}

#[test]
fn a_chip_is_one_row_of_two_for_up_to_three_and_three_for_more() {
    let three = first_page(vec![
        Connection::GitHub,
        Connection::Calendar,
        Connection::Claude,
    ]);
    let github = three.at("GitHub");
    let calendar = three.at("Google Calendar");
    let claude = three.at("Claude Code");
    assert!((github.y - calendar.y).abs() < SAME_ROW, "two in a row");
    assert!(claude.y > github.y + 10.0, "the third is on its own row");

    let six = first_page(Connection::ALL.to_vec());
    let row: Vec<f32> = ["GitHub", "Google Calendar", "Claude Code"]
        .iter()
        .map(|name| six.at(name).y)
        .collect();
    assert!(
        row.iter().all(|y| (y - row[0]).abs() < SAME_ROW),
        "three in a row: {row:?}"
    );
    for name in ["OpenCode", "Antigravity", "Your own scripts"] {
        assert!(shows(&six, name), "{name} is shown: {:?}", six.shown());
    }
}

#[test]
fn the_compact_window_has_three_in_a_row() {
    answer_for_this_test(vec![Connection::GitHub, Connection::Calendar]);
    let mut screen = Screen::with(DECK);
    screen.size = eframe::egui::vec2(1000.0, 640.0);
    screen.press(Key::N);
    screen.settle();
    let github = screen.at("GitHub");
    let calendar = screen.at("Google Calendar");
    assert!((github.y - calendar.y).abs() < SAME_ROW);
}

#[test]
fn add_a_connection_opens_connections_and_closes_the_way() {
    let mut screen = first_page(vec![Connection::GitHub]);
    screen.click_on(ADD);
    screen.settle();
    assert_eq!(screen.view.go_to, Some(Section::Connections));
    assert!(screen.view.way.is_none());
}

#[test]
fn a_connection_switched_on_or_off_shows_or_goes_at_once() {
    let mut screen = first_page(Vec::new());
    assert!(!shows(&screen, "GitHub"));
    answer_for_this_test(vec![Connection::GitHub]);
    screen.settle();
    assert!(shows(&screen, "GitHub"), "{:?}", screen.shown());
    assert!(!shows(&screen, NONE));
    answer_for_this_test(Vec::new());
    screen.settle();
    assert!(!shows(&screen, "GitHub"), "{:?}", screen.shown());
    assert!(shows(&screen, NONE));
}

fn file(screen: &Screen) -> String {
    std::fs::read_to_string(&screen.path).expect("read")
}

/// The way open on the page of the connection the chip `name` leads to.
fn page_of(name: &str, active: Vec<Connection>) -> Screen {
    let mut screen = first_page(active);
    screen.click_on(name);
    screen.settle();
    screen
}

#[test]
fn the_github_page_has_its_title_question_and_six_cards_and_no_line() {
    let screen = page_of("GitHub", vec![Connection::GitHub]);
    assert!(
        shows(&screen, "What should the tile show?"),
        "{:?}",
        screen.shown()
    );
    for card in [
        "Pull requests",
        "Reviews",
        "Release",
        "Workflow",
        "Issues and mentions",
        "Open a project",
    ] {
        assert!(shows(&screen, card), "{card}: {:?}", screen.shown());
    }
    assert!(!shows(&screen, LINE), "{:?}", screen.shown());
    assert!(shows(
        &screen,
        "Choose what it shows. It updates by itself."
    ));
}

#[test]
fn each_other_page_has_its_own_cards() {
    let cases: [(&str, Connection, &[&str]); 4] = [
        (
            "Google Calendar",
            Connection::Calendar,
            &["Next meeting", "Today"],
        ),
        (
            "Claude Code",
            Connection::Claude,
            &["Your chats", "Newest chat"],
        ),
        (
            "OpenCode",
            Connection::OpenCode,
            &["Your chats", "Newest chat"],
        ),
        ("Your own scripts", Connection::Scripts, &["Last alert"]),
    ];
    for (chip, connection, cards) in cases {
        let screen = page_of(chip, vec![connection]);
        for card in cards {
            assert!(
                shows(&screen, card),
                "{chip}: {card} in {:?}",
                screen.shown()
            );
        }
    }
}

#[test]
fn a_tile_card_is_made_at_once_and_added_to_the_deck_with_its_kind() {
    let mut screen = page_of("GitHub", vec![Connection::GitHub]);
    screen.click_on("Pull requests");
    screen.settle();
    assert!(shows(&screen, "This is your tile"), "{:?}", screen.shown());
    screen.click_on("Add to my deck");
    screen.settle();
    let text = file(&screen);
    assert!(text.contains("kind = \"info\""), "{text}");
    assert!(text.contains("shows = \"pulls\""), "{text}");
    assert!(
        screen.view.way.is_none(),
        "the way closes once the tile is added"
    );
}

#[test]
fn an_ai_program_tile_keeps_its_program() {
    let mut screen = page_of("Claude Code", vec![Connection::Claude]);
    screen.click_on("Your chats");
    screen.settle();
    screen.click_on("Add to my deck");
    screen.settle();
    let text = file(&screen);
    assert!(text.contains("shows = \"chats\""), "{text}");
    assert!(text.contains("provider = \"claude\""), "{text}");
}

#[test]
fn the_arrow_goes_back_to_the_first_page_and_the_foot_has_no_back() {
    let mut screen = page_of("GitHub", vec![Connection::GitHub]);
    let backs = screen
        .boxes
        .iter()
        .filter(|(name, ..)| name == "Back")
        .count();
    assert_eq!(backs, 1, "only the arrow is Back: {:?}", screen.shown());
    screen.click_named("Back", eframe::egui::Role::Button);
    screen.settle();
    assert!(shows(&screen, LINE), "{:?}", screen.shown());
    assert!(shows(&screen, "GitHub"), "{:?}", screen.shown());
}

/// Projects and workflows as GitHub would list them, given to the pages by the test.
fn answer_lists(projects: Listing<Project>, workflows: Listing<Workflow>) -> Arc<pretend::Pretend> {
    let source = Arc::new(pretend::Pretend {
        projects,
        workflows,
        asked: Mutex::new(0),
    });
    lists::answer_for_this_test(source.clone());
    source
}

fn release(version: &str, when: &str, at: u64) -> Option<Release> {
    Some(Release {
        version: version.into(),
        when: when.into(),
        at,
    })
}

fn projects() -> Listing<Project> {
    Listing::Got(vec![
        Project {
            name: "river/web-shop".into(),
            last: release("0.2.4", "3 days ago", 100),
        },
        Project {
            name: "river/notes".into(),
            last: None,
        },
        Project {
            name: "river/drawer-shop".into(),
            last: release("0.3.0", "today", 300),
        },
    ])
}

fn workflows() -> Listing<Workflow> {
    Listing::Got(vec![
        Workflow {
            name: "CI".into(),
            file: "ci.yml".into(),
            state: "Passed, 12 min ago".into(),
        },
        Workflow {
            name: "Release".into(),
            file: "release.yml".into(),
            state: "Waits for your approval".into(),
        },
    ])
}

/// The way open on the project page of `card` on the GitHub page.
fn project_page(card: &str) -> Screen {
    answer_lists(projects(), workflows());
    let mut screen = page_of("GitHub", vec![Connection::GitHub]);
    screen.click_on(card);
    screen.settle();
    screen
}

#[test]
fn the_release_page_lists_the_projects_newest_first_with_their_last_release() {
    let screen = project_page("Release");
    assert!(shows(&screen, "Which project?"), "{:?}", screen.shown());
    assert!(
        shows(&screen, "Last release 0.3.0, today"),
        "{:?}",
        screen.shown()
    );
    assert!(shows(&screen, "No release yet"), "{:?}", screen.shown());
    let shop = screen.at("river/drawer-shop").y;
    let web = screen.at("river/web-shop").y;
    let notes = screen.at("river/notes").y;
    assert!(shop < web && web < notes, "newest first");
}

#[test]
fn the_project_list_says_one_moment_while_waiting_and_offers_try_again_when_github_did_not_answer()
{
    answer_lists(Listing::Waiting, Listing::Waiting);
    let mut screen = page_of("GitHub", vec![Connection::GitHub]);
    screen.click_on("Release");
    screen.settle();
    assert!(shows(&screen, "One moment"), "{:?}", screen.shown());
    assert!(!shows(&screen, "river/drawer-shop"));

    let source = answer_lists(Listing::Failed, Listing::Failed);
    screen.settle();
    assert!(
        shows(&screen, "GitHub did not answer. Try again"),
        "{:?}",
        screen.shown()
    );
    screen.click_on("Try again");
    screen.settle();
    // The page asked under the first source; Try again asks once under this one.
    assert_eq!(*source.asked.lock().unwrap(), 1);
}

#[test]
fn a_name_typed_as_owner_and_name_is_offered_as_a_project() {
    let mut screen = project_page("Release");
    screen.click_on("Search your projects");
    screen.type_text("river/new-app");
    screen.settle();
    assert!(shows(&screen, "river/new-app"), "{:?}", screen.shown());
    assert!(shows(&screen, "No release yet"));
}

#[test]
fn a_release_is_added_with_the_name_of_its_project() {
    let mut screen = project_page("Release");
    screen.click_on("river/drawer-shop");
    screen.settle();
    screen.click_on("Add to deck");
    screen.settle();
    let text = file(&screen);
    assert!(text.contains("shows = \"release\""), "{text}");
    assert!(text.contains("project = \"river/drawer-shop\""), "{text}");
    assert!(text.contains("label = \"drawer-shop\""), "{text}");
    assert!(screen.view.way.is_none());
}

#[test]
fn add_to_deck_waits_until_a_project_is_chosen() {
    let mut screen = project_page("Release");
    screen.click_on("Add to deck");
    screen.settle();
    assert!(screen.view.way.is_some(), "nothing is added");
    assert!(!file(&screen).contains("release"), "{}", file(&screen));
}

#[test]
fn a_workflow_asks_for_its_project_then_next_then_which_one() {
    let mut screen = project_page("Workflow");
    screen.click_on("river/drawer-shop");
    screen.settle();
    screen.click_on("Next");
    screen.settle();
    assert!(shows(&screen, "Which one?"), "{:?}", screen.shown());
    assert!(
        shows(&screen, "In river/drawer-shop"),
        "{:?}",
        screen.shown()
    );
    assert!(shows(&screen, "Every workflow"), "{:?}", screen.shown());
    assert!(shows(&screen, "CI"), "{:?}", screen.shown());
    assert!(shows(&screen, "Passed, 12 min ago"), "{:?}", screen.shown());
    screen.click_on("Change");
    screen.settle();
    assert!(shows(&screen, "Which project?"), "{:?}", screen.shown());
}

#[test]
fn a_workflow_is_added_with_its_file_and_its_project() {
    let mut screen = project_page("Workflow");
    screen.click_on("river/drawer-shop");
    screen.settle();
    screen.click_on("Next");
    screen.settle();
    screen.click_on("CI");
    screen.settle();
    screen.click_on("Add to deck");
    screen.settle();
    let text = file(&screen);
    assert!(text.contains("shows = \"workflow\""), "{text}");
    assert!(text.contains("workflow = \"ci.yml\""), "{text}");
    assert!(text.contains("project = \"river/drawer-shop\""), "{text}");
}

#[test]
fn open_a_project_makes_an_ordinary_website_button_of_its_address() {
    let mut screen = project_page("Open a project");
    screen.click_on("river/drawer-shop");
    screen.settle();
    assert!(
        shows(&screen, "This is your button"),
        "{:?}",
        screen.shown()
    );
    screen.click_on("Add to my deck");
    screen.settle();
    let text = file(&screen);
    assert!(
        text.contains("https://github.com/river/drawer-shop"),
        "{text}"
    );
}

/// The way open on its first page, with what is typed in its search.
fn typed(active: Vec<Connection>, text: &str) -> Screen {
    let mut screen = first_page(active);
    screen.type_text(text);
    screen.settle();
    screen
}

#[test]
fn typing_finds_the_cards_of_the_connections_that_are_on() {
    let screen = typed(vec![Connection::GitHub], "pull");
    assert!(
        shows(&screen, "GitHub: Pull requests"),
        "{:?}",
        screen.shown()
    );
}

#[test]
fn a_card_found_by_typing_leads_to_its_tile_or_its_project_page() {
    answer_lists(projects(), workflows());
    let mut screen = typed(vec![Connection::GitHub], "release");
    assert!(shows(&screen, "GitHub: Release"), "{:?}", screen.shown());
    screen.click_on("GitHub: Release");
    screen.settle();
    assert!(shows(&screen, "Which project?"), "{:?}", screen.shown());

    let mut screen = typed(vec![Connection::GitHub], "pull");
    screen.click_on("GitHub: Pull requests");
    screen.settle();
    assert!(shows(&screen, "This is your tile"), "{:?}", screen.shown());
}

#[test]
fn a_card_of_a_connection_that_is_off_is_not_found_but_one_row_says_to_connect_it_first() {
    let mut screen = typed(Vec::new(), "meeting");
    assert!(
        shows(&screen, "Connect Google Calendar first"),
        "{:?}",
        screen.shown()
    );
    assert!(!shows(&screen, "Next meeting"), "{:?}", screen.shown());
    screen.click_on("Connect Google Calendar first");
    screen.settle();
    assert_eq!(screen.view.go_to, Some(Section::Connections));
    assert!(screen.view.way.is_none());
}

#[test]
fn github_first_when_github_is_off() {
    let screen = typed(vec![Connection::Calendar], "pull requests");
    assert!(
        shows(&screen, "Connect GitHub first"),
        "{:?}",
        screen.shown()
    );
}

#[test]
fn an_ai_program_chat_is_found_by_its_program_and_keeps_the_provider() {
    let mut screen = typed(vec![Connection::OpenCode], "newest");
    assert!(
        shows(&screen, "OpenCode: Newest chat"),
        "{:?}",
        screen.shown()
    );
    screen.click_on("OpenCode: Newest chat");
    screen.settle();
    screen.click_on("Add to my deck");
    screen.settle();
    let text = file(&screen);
    assert!(text.contains("shows = \"newest_chat\""), "{text}");
    assert!(text.contains("provider = \"opencode\""), "{text}");
}

#[test]
fn the_results_follow_a_connection_that_is_switched_on_or_off_at_once() {
    let mut screen = typed(vec![Connection::GitHub], "pull");
    assert!(shows(&screen, "GitHub: Pull requests"));
    answer_for_this_test(Vec::new());
    screen.settle();
    assert!(
        !shows(&screen, "GitHub: Pull requests"),
        "{:?}",
        screen.shown()
    );
    assert!(
        shows(&screen, "Connect GitHub first"),
        "{:?}",
        screen.shown()
    );
}

#[test]
fn the_last_alert_of_the_own_scripts_is_found() {
    let screen = typed(vec![Connection::Scripts], "alert");
    assert!(
        shows(&screen, "Your own scripts: Last alert"),
        "{:?}",
        screen.shown()
    );
}

/// A stored tile of `table`, labelled `label`, with the two buttons of the deck.
fn stored_tile(label: &str, table: &str) -> String {
    let buttons: String = DECK
        .iter()
        .map(|(id, group)| {
            format!("[[macros]]\nid = \"{id}\"\nlabel = \"{id}\"\ngroup = \"{group}\"\ncommand = \"prog\"\n\n")
        })
        .collect();
    format!(
        "{buttons}[[macros]]\nid = \"tile\"\nlabel = \"{label}\"\ngroup = \"One\"\nkind = \"info\"\n[macros.info]\n{table}\n"
    )
}

/// The page of the stored tile `label` opened by its Change, on the deck's column.
fn changed(label: &str, table: &str) -> Screen {
    answer_lists(projects(), workflows());
    let mut screen = Screen::with_text(&stored_tile(label, table));
    screen.click_on(label);
    screen.settle();
    screen.click_on("Change");
    screen.settle();
    screen
}

#[test]
fn change_of_a_connection_tile_opens_its_page_with_today_marked_now() {
    let screen = changed("Reviews", "shows = \"pulls\"");
    assert!(
        shows(&screen, "What should the tile show?"),
        "{:?}",
        screen.shown()
    );
    assert_eq!(
        screen.view.way.as_ref().map(|way| way.page().clone()),
        Some(Page::Connection(Connection::GitHub))
    );
    let now = screen.at("Now");
    let pulls = screen.at("Pull requests");
    assert!(
        (now.y - pulls.y).abs() < SAME_CARD,
        "Now is on the card of Pull requests"
    );
}

#[test]
fn a_stored_build_opens_github_with_pull_requests_marked_and_is_stored_as_pulls() {
    let mut screen = changed("Build", "shows = \"build\"");
    assert_eq!(
        screen.view.way.as_ref().map(|way| way.page().clone()),
        Some(Page::Connection(Connection::GitHub))
    );
    let now = screen.at("Now");
    assert!((now.y - screen.at("Pull requests").y).abs() < SAME_CARD);
    screen.click_on("Pull requests");
    screen.settle();
    let text = file(&screen);
    assert!(text.contains("shows = \"pulls\""), "{text}");
    assert!(!text.contains("shows = \"build\""), "{text}");
    assert!(
        screen.view.way.is_none(),
        "the change is saved and the way closes"
    );
}

#[test]
fn a_changed_release_asks_its_project_again_and_is_saved_as_a_release() {
    let mut screen = changed(
        "Tile",
        "shows = \"release\"\nproject = \"river/drawer-shop\"",
    );
    assert!(shows(&screen, "Now"), "{:?}", screen.shown());
    screen.click_last_on("Release");
    screen.settle();
    assert_eq!(
        screen.view.way.as_ref().map(|way| way.page().clone()),
        Some(Page::Project(project_pick::For::Release)),
        "{:?}",
        screen.shown()
    );
    assert!(shows(&screen, "Which project?"), "{:?}", screen.shown());
    screen.click_on("river/web-shop");
    screen.settle();
    screen.click_on("Add to deck");
    screen.settle();
    let text = file(&screen);
    assert!(text.contains("project = \"river/web-shop\""), "{text}");
    assert!(!text.contains("river/drawer-shop"), "{text}");
}

#[test]
fn a_changed_chat_tile_opens_its_program_with_its_card_marked() {
    let screen = changed("Chats", "shows = \"chats\"\nprovider = \"opencode\"");
    assert_eq!(
        screen.view.way.as_ref().map(|way| way.page().clone()),
        Some(Page::Connection(Connection::OpenCode))
    );
    assert!(shows(&screen, "Now"), "{:?}", screen.shown());
}

/// Tab until the keyboard is on `id`; the test fails when it never gets there.
fn tab_to(screen: &mut Screen, id: eframe::egui::Id) {
    for _ in 0..40 {
        if screen.ctx.memory(|memory| memory.focused()) == Some(id) {
            return;
        }
        screen.press(Key::Tab);
    }
    panic!("the keyboard does not reach {id:?}: {:?}", screen.shown());
}

#[test]
fn a_tile_of_github_is_made_with_the_keyboard_alone() {
    answer_for_this_test(vec![Connection::GitHub]);
    let mut screen = Screen::with(DECK);
    screen.press(Key::N);
    screen.settle();
    tab_to(
        &mut screen,
        eframe::egui::Id::NULL.with(("way-connection", 0usize)),
    );
    screen.press(Key::Enter);
    screen.settle();
    assert_eq!(
        screen.view.way.as_ref().map(|way| way.page().clone()),
        Some(Page::Connection(Connection::GitHub)),
        "{:?}",
        screen.shown()
    );
    tab_to(
        &mut screen,
        eframe::egui::Id::NULL.with(("way-connection-card", 0usize)),
    );
    screen.press(Key::Enter);
    screen.settle();
    assert!(shows(&screen, "This is your tile"), "{:?}", screen.shown());
    screen.press(Key::Enter);
    screen.settle();
    assert!(
        file(&screen).contains("shows = \"pulls\""),
        "{}",
        file(&screen)
    );
}

/// The words of the first page's own stops: the answers, the keys and the connections.
const FIRST_PAGE: [&str; 14] = [
    "Open something",
    "Sound and mic",
    "Press keys for me",
    "Control this PC",
    "Several steps",
    "Add a connection",
    "Connections",
    "GitHub",
    "Google Calendar",
    "Claude Code",
    "Codex",
    "OpenCode",
    "Antigravity",
    "Your own scripts",
];

/// The stops of the first page as a screen reader has them, with their rects.
fn stops_of(screen: &Screen) -> Vec<(String, eframe::egui::Rect)> {
    screen
        .boxes
        .iter()
        .filter(|(name, role, _)| {
            *role == eframe::egui::Role::Button && FIRST_PAGE.contains(&name.as_str())
        })
        .map(|(name, _, rect)| (name.clone(), *rect))
        .collect()
}

#[test]
fn the_first_page_stops_never_overlap_and_six_connections_fit_without_scrolling() {
    for size in [vec2(1200.0, 760.0), vec2(1000.0, 640.0)] {
        for count in 1..=6 {
            answer_for_this_test(Connection::ALL[..count].to_vec());
            let mut screen = Screen::with(DECK);
            screen.size = size;
            screen.press(Key::N);
            screen.settle();
            let stops = stops_of(&screen);
            for (index, (a_name, a)) in stops.iter().enumerate() {
                for (b_name, b) in stops.iter().skip(index + 1) {
                    assert!(
                        !a.shrink(0.5).intersects(*b),
                        "{a_name} and {b_name} overlap at {size:?} with {count} connections"
                    );
                }
            }
            for connection in &Connection::ALL[..count] {
                let name = connection.name();
                let rect = stops
                    .iter()
                    .find(|(stop, _)| stop == name)
                    .unwrap_or_else(|| {
                        panic!(
                            "{name} is a stop at {size:?} with {count} connections: {:?}",
                            stops.iter().map(|(n, _)| n.clone()).collect::<Vec<_>>()
                        )
                    })
                    .1;
                assert!(
                    rect.bottom() + 3.0 <= size.y - 14.0,
                    "{name} ends inside the window at {size:?} with {count} connections"
                );
            }
        }
    }
}

/// Presses the arrow that moves the keyboard toward the stop `target`, until it is on it.
fn arrow_to(screen: &mut Screen, target: eframe::egui::Id) {
    use crate::buttons::way::nav;
    for _ in 0..60 {
        let focused = screen.ctx.memory(|memory| memory.focused());
        if focused == Some(target) {
            return;
        }
        let stops = nav::last(&screen.ctx);
        let wanted = stops
            .iter()
            .find(|stop| stop.id == target)
            .map(|stop| stop.rect.center());
        let now = focused
            .and_then(|id| stops.iter().find(|stop| stop.id == id))
            .map(|stop| stop.rect.center());
        let key = match (wanted, now) {
            (Some(w), Some(n)) => {
                let d = w - n;
                // Another row is reached by Down or Up first: a full-width card has nothing beside it.
                match (d.y.abs() < 40.0, d.x > 0.0, d.y > 0.0) {
                    (true, true, _) => Key::ArrowRight,
                    (true, false, _) => Key::ArrowLeft,
                    (false, _, true) => Key::ArrowDown,
                    (false, _, false) => Key::ArrowUp,
                }
            }
            _ => Key::Tab,
        };
        screen.press(key);
    }
    panic!("the arrows do not reach {target:?}: {:?}", screen.shown());
}

fn page_is(screen: &Screen, page: &Page) -> bool {
    screen
        .view
        .way
        .as_ref()
        .map(|way| way.page().clone())
        .as_ref()
        == Some(page)
}

#[test]
fn the_first_page_and_its_connection_page_work_with_arrows_enter_and_esc() {
    answer_for_this_test(vec![Connection::GitHub]);
    let mut screen = Screen::with(DECK);
    screen.press(Key::N);
    screen.settle();
    arrow_to(&mut screen, Id::NULL.with(("way-connection", 0usize)));
    screen.press(Key::Enter);
    screen.settle();
    assert!(
        page_is(&screen, &Page::Connection(Connection::GitHub)),
        "{:?}",
        screen.shown()
    );
    screen.press(Key::Escape);
    screen.settle();
    assert!(
        page_is(&screen, &Page::What),
        "Esc goes back to the first page"
    );
}

#[test]
fn a_connection_card_is_made_with_arrows_and_enter() {
    answer_for_this_test(vec![Connection::GitHub]);
    let mut screen = Screen::with(DECK);
    screen.press(Key::N);
    screen.settle();
    arrow_to(&mut screen, Id::NULL.with(("way-connection", 0usize)));
    screen.press(Key::Enter);
    screen.settle();
    arrow_to(&mut screen, Id::NULL.with(("way-connection-card", 1usize)));
    screen.press(Key::Enter);
    screen.settle();
    assert!(shows(&screen, "This is your tile"), "{:?}", screen.shown());
    screen.press(Key::Enter);
    screen.settle();
    assert!(
        file(&screen).contains("shows = \"reviews\""),
        "{}",
        file(&screen)
    );
}

#[test]
fn a_release_is_made_with_arrows_enter_and_esc_on_its_pages() {
    answer_lists(projects(), workflows());
    answer_for_this_test(vec![Connection::GitHub]);
    let mut screen = Screen::with(DECK);
    screen.press(Key::N);
    screen.settle();
    arrow_to(&mut screen, Id::NULL.with(("way-connection", 0usize)));
    screen.press(Key::Enter);
    screen.settle();
    arrow_to(&mut screen, Id::NULL.with(("way-connection-card", 2usize)));
    screen.press(Key::Enter);
    screen.settle();
    assert!(
        page_is(&screen, &Page::Project(project_pick::For::Release)),
        "{:?}",
        screen.shown()
    );
    arrow_to(&mut screen, Id::NULL.with(("way-project-row", 0usize)));
    screen.press(Key::Enter);
    screen.settle();
    arrow_to(&mut screen, Id::NULL.with("way-project-add"));
    screen.press(Key::Enter);
    screen.settle();
    let text = file(&screen);
    assert!(text.contains("shows = \"release\""), "{text}");
    assert!(text.contains("project = \"river/drawer-shop\""), "{text}");
}

#[test]
fn a_workflow_is_made_with_arrows_enter_and_esc_back_to_the_project() {
    answer_lists(projects(), workflows());
    answer_for_this_test(vec![Connection::GitHub]);
    let mut screen = Screen::with(DECK);
    screen.press(Key::N);
    screen.settle();
    arrow_to(&mut screen, Id::NULL.with(("way-connection", 0usize)));
    screen.press(Key::Enter);
    screen.settle();
    arrow_to(&mut screen, Id::NULL.with(("way-connection-card", 3usize)));
    screen.press(Key::Enter);
    screen.settle();
    arrow_to(&mut screen, Id::NULL.with(("way-project-row", 0usize)));
    screen.press(Key::Enter);
    screen.settle();
    arrow_to(&mut screen, Id::NULL.with("way-project-add"));
    screen.press(Key::Enter);
    screen.settle();
    assert!(page_is(&screen, &Page::Workflow), "{:?}", screen.shown());
    screen.press(Key::Escape);
    screen.settle();
    assert!(
        page_is(&screen, &Page::Project(project_pick::For::Workflow)),
        "Esc goes back"
    );
    arrow_to(&mut screen, Id::NULL.with("way-project-add"));
    screen.press(Key::Enter);
    screen.settle();
    arrow_to(&mut screen, Id::NULL.with(("way-workflow-row", 1usize)));
    screen.press(Key::Enter);
    screen.settle();
    arrow_to(&mut screen, Id::NULL.with("way-project-add"));
    screen.press(Key::Enter);
    screen.settle();
    let text = file(&screen);
    assert!(text.contains("shows = \"workflow\""), "{text}");
    assert!(text.contains("workflow = \"ci.yml\""), "{text}");
}

#[test]
fn open_a_project_is_made_with_arrows_and_enter() {
    answer_lists(projects(), workflows());
    answer_for_this_test(vec![Connection::GitHub]);
    let mut screen = Screen::with(DECK);
    screen.press(Key::N);
    screen.settle();
    arrow_to(&mut screen, Id::NULL.with(("way-connection", 0usize)));
    screen.press(Key::Enter);
    screen.settle();
    arrow_to(&mut screen, Id::NULL.with(("way-connection-card", 5usize)));
    screen.press(Key::Enter);
    screen.settle();
    assert!(
        page_is(&screen, &Page::Project(project_pick::For::Open)),
        "{:?}",
        screen.shown()
    );
    arrow_to(&mut screen, Id::NULL.with(("way-project-row", 0usize)));
    screen.press(Key::Enter);
    screen.settle();
    assert!(
        shows(&screen, "This is your button"),
        "{:?}",
        screen.shown()
    );
    screen.press(Key::Enter);
    screen.settle();
    assert!(
        file(&screen).contains("https://github.com/river/drawer-shop"),
        "{}",
        file(&screen)
    );
}

/// The stops of the project pages, as a screen reader has them.
fn page_stops(screen: &Screen) -> Vec<(String, eframe::egui::Rect)> {
    const PAGE: [&str; 15] = [
        "Change",
        "Back",
        "Next",
        "Add to deck",
        "Try again",
        "Every workflow",
        "CI",
        "Release",
        "Nightly",
        "river/drawer-shop",
        "river/web-shop",
        "river/dotfiles",
        "river/notes",
        "Search your projects",
        "Search workflows",
    ];
    screen
        .boxes
        .iter()
        .filter(|(name, _, _)| PAGE.contains(&name.as_str()))
        .map(|(name, _, rect)| (name.clone(), *rect))
        .collect()
}

fn assert_no_overlap(screen: &Screen, page: &str, size: eframe::egui::Vec2) {
    let stops = page_stops(screen);
    for (index, (a_name, a)) in stops.iter().enumerate() {
        for (b_name, b) in stops.iter().skip(index + 1) {
            assert!(
                !a.shrink(0.5).intersects(*b),
                "{a_name} and {b_name} overlap on {page} at {size:?}"
            );
        }
    }
}

#[test]
fn the_project_and_workflow_pages_stops_never_overlap_at_both_sizes() {
    answer_lists(projects(), workflows());
    for size in [vec2(1200.0, 760.0), vec2(1000.0, 640.0)] {
        answer_for_this_test(vec![Connection::GitHub]);
        let mut screen = Screen::with(DECK);
        screen.size = size;
        screen.press(Key::N);
        screen.settle();
        screen.click_on("GitHub");
        screen.settle();
        screen.click_on("Release");
        screen.settle();
        assert!(shows(&screen, "Which project?"), "{:?}", screen.shown());
        assert_no_overlap(&screen, "Which project?", size);
        screen.click_on("river/drawer-shop");
        screen.settle();
        screen.click_last_on("Back");
        screen.settle();
        screen.click_on("Workflow");
        screen.settle();
        screen.click_on("river/drawer-shop");
        screen.settle();
        screen.click_on("Next");
        screen.settle();
        assert!(shows(&screen, "Which one?"), "{:?}", screen.shown());
        assert_no_overlap(&screen, "Which one?", size);
        assert!(page_stops(&screen).iter().any(|(name, _)| name == "Change"));
    }
}
