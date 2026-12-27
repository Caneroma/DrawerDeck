//! The parts of the icon beside the clock that need no Windows: what a click asks
//! for, the words and how long they may be, the names, the menu as rows the system
//! can draw, the taskbar's state, and the way a second start is answered. `windows.rs`
//! makes the calls; everything here runs and is tested on every system.

use std::time::Duration;

use super::menu::{self, Menu, Row};

/// How long one call to another program, or one wait for an answer, may take.
pub const CALL_TIMEOUT: Duration = Duration::from_secs(3);

/// The message the icon sends its window when the user acts on it (NOTIFYICON_VERSION_4): the low
/// word of its LPARAM tells what was done.
pub const CONTEXT_MENU: u32 = 0x007B;
/// A left click (`NIN_SELECT`).
pub const SELECT: u32 = 0x0400;
/// Enter or Space on the icon (`NIN_KEYSELECT`).
pub const KEY_SELECT: u32 = 0x0401;

/// What the icon's message asks of the app.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gesture {
    /// The window opens.
    Open,
    /// The menu opens beside the icon.
    Menu,
    Nothing,
}

/// What a user's action on the icon asks, from the low word of the message's LPARAM.
pub fn gesture(event: u32) -> Gesture {
    match event {
        SELECT | KEY_SELECT => Gesture::Open,
        CONTEXT_MENU => Gesture::Menu,
        _ => Gesture::Nothing,
    }
}

/// The title of the app's own window. `run.rs` gives its window this title.
pub const WINDOW_TITLE: &str = "DrawerDeck";

/// Whether a window with this process and title is the app's own window.
pub fn is_own_window(pid: u32, ours: u32, title: &str) -> bool {
    pid == ours && title == WINDOW_TITLE
}

/// The name of the mutex that holds the one copy for `bus`. The `Local` namespace keeps it to this user's session.
pub fn mutex_name(bus: &str) -> String {
    format!("Local\\{bus}")
}

/// The name of the window class of the hidden window of the copy with `bus`.
pub fn class_name(bus: &str) -> String {
    format!("{bus}.tray")
}

/// The balloon that says the app is still running, with the same words as on Linux.
pub const STILL_RUNNING_TITLE: &str = "DrawerDeck is still running";
pub const STILL_RUNNING_LINE: &str = "You find it beside the clock.";

/// The most UTF-16 units of the icon's tooltip, the balloon's title and its line, each with its
/// terminating null.
pub const TIP_UNITS: usize = 128;
pub const TITLE_UNITS: usize = 64;
pub const LINE_UNITS: usize = 256;

/// `text` as UTF-16 without its null, cut before the character that would not fit with its null in
/// `units`. A character is never cut in two.
pub fn fit(text: &str, units: usize) -> Vec<u16> {
    let mut out: Vec<u16> = Vec::new();
    let mut pair = [0u16; 2];
    for character in text.chars() {
        let encoded = character.encode_utf16(&mut pair);
        if out.len() + encoded.len() + 1 > units {
            break;
        }
        out.extend_from_slice(encoded);
    }
    out
}

/// The tooltip: the app's name and the devices' line.
pub fn tip(devices: usize) -> Vec<u16> {
    fit(
        &format!("DrawerDeck - {}", menu::devices_line(devices)),
        TIP_UNITS,
    )
}

/// The title and the line of a balloon message, as the system takes them.
pub fn balloon(title: &str, line: &str) -> (Vec<u16>, Vec<u16>) {
    (fit(title, TITLE_UNITS), fit(line, LINE_UNITS))
}

/// A row of the icon's menu as the system draws it. The rows are the rows of `menu.rs`, with the
/// ids they have there: a chosen action gives its id back, and `Menu::clicked` says what it asks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Item {
    /// Words that only say something: greyed out.
    Said(String),
    /// Words with a list under them.
    List(String, Vec<Item>),
    Line,
    /// Words that ask for something when chosen.
    Action(i32, String),
}

/// The menu's rows, with `&` written `&&` in the words, because in a menu a single `&` marks a shortcut key.
pub fn items(menu: &Menu) -> Vec<Item> {
    children_of(menu, menu::ROOT)
}

