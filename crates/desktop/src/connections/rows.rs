//! The rows of the Connections list, as pure rules: which row is open, when an open row's
//! parts stand in two columns, where the card scrolls, and the line under each name, which
//! says what is inside and how it stands, also while it is off. Pure, so the rules are tested
//! without a window.

use deck_host::connections::github::state::Status;

use super::words;

/// The list is at most this wide; the window's rest stays empty.
pub const LIST_WIDTH: f32 = 760.0;
/// A closed row is this high (the raised face); its side shows 4 px under it.
pub const ROW_HEIGHT: f32 = 64.0;
/// The side of a raised row under its face.
pub const ROW_SIDE: f32 = 4.0;
/// The sunk part of an open row is in two columns from this width on.
pub const TWO_COLUMNS_FROM: f32 = 640.0;

/// The row that is open after a press on `row`: a press on the open row closes it, a press
/// on another row opens that one (one row at a time), and Escape closes whatever is open.
pub fn toggled(open: Option<&'static str>, row: &'static str) -> Option<&'static str> {
    if open == Some(row) { None } else { Some(row) }
}

/// Whether the sunk part of an open row stands in two columns: 640 px wide or more.
pub fn two_columns(width: f32) -> bool {
    width >= TWO_COLUMNS_FROM
}

/// Where an opened card is brought into view: the whole card when it fits the view, else its
/// head at the top. Returns true for the head at the top.
pub fn head_first(card_height: f32, view_height: f32) -> bool {
    card_height > view_height
}

/// Whether a note said under an open row stays: only while the same row is open. A note of one
/// row never shows under another.
pub fn note_stays(open_before: Option<&str>, open_now: Option<&str>) -> bool {
    open_before == open_now
}

/// The width of the list in a window of `available` px.
pub fn list_width(available: f32) -> f32 {
    available.min(LIST_WIDTH)
}

/// Who can answer an AI program's chats: nobody, one device by its name, or several by their count.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answering {
    Nobody,
    One(String),
    Many(usize),
}

/// Said under Codex until its first event came: the hook is switched on but not yet trusted in Codex.
pub const CODEX_TRUST_LINE: &str = "One step in Codex: type /hooks and trust DrawerDeck.";

/// The line of a row that is still experimental, such as Discord's: not yet fully tested.
pub fn experimental(line: &str) -> String {
    format!("Experimental. {line}")
}

/// The line under an AI program's name. Off, it says what is inside; on, who can answer.
/// Antigravity has no answer switch, so on it says "Alerts only".
/// Which devices see the AI chats: no device is paired, paired but none sees them, or some do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Seeing {
    NoDevice,
    NoneSees,
    SomeSee,
}

pub fn ai_line(
    name: &str,
    on: bool,
    found: Option<bool>,
    answering: &Answering,
    switching: bool,
    seeing: Seeing,
) -> String {
    if found == Some(false) {
        return "Not on this PC".to_string();
    }
    if !on {
        return match name {
            "Antigravity" => "Off. Alerts when a chat is done",
            _ => "Off. Alerts and answering from your phone",
        }
        .to_string();
    }
    // With no device that sees the chats, that is the main thing to say, for every program.
    match seeing {
        Seeing::NoDevice => return "On. Connect a phone or tablet first".to_string(),
        Seeing::NoneSees => return "On. No device sees the chats yet".to_string(),
        Seeing::SomeSee => {}
    }
    if name == "Antigravity" {
        return "On. Alerts only".to_string();
    }
    if switching {
        return "On. One moment".to_string();
    }
    match answering {
        Answering::Nobody => "On. Your devices can't answer yet".to_string(),
        Answering::One(device) => format!("On. {device} can answer"),
        Answering::Many(count) => format!("On. {count} devices can answer"),
    }
}

/// The line under GitHub's name: not signed in comes first; off it says what is inside; on,
/// its sign-in in words.
pub fn github_line(on: bool, status: &Status) -> String {
    match status {
        Status::NotSignedIn => "Not signed in. Reviews, failed builds and mentions".to_string(),
        _ if !on => "Off. Reviews, failed builds and mentions".to_string(),
        _ => words::github_row_state(on, status),
    }
}