fn children_of(menu: &Menu, parent: i32) -> Vec<Item> {
    menu.children(parent)
        .into_iter()
        .filter_map(|id| {
            let row = menu.row(id)?;
            Some(match row {
                Row::Said(words) => Item::Said(amp(&words)),
                Row::Submenu(words) => Item::List(amp(&words), children_of(menu, id)),
                Row::Line => Item::Line,
                Row::Action(words) => Item::Action(id, amp(words)),
            })
        })
        .collect()
}

fn amp(words: &str) -> String {
    words.replace('&', "&&")
}

/// What a running copy answers when a second start asks it to open its window: `ANSWER_OPENED`
/// when it did, `ANSWER_CLOSING` when it is ending and the name is about to be free.
pub const ANSWER_OPENED: usize = 1;
pub const ANSWER_CLOSING: usize = 2;

pub fn open_answer(closing: bool) -> usize {
    if closing {
        ANSWER_CLOSING
    } else {
        ANSWER_OPENED
    }
}

/// What a second start learned from the running copy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Asked {
    Opened,
    Closing,
    /// No answer: no window of the copy was found, or it did not answer in time.
    Unanswered,
}

/// `reply` is the number the running copy returned, or `None` when the call got no answer.
pub fn asked(reply: Option<usize>) -> Asked {
    match reply {
        Some(ANSWER_OPENED) => Asked::Opened,
        Some(ANSWER_CLOSING) => Asked::Closing,
        _ => Asked::Unanswered,
    }
}

/// How long a second start tries to get the name, from a copy that is ending or does not answer,
/// and how long it waits between two tries.
pub const CLAIM_LIMIT: Duration = Duration::from_secs(10);
pub const CLOSING_WAIT: Duration = Duration::from_millis(200);

/// The menu's anchor: where the icon was clicked, as the message's w-parameter holds it for version 4
/// (x in the low word, y in the high word, both signed, since a screen may lie left of the main one).
pub fn anchor(wparam: usize) -> (i32, i32) {
    let word = wparam as u32;
    let x = (word & 0xFFFF) as u16 as i16;
    let y = ((word >> 16) & 0xFFFF) as u16 as i16;
    (i32::from(x), i32::from(y))
}

/// Whether this start holds the one copy for its data folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Claim {
    Ours,
    /// Another copy holds it: this one ends.
    Theirs,
}

/// The second start's way to the name, until `CLAIM_LIMIT` has passed: `take` tries to get it (true
/// when it did); `ask` asks the running copy to open its window, and may wait up to the time it is
/// given; `pause` waits before the next try; `elapsed` tells the time since the start. Without
/// `open_other` the running copy is not asked at all. Ends as `Theirs` when the time is out.
pub fn claim_name(
    open_other: bool,
    mut take: impl FnMut() -> bool,
    mut ask: impl FnMut(Duration) -> Asked,
    mut pause: impl FnMut(Duration),
    mut elapsed: impl FnMut() -> Duration,
) -> Claim {
    loop {
        if take() {
            return Claim::Ours;
        }
        if !open_other {
            return Claim::Theirs;
        }
        let left = CLAIM_LIMIT.saturating_sub(elapsed());
        if left.is_zero() {
            return Claim::Theirs;
        }
        if ask(left.min(CALL_TIMEOUT)) == Asked::Opened {
            return Claim::Theirs;
        }
        let left = CLAIM_LIMIT.saturating_sub(elapsed());
        if left.is_zero() {
            return Claim::Theirs;
        }
        pause(left.min(CLOSING_WAIT));
    }
}

/// Whether the icon is on the taskbar: the state the app is told of, and the tries to put it there
/// again while the taskbar is not there (at sign-in it may come late).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Presence {
    on_taskbar: bool,
    tries_left: u32,
}

/// How often, and how many times, the icon is put on the taskbar again: twenty seconds.
pub const RETRY_TRIES: u32 = 20;
pub const RETRY_EVERY: Duration = Duration::from_secs(1);

impl Presence {
    pub fn on_taskbar(&self) -> bool {
        self.on_taskbar
    }

    /// The taskbar said whether it has the icon. Returns the new state when it changed, which is
    /// the signal to send.
    pub fn heard(&mut self, on: bool) -> Option<bool> {
        if self.on_taskbar == on {
            return None;
        }
        self.on_taskbar = on;
        Some(on)
    }

    /// The icon could not be put on the taskbar: it is tried again on the next ticks.
    pub fn wait(&mut self) {
        self.tries_left = RETRY_TRIES;
    }

    /// Whether another try is still to come.
    pub fn waiting(&self) -> bool {
        !self.on_taskbar && self.tries_left > 0
    }

    /// Called on each tick: whether the icon should be put on the taskbar now.
    pub fn tick(&mut self) -> bool {
        if !self.waiting() {
            return false;
        }
        self.tries_left -= 1;
        true
    }
}

/// How often and how many times the window is looked for, to be brought to the front.
pub const RAISE_LOOKS: u32 = 30;
pub const RAISE_GAP: Duration = Duration::from_millis(100);

#[cfg(test)]
mod tests {
    use super::super::Signal;
    use super::*;

    fn device(name: &str) -> menu::Device {
        menu::Device {
            id: name.to_lowercase(),
            name: name.to_string(),
        }
    }

    #[test]
    fn a_left_click_or_enter_opens_and_the_menu_key_or_right_click_shows_the_menu() {
        assert_eq!(gesture(SELECT), Gesture::Open);
        assert_eq!(gesture(KEY_SELECT), Gesture::Open);
        assert_eq!(gesture(CONTEXT_MENU), Gesture::Menu);
        assert_eq!(gesture(0x0200), Gesture::Nothing, "a mouse move");
        assert_eq!(gesture(0), Gesture::Nothing);
    }

    #[test]
    fn the_menu_opens_at_the_icon_where_a_screen_lies_left_of_the_main_one_too() {
        // The anchor is two signed words: x in the low one, y in the high one.
        assert_eq!(anchor(0), (0, 0));
        assert_eq!(anchor(0x01F4_0320), (800, 500), "a screen to the right");
        assert_eq!(
            anchor(0x01F4_FFF6),
            (-10, 500),
            "a screen at the left of the main one"
        );
        assert_eq!(anchor(0xFFFF_FFFF_FFFF_FFFF), (-1, -1));
    }

    #[test]
    fn only_the_window_of_this_process_with_the_app_s_title_is_brought_forward() {
        assert!(is_own_window(42, 42, "DrawerDeck"));
        assert!(!is_own_window(7, 42, "DrawerDeck"), "another process");
        assert!(!is_own_window(42, 42, "Settings"), "another window of ours");
    }

    #[test]
    fn the_names_are_per_data_folder_and_for_this_session() {
        let bus = "io.github.caneroma.DrawerDeck.d0123456789abcdef";
        assert_eq!(
            mutex_name(bus),
            "Local\\io.github.caneroma.DrawerDeck.d0123456789abcdef"
        );
        assert!(mutex_name(bus).len() < 260);
        assert_eq!(class_name(bus), format!("{bus}.tray"));
        assert_ne!(class_name(bus), class_name("other"));
    }

    #[test]
    fn a_long_text_is_cut_before_a_character_that_does_not_fit() {
        let text: String = "a".repeat(300);
        assert_eq!(fit(&text, LINE_UNITS).len(), LINE_UNITS - 1);
        assert_eq!(fit("short", LINE_UNITS).len(), 5);
        // Two units of one character (a surrogate pair) are kept together or dropped together.
        let pair = "\u{1F3B9}".repeat(40);
        let cut = fit(&pair, 10);
        assert_eq!(cut.len(), 8, "four pairs fit with the null in ten units");
        assert_eq!(
            String::from_utf16(&cut).expect("whole characters").len(),
            16
        );
    }

    #[test]
    fn the_tooltip_names_the_app_and_counts_the_devices() {
        assert_eq!(
            String::from_utf16(&tip(0)).expect("text"),
            "DrawerDeck - No device connected"
        );
        assert_eq!(
            String::from_utf16(&tip(2)).expect("text"),
            "DrawerDeck - 2 devices connected"
        );
        assert!(tip(2).len() < TIP_UNITS);
    }