/// The words of a meeting's lead, as the line says them: "ten minutes".
pub fn lead_words(minutes: u32) -> String {
    match minutes {
        5 => "five minutes".to_string(),
        10 => "ten minutes".to_string(),
        30 => "thirty minutes".to_string(),
        other => format!("{other} minutes"),
    }
}

/// The line under Google Calendar's name. Without an address it says what it would do; off,
/// the same with "Off"; on, the calendar's state. The lead is the one set, else ten minutes.
pub fn calendar_line(
    has_address: bool,
    on: bool,
    lead: Option<u32>,
    next: usize,
    sentence: &str,
) -> String {
    let minutes = words::LEAD_MINUTES[words::lead_index(lead)];
    let inside = format!("Your next meeting, {} before", lead_words(minutes));
    if !has_address {
        return format!("Not connected. {inside}");
    }
    if !on {
        return format!("Off. {inside}");
    }
    words::calendar_state(true, true, next, sentence)
}

/// The line under "Your own scripts": off, what is inside; on, the last alert and its age.
pub fn scripts_line(on: bool, last_alert: Option<&str>) -> String {
    match (on, last_alert) {
        (false, _) => "Off. Alerts from scripts you wrote".to_string(),
        (true, Some(ago)) => format!("On. Last alert {ago}"),
        (true, None) => "On. No alert yet".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_press_opens_a_row_and_a_press_on_the_open_one_closes_it() {
        assert_eq!(toggled(None, "OpenCode"), Some("OpenCode"));
        assert_eq!(toggled(Some("OpenCode"), "OpenCode"), None);
    }

    #[test]
    fn opening_another_row_closes_the_open_one() {
        assert_eq!(toggled(Some("Claude Code"), "OpenCode"), Some("OpenCode"));
    }

    #[test]
    fn the_sunk_part_has_two_columns_from_640_wide_on() {
        assert!(!two_columns(639.0));
        assert!(two_columns(640.0));
        assert!(two_columns(728.0));
    }

    #[test]
    fn a_card_higher_than_the_view_shows_its_head_at_the_top() {
        assert!(!head_first(500.0, 600.0));
        assert!(head_first(700.0, 600.0));
    }

    #[test]
    fn the_list_is_at_most_760_wide() {
        assert_eq!(list_width(1000.0), 760.0);
        assert_eq!(list_width(640.0), 640.0);
    }

    #[test]
    fn an_ai_program_off_says_what_is_inside() {
        let none = Answering::Nobody;
        assert_eq!(
            ai_line(
                "Claude Code",
                false,
                Some(true),
                &none,
                false,
                Seeing::SomeSee
            ),
            "Off. Alerts and answering from your phone"
        );
        assert_eq!(
            ai_line("OpenCode", false, None, &none, false, Seeing::SomeSee),
            "Off. Alerts and answering from your phone"
        );
        assert_eq!(
            ai_line(
                "Antigravity",
                false,
                Some(true),
                &none,
                false,
                Seeing::SomeSee
            ),
            "Off. Alerts when a chat is done"
        );
    }

    #[test]
    fn an_ai_program_on_says_who_can_answer() {
        assert_eq!(
            ai_line(
                "Claude Code",
                true,
                Some(true),
                &Answering::Nobody,
                false,
                Seeing::SomeSee
            ),
            "On. Your devices can't answer yet"
        );
        assert_eq!(
            ai_line(
                "Claude Code",
                true,
                Some(true),
                &Answering::One("Pixel 9".into()),
                false,
                Seeing::SomeSee
            ),
            "On. Pixel 9 can answer"
        );
        assert_eq!(
            ai_line(
                "Claude Code",
                true,
                Some(true),
                &Answering::Many(2),
                false,
                Seeing::SomeSee
            ),
            "On. 2 devices can answer"
        );
        assert_eq!(
            ai_line(
                "Antigravity",
                true,
                Some(true),
                &Answering::Nobody,
                false,
                Seeing::SomeSee
            ),
            "On. Alerts only"
        );
    }

    #[test]
    fn a_program_on_while_no_device_sees_the_chats_says_so_for_every_program() {
        for name in ["Claude Code", "OpenCode", "Antigravity"] {
            assert_eq!(
                ai_line(
                    name,
                    true,
                    Some(true),
                    &Answering::Nobody,
                    false,
                    Seeing::NoneSees
                ),
                "On. No device sees the chats yet"
            );
        }
    }

    #[test]
    fn a_program_on_with_no_paired_device_says_to_connect_one() {
        assert_eq!(
            ai_line(
                "Claude Code",
                true,
                Some(true),
                &Answering::Nobody,
                false,
                Seeing::NoDevice
            ),
            "On. Connect a phone or tablet first"
        );
        assert_eq!(
            ai_line(
                "Antigravity",
                true,
                Some(true),
                &Answering::Nobody,
                false,
                Seeing::NoDevice
            ),
            "On. Connect a phone or tablet first"
        );
    }

    #[test]
    fn off_and_not_on_this_pc_say_their_words_before_the_devices() {
        assert_eq!(
            ai_line(
                "Claude Code",
                false,
                Some(true),
                &Answering::Nobody,
                false,
                Seeing::NoDevice
            ),
            "Off. Alerts and answering from your phone"
        );
        assert_eq!(
            ai_line(
                "OpenCode",
                true,
                Some(false),
                &Answering::Nobody,
                false,
                Seeing::NoneSees
            ),
            "Not on this PC"
        );
    }

    #[test]
    fn a_note_stays_under_its_row_and_goes_when_another_row_opens() {
        assert!(note_stays(Some("OpenCode"), Some("OpenCode")));
        assert!(!note_stays(Some("OpenCode"), Some("Claude Code")));
        assert!(!note_stays(Some("OpenCode"), None));
    }

    #[test]
    fn an_ai_program_whose_switch_is_being_written_says_one_moment() {
        assert_eq!(
            ai_line(
                "Claude Code",
                true,
                Some(true),
                &Answering::Nobody,
                true,
                Seeing::SomeSee
            ),
            "On. One moment"
        );
        assert_eq!(
            ai_line(
                "Claude Code",
                false,
                Some(true),
                &Answering::Nobody,
                true,
                Seeing::SomeSee
            ),
            "Off. Alerts and answering from your phone"
        );
    }

    #[test]
    fn an_ai_program_not_on_this_pc_says_so_whatever_its_switch() {
        assert_eq!(
            ai_line(
                "Antigravity",
                false,
                Some(false),
                &Answering::Nobody,
                false,
                Seeing::SomeSee
            ),
            "Not on this PC"
        );
        assert_eq!(
            ai_line(
                "OpenCode",
                true,
                Some(false),
                &Answering::Many(2),
                false,
                Seeing::SomeSee
            ),
            "Not on this PC"
        );
    }

    #[test]
    fn github_not_signed_in_comes_before_off() {
        assert_eq!(
            github_line(false, &Status::NotSignedIn),
            "Not signed in. Reviews, failed builds and mentions"
        );
        assert_eq!(
            github_line(false, &Status::SignedIn("river-dev".into())),
            "Off. Reviews, failed builds and mentions"
        );
        assert_eq!(
            github_line(true, &Status::SignedIn("river-dev".into())),
            "Signed in as river-dev"
        );
    }

    #[test]
    fn the_calendar_line_says_its_lead_when_it_is_not_on_or_connected() {
        assert_eq!(
            calendar_line(false, false, Some(10), 0, ""),
            "Not connected. Your next meeting, ten minutes before"
        );
        assert_eq!(
            calendar_line(true, false, Some(30), 0, ""),
            "Off. Your next meeting, thirty minutes before"
        );
        assert_eq!(
            calendar_line(true, false, None, 0, ""),
            "Off. Your next meeting, ten minutes before"
        );
        assert_eq!(
            calendar_line(true, true, Some(5), 2, ""),
            "Connected, 2 meetings next"
        );
    }

    #[test]
    fn your_own_scripts_say_their_last_alert_when_on() {
        assert_eq!(
            scripts_line(false, Some("2 h ago")),
            "Off. Alerts from scripts you wrote"
        );
        assert_eq!(
            scripts_line(true, Some("2 h ago")),
            "On. Last alert 2 h ago"
        );
        assert_eq!(scripts_line(true, None), "On. No alert yet");
    }
}