    #[test]
    fn the_balloon_words_fit_their_fields() {
        let (title, line) = balloon(&"t".repeat(100), &"l".repeat(400));
        assert_eq!(title.len(), TITLE_UNITS - 1);
        assert_eq!(line.len(), LINE_UNITS - 1);
        let (title, line) = balloon(
            "DrawerDeck is still running",
            "You find it beside the clock.",
        );
        assert_eq!(
            String::from_utf16(&title).expect("text"),
            "DrawerDeck is still running"
        );
        assert_eq!(
            String::from_utf16(&line).expect("text"),
            "You find it beside the clock."
        );
    }

    #[test]
    fn the_menu_has_the_rows_of_menu_rs_and_an_ampersand_is_written_twice() {
        let mut menu = Menu::default();
        assert_eq!(
            items(&menu),
            vec![
                Item::Said("No device connected".to_string()),
                Item::Line,
                Item::Action(menu::OPEN, "Open DrawerDeck".to_string()),
                Item::Action(menu::QUIT, "Quit".to_string()),
            ]
        );
        menu.set_devices(&[device("Q&A"), device("Tablet")]);
        let rows = items(&menu);
        let Item::List(count, under) = &rows[0] else {
            panic!("the count is a list with devices: {rows:?}");
        };
        assert_eq!(count, "2 devices connected", "no room on Windows");
        let Item::List(name, entry) = &under[0] else {
            panic!("a device is a list: {under:?}");
        };
        assert_eq!(name, "Q&&A");
        assert_eq!(entry.len(), 1);
        assert!(matches!(&entry[0], Item::Action(_, words) if words == "Disconnect"));
        assert_eq!(under[2], Item::Line);
        assert!(matches!(&under[3], Item::Action(_, words) if words == "Devices ..."));
    }

    #[test]
    fn every_chosen_row_asks_what_menu_rs_says_it_asks() {
        fn walk(menu: &Menu, rows: &[Item], out: &mut Vec<(i32, Option<Signal>)>) {
            for row in rows {
                match row {
                    Item::List(_, under) => walk(menu, under, out),
                    Item::Action(id, _) => out.push((*id, menu.clicked(*id))),
                    Item::Said(_) | Item::Line => {}
                }
            }
        }
        let mut menu = Menu::default();
        menu.set_devices(&[device("Pixel 9")]);
        let mut chosen = Vec::new();
        walk(&menu, &items(&menu), &mut chosen);
        let signals: Vec<Option<Signal>> =
            chosen.iter().map(|(_, signal)| signal.clone()).collect();
        assert!(signals.contains(&Some(Signal::Open)));
        assert!(signals.contains(&Some(Signal::Quit)));
        assert!(signals.contains(&Some(Signal::Devices)));
        assert!(signals.contains(&Some(Signal::Disconnect("pixel 9".to_string()))));
        assert_eq!(chosen.len(), 4, "Disconnect, Devices, Open and Quit");
    }

    #[test]
    fn a_second_start_is_answered_opened_or_closing() {
        assert_eq!(open_answer(false), ANSWER_OPENED);
        assert_eq!(open_answer(true), ANSWER_CLOSING);
        assert_eq!(asked(Some(ANSWER_OPENED)), Asked::Opened);
        assert_eq!(asked(Some(ANSWER_CLOSING)), Asked::Closing);
        assert_eq!(asked(Some(0)), Asked::Unanswered);
        assert_eq!(asked(None), Asked::Unanswered);
    }

    /// A pretended clock: the time that has passed, moved on by each wait and each call.
    struct Clock(std::cell::Cell<Duration>);

    impl Clock {
        fn new() -> Self {
            Clock(std::cell::Cell::new(Duration::ZERO))
        }
        fn now(&self) -> Duration {
            self.0.get()
        }
        fn pass(&self, time: Duration) {
            self.0.set(self.0.get() + time);
        }
    }

    #[test]
    fn a_second_start_gets_the_name_when_it_is_free_and_asks_the_running_copy_otherwise() {
        let clock = Clock::new();
        let mut takes = vec![false, true].into_iter();
        let mut asks = 0;
        let mut pauses = 0;
        let claim = claim_name(
            true,
            || takes.next().expect("tried"),
            |wait| {
                asks += 1;
                clock.pass(CALL_TIMEOUT.min(wait));
                Asked::Closing
            },
            |wait| {
                pauses += 1;
                clock.pass(wait);
            },
            || clock.now(),
        );
        assert_eq!(claim, Claim::Ours);
        assert_eq!(
            (asks, pauses),
            (1, 1),
            "the copy was asked once, then the name was free"
        );
    }

    #[test]
    fn a_running_copy_that_opens_its_window_is_left_running() {
        let clock = Clock::new();
        let mut asks = 0;
        let claim = claim_name(
            true,
            || false,
            |_| {
                asks += 1;
                Asked::Opened
            },
            |_| {},
            || clock.now(),
        );
        assert_eq!(claim, Claim::Theirs);
        assert_eq!(asks, 1);
    }

    #[test]
    fn without_open_other_the_running_copy_is_not_asked() {
        let clock = Clock::new();
        let claim = claim_name(
            false,
            || false,
            |_| panic!("not asked"),
            |_| {},
            || clock.now(),
        );
        assert_eq!(claim, Claim::Theirs);
    }

    #[test]
    fn a_second_start_gives_up_after_ten_seconds_whatever_the_copy_answers() {
        let clock = Clock::new();
        let mut takes = 0;
        let mut waits = Vec::new();
        let claim = claim_name(
            true,
            || {
                takes += 1;
                false
            },
            |wait| {
                // An answer that never comes takes the whole wait it was given.
                waits.push(wait);
                clock.pass(wait);
                Asked::Unanswered
            },
            |wait| clock.pass(wait),
            || clock.now(),
        );
        assert_eq!(claim, Claim::Theirs, "ended as another copy's");
        assert!(clock.now() <= CLAIM_LIMIT, "{:?}", clock.now());
        assert!(
            clock.now() + CALL_TIMEOUT >= CLAIM_LIMIT,
            "it is tried for the whole time"
        );
        assert!(waits.iter().all(|wait| *wait <= CALL_TIMEOUT));
        assert!(takes > 1, "the name is tried again while the copy ends");
    }

    #[test]
    fn a_copy_that_is_ending_gives_the_name_up_in_time() {
        let clock = Clock::new();
        let mut takes = 0;
        let claim = claim_name(
            true,
            || {
                takes += 1;
                // The copy ends after about three seconds: the name is free then.
                clock.now() >= Duration::from_secs(3)
            },
            |_| Asked::Closing,
            |wait| clock.pass(wait),
            || clock.now(),
        );
        assert_eq!(claim, Claim::Ours);
        assert!(clock.now() < CLAIM_LIMIT);
        assert!(takes >= 2);
    }

    #[test]
    fn the_icon_is_put_on_the_taskbar_again_for_twenty_seconds() {
        let mut presence = Presence::default();
        assert!(!presence.on_taskbar());
        presence.wait();
        let tries = (0..RETRY_TRIES + 5).filter(|_| presence.tick()).count();
        assert_eq!(tries, RETRY_TRIES as usize);
        assert!(!presence.waiting());

        // Taken on the fifth try: the state changes once and is told once.
        let mut presence = Presence::default();
        presence.wait();
        for _ in 0..4 {
            assert!(presence.tick());
        }
        assert_eq!(presence.heard(true), Some(true));
        assert_eq!(
            presence.heard(true),
            None,
            "the same state is not told again"
        );
        assert!(!presence.waiting(), "no more tries once it is there");
        assert!(!presence.tick());
    }

    #[test]
    fn explorer_starting_anew_takes_the_icon_away_until_it_is_back() {
        let mut presence = Presence::default();
        assert_eq!(presence.heard(true), Some(true));
        // Explorer restarts: the icon is gone at once, and the app is told.
        assert_eq!(presence.heard(false), Some(false));
        assert!(!presence.on_taskbar());
        assert_eq!(presence.heard(false), None);
        // It is back when the taskbar takes it again.
        assert_eq!(presence.heard(true), Some(true));
    }

    #[test]
    fn the_window_is_looked_for_as_often_as_it_is_waited_for() {
        assert_eq!(RAISE_LOOKS, 30);
        assert_eq!(RAISE_GAP, Duration::from_millis(100));
    }
}
