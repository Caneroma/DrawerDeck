//! The words and the small rules of the Connections section that need no drawing:
//! what a time looks like, what a failed change says, which words a choice has, the
//! line a script runs with, the state of GitHub in a word or two, and a project as it
//! is added. Pure, so that the window's rules are tested without a window.

use deck_host::asks::book::Outcome;
use deck_host::asks::service::RecentAnswer;
use deck_host::connections::github::state::Status;
use deck_host::connections::handle::{HandleError, valid_project};
use deck_host::devices::shown_device_name;

/// Said when the last right of a device would be taken away.
pub const LAST_RIGHT_LINE: &str =
    "This is the only right this device has, so it cannot be taken away.";
/// Said under "Show on" when no phone or tablet is paired yet.
pub const NO_DEVICE_LINE: &str = "Connect a phone or tablet first";
/// Said under the answer switch, before it is switched on.
pub const ANSWER_WARNING: &str = "The commands, changed lines and questions of your AI chats are then shown on the devices that can answer. Nothing is answered by itself.";
/// Said under it too: what switching it on writes into Claude Code.
pub const ANSWER_SETTINGS_LINE: &str = "DrawerDeck adds one entry to Claude Code's settings file and takes it out again when you switch this off.";
/// Said under the question while Codex is on: its hooks file holds DrawerDeck's commands.
pub const ANSWER_CODEX_LINE: &str = "DrawerDeck's commands stay in Codex's hooks file while Codex is on, and come out when you switch it off.";

/// Under the devices of an AI program: one right serves every AI program.
pub const SHARED_RIGHT_LINE: &str = "Counts for all AI programs that are on.";
/// Where a script's "Try it" is dimmed: its alerts are off.
pub const SWITCH_FIRST_LINE: &str = "Switch it on first.";
/// The example of a script's line, the words it sends.
pub const EXAMPLE_WORDS: &str = "Backup is done";
/// The words a script's line is run with: the command of this PC, then `alert`.
pub const SCRIPT_COMMAND: &str = "drawerdeck";

/// How long ago a time was, in the words the window uses: "now", "5 min ago",
/// "2 h ago", "Yesterday", "3 days ago".
pub fn ago(now_ms: u64, then_ms: u64) -> String {
    let age = now_ms.saturating_sub(then_ms);
    const MINUTE: u64 = 60_000;
    const HOUR: u64 = 60 * MINUTE;
    const DAY: u64 = 24 * HOUR;
    if age < MINUTE {
        "now".to_string()
    } else if age < HOUR {
        format!("{} min ago", age / MINUTE)
    } else if age < DAY {
        format!("{} h ago", age / HOUR)
    } else if age < 2 * DAY {
        "Yesterday".to_string()
    } else {
        format!("{} days ago", age / DAY)
    }
}

/// What a failed change says under its section.
pub fn change_error(error: &HandleError) -> String {
    match error {
        HandleError::UnknownConnection => "That connection is not here.".to_string(),
        HandleError::Save => "Couldn't save the change.".to_string(),
        HandleError::Device => "Couldn't change that device.".to_string(),
        HandleError::Codex(sentence) => sentence.clone(),
        HandleError::LastRight => LAST_RIGHT_LINE.to_string(),
        HandleError::Project => {
            "Write a project as owner/name, for example river-dev/notes.".to_string()
        }
    }
}

/// The words of one matter of an AI chat's "Tell me when".
pub fn chat_matter_words(matter: &str) -> &'static str {
    match matter {
        "waits" => "It waits for my answer",
        "failed" => "It stopped with an error",
        "done" => "It is done",
        _ => "",
    }
}

/// The words of one of GitHub's "Tell me when" choices.
pub fn github_choice_words(choice: &str) -> &'static str {
    match choice {
        "review" => "A review waits for me",
        "build_failed" => "A build fails",
        "mention" => "Somebody mentions me",
        "approval" => "A release waits for my approval",
        _ => "",
    }
}

/// The command a script runs `drawerdeck alert` with on this PC. Inside an AppImage
/// it is the AppImage's own path, quoted when the path has a space; installed, the
/// command on the PATH.
pub fn command_for(appimage: Option<&str>) -> String {
    match appimage.filter(|path| !path.is_empty()) {
        None => SCRIPT_COMMAND.to_string(),
        Some(path) if path.contains(char::is_whitespace) => format!("\"{path}\""),
        Some(path) => path.to_string(),
    }
}

/// The whole line a script writes: the command, `alert` and the words in quotes.
pub fn script_line(command: &str, words: &str) -> String {
    format!("{command} alert \"{words}\"")
}

/// GitHub's state as one short line under its name in the list.
pub fn github_short(status: &Status) -> String {
    match status {
        Status::Unknown => "Not looked at yet".to_string(),
        Status::NoGh => "Tool gh is not on this PC".to_string(),
        Status::NotSignedIn => "Not signed in".to_string(),
        Status::SignedIn(login) => format!("Signed in as {login}"),
        Status::SigningIn(_) => "Signing in".to_string(),
        Status::TooOften => "GitHub asks for a pause".to_string(),
        Status::NoInternet => "No internet on this PC".to_string(),
        Status::Failed => "GitHub did not answer".to_string(),
    }
}

/// GitHub's row: its sign-in in words, with the switch's word beside it. Only before the
/// first check is "Not looked at yet" said, and only while its switch is on.
pub fn github_row_state(on: bool, status: &Status) -> String {
    match (status, on) {
        (Status::Unknown, false) => "Off".to_string(),
        (Status::SignedIn(login), true) => format!("Signed in as {login}"),
        (Status::SignedIn(_), false) => "Signed in, alerts off".to_string(),
        (other, _) => github_short(other),
    }
}

/// The minutes an alert comes before a meeting, as the three buttons show them.
pub const LEAD_MINUTES: [u32; 3] = [5, 10, 30];

/// The button of "Tell me before a meeting" that is chosen; none is 10 minutes, as the host reads it.
pub fn lead_index(lead: Option<u32>) -> usize {
    LEAD_MINUTES
        .iter()
        .position(|minutes| Some(*minutes) == lead)
        .unwrap_or(1)
}

/// Whether the title is hidden: the choice "titles" is kept on when the title shows.
pub fn titles_hidden(titles: bool) -> bool {
    !titles
}

/// What the alert says when the title is hidden.
pub fn hidden_line(minutes: u32) -> String {
    format!("The alert then only says: Meeting in {minutes} min.")
}

/// A meeting's time as the PC's clock shows it: hours and minutes with two digits each.
pub fn clock_text(hour: u32, minute: u32) -> String {
    format!("{hour:02}:{minute:02}")
}

/// The calendar's state in a word or two, for its row and its column's head. Nothing is
/// shown while there is no address; the sentence of the calendar says why when no meeting is next.
pub fn calendar_state(has_address: bool, on: bool, next: usize, sentence: &str) -> String {
    match (has_address, on, next) {
        (false, _, _) => "Not connected".to_string(),
        (true, false, _) => "Connected, alerts off".to_string(),
        (true, true, 0) => sentence.to_string(),
        (true, true, 1) => "Connected, 1 meeting next".to_string(),
        (true, true, n) => format!("Connected, {n} meetings next"),
    }
}

/// One of the last answers, with its device's name, its time and the program it came from:
/// "Allowed on River's phone, 14:05 (Claude Code)".
pub fn answered_title(answer: &RecentAnswer, device: &str, time: &str) -> String {
    let said = match answer.outcome {
        Outcome::Allowed => format!("Allowed on {device}, {time}"),
        Outcome::Denied => format!("Denied on {device}, {time}"),
        Outcome::Answered => format!("Answered on {device}, {time}"),
        Outcome::Elsewhere => format!("Answered on the PC, {time}"),
        Outcome::TooLate => format!("No answer in time, {time}"),
    };
    format!("{said} ({})", program_name(&answer.source))
}

/// The name a program is called by on the window: the source of an ask, as the host has it.
pub fn program_name(source: &str) -> &str {
    match source {
        "Claude" => "Claude Code",
        other => other,
    }
}

/// Said in place of a device's name when the device was removed since the answer.
pub const REMOVED_DEVICE: &str = "a removed device";

/// The names of the devices that can answer, as Devices and "What was answered" name them: the
/// names are shown over all paired devices, so two phones called alike keep apart.
pub fn answering_labels(devices: &[(&str, bool)]) -> Vec<String> {
    let all: Vec<&str> = devices.iter().map(|(name, _)| *name).collect();
    shown_device_names(&all)
        .into_iter()
        .zip(devices)
        .filter(|(_, (_, answers))| *answers)
        .map(|(label, _)| label)
        .collect()
}

/// The names of the paired devices as Devices shows them, in the order given.
pub fn shown_device_names(names: &[&str]) -> Vec<String> {
    names
        .iter()
        .map(|name| shown_device_name(name, names))
        .collect()
}

/// The name an answer's device is called by, from its id and the paired devices' (id, name).
pub fn answer_device(id: &str, devices: &[(&str, &str)]) -> String {
    let names: Vec<&str> = devices.iter().map(|(_, name)| *name).collect();
    match devices.iter().position(|(device, _)| *device == id) {
        Some(index) => shown_device_name(names[index], &names),
        None => REMOVED_DEVICE.to_string(),
    }
}

/// The projects as they stand after one is added, as `owner/name`. A project already in
/// the list is not added twice; one that is not `owner/name` is refused.
pub fn with_project(projects: &[String], text: &str) -> Result<Vec<String>, HandleError> {
    let project = text.trim();
    if !valid_project(project) {
        return Err(HandleError::Project);
    }
    let mut next = projects.to_vec();
    if !next.iter().any(|known| known == project) {
        next.push(project.to_string());
    }
    Ok(next)
}

/// The place of the "From" choice: 0 for all projects, 1 for only the listed ones.
/// An empty list is all projects, as the host reads it.
pub fn from_index(projects: &[String]) -> usize {
    usize::from(!projects.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_devices_that_can_answer_are_named_as_devices_names_them_over_all_paired_ones() {
        // Two phones named alike are told apart by the same suffix Devices shows, and the
        // names are taken over all paired devices, not only over those that answer.
        let names = [("Pixel 9", false), ("Pixel 9", true), ("Tablet", false)];
        let all: Vec<&str> = names.iter().map(|(name, _)| *name).collect();
        let shown = shown_device_names(&all);
        assert_eq!(answering_labels(&names), vec![shown[1].clone()]);
        assert_eq!(
            answering_labels(&[("Pixel 9", true), ("Tablet", false)]),
            vec!["Pixel 9".to_string()]
        );
        assert!(answering_labels(&[("Tablet", false)]).is_empty());
    }

    #[test]
    fn the_calendar_says_not_connected_then_alerts_off_then_how_many_meetings_are_next() {
        let none = "Connected, no meeting in the next two days.";
        assert_eq!(calendar_state(false, false, 0, none), "Not connected");
        assert_eq!(
            calendar_state(true, false, 2, none),
            "Connected, alerts off"
        );
        assert_eq!(
            calendar_state(true, true, 2, none),
            "Connected, 2 meetings next"
        );
        assert_eq!(
            calendar_state(true, true, 1, none),
            "Connected, 1 meeting next"
        );
        assert_eq!(
            calendar_state(true, true, 0, none),
            none,
            "the sentence says why"
        );
    }

    #[test]
    fn the_lead_is_one_of_three_buttons_and_none_is_ten_minutes() {
        assert_eq!(LEAD_MINUTES, [5, 10, 30]);
        assert_eq!(lead_index(None), 1);
        assert_eq!(lead_index(Some(30)), 2);
        assert_eq!(lead_index(Some(5)), 0);
    }

    #[test]
    fn hiding_the_title_is_the_title_choice_turned_round_and_says_the_minutes() {
        assert!(!titles_hidden(true));
        assert!(titles_hidden(false));
        assert_eq!(
            hidden_line(10),
            "The alert then only says: Meeting in 10 min."
        );
    }

    #[test]
    fn a_meeting_time_is_hours_and_minutes_with_two_digits() {
        assert_eq!(clock_text(9, 5), "09:05");
        assert_eq!(clock_text(14, 30), "14:30");
    }

    #[test]
    fn a_device_is_called_as_devices_calls_it_and_a_suffix_stays_only_with_a_twin() {
        assert_eq!(shown_device_names(&["Pixel 9 (14ef)"]), ["Pixel 9"]);
        assert_eq!(
            shown_device_names(&["Pixel 9 (14ef)", "Pixel 9 (a3b2)"]),
            ["Pixel 9 (14ef)", "Pixel 9 (a3b2)"]
        );
        assert_eq!(
            shown_device_names(&["River's phone", "Tablet"]),
            ["River's phone", "Tablet"]
        );
    }

    #[test]
    fn an_answer_names_its_device_and_a_removed_one_says_so() {
        let devices = [("e37697de-7249", "Pixel 9 (14ef)")];
        assert_eq!(answer_device("e37697de-7249", &devices), "Pixel 9");
        assert_eq!(answer_device("gone", &devices), "a removed device");
    }

    #[test]
    fn an_answer_is_said_with_its_device_and_its_time() {
        use deck_host::asks::book::Outcome;
        use deck_host::asks::service::RecentAnswer;
        let answer = |outcome, source: &str| RecentAnswer {
            outcome,
            device: "x".to_string(),
            at_ms: 0,
            first_line: "npm run lint".to_string(),
            source: source.to_string(),
        };
        assert_eq!(
            answered_title(
                &answer(Outcome::Allowed, "Claude"),
                "River's phone",
                "14:05"
            ),
            "Allowed on River's phone, 14:05 (Claude Code)"
        );
        assert_eq!(
            answered_title(&answer(Outcome::Denied, "OpenCode"), "Pixel 9", "10:05"),
            "Denied on Pixel 9, 10:05 (OpenCode)"
        );
        assert_eq!(
            answered_title(&answer(Outcome::Elsewhere, "Claude"), "", "11:00"),
            "Answered on the PC, 11:00 (Claude Code)"
        );
        assert_eq!(
            answered_title(&answer(Outcome::TooLate, "OpenCode"), "Tablet", "09:00"),
            "No answer in time, 09:00 (OpenCode)"
        );
    }

    #[test]
    fn github_says_who_it_is_signed_in_as_whatever_its_switch_says() {
        let river = Status::SignedIn("river-dev".to_string());
        assert_eq!(github_row_state(true, &river), "Signed in as river-dev");
        assert_eq!(github_row_state(false, &river), "Signed in, alerts off");
        assert_eq!(
            github_row_state(true, &Status::Unknown),
            "Not looked at yet"
        );
        assert_eq!(github_row_state(false, &Status::Unknown), "Off");
        assert_eq!(
            github_row_state(false, &Status::NotSignedIn),
            "Not signed in"
        );
    }

    #[test]
    fn a_time_is_now_then_minutes_hours_yesterday_and_days() {
        let now = 10_000_000_000;
        assert_eq!(ago(now, now - 20_000), "now");
        assert_eq!(ago(now, now - 5 * 60_000), "5 min ago");
        assert_eq!(ago(now, now - 2 * 3_600_000), "2 h ago");
        assert_eq!(ago(now, now - 30 * 3_600_000), "Yesterday");
        assert_eq!(ago(now, now - 3 * 86_400_000), "3 days ago");
        assert_eq!(
            ago(now, now + 5),
            "now",
            "a time ahead is now, never a negative age"
        );
    }

    #[test]
    fn a_failed_change_says_what_to_do_in_one_plain_sentence() {
        assert_eq!(
            change_error(&HandleError::LastRight),
            "This is the only right this device has, so it cannot be taken away."
        );
        assert_eq!(
            change_error(&HandleError::Save),
            "Couldn't save the change."
        );
        let hooks = "Codex's hooks file could not be written.";
        assert_eq!(change_error(&HandleError::Codex(hooks.to_string())), hooks);
        assert!(change_error(&HandleError::Project).ends_with('.'));
        for error in [
            HandleError::UnknownConnection,
            HandleError::Save,
            HandleError::Device,
            HandleError::Codex(hooks.to_string()),
            HandleError::LastRight,
            HandleError::Project,
        ] {
            let text = change_error(&error);
            assert!(!text.contains('!') && !text.contains('—'), "{text}");
        }
    }

    #[test]
    fn each_chat_matter_and_each_github_choice_has_its_words() {
        assert_eq!(chat_matter_words("waits"), "It waits for my answer");
        assert_eq!(chat_matter_words("failed"), "It stopped with an error");
        assert_eq!(chat_matter_words("done"), "It is done");
        assert_eq!(github_choice_words("review"), "A review waits for me");
        assert_eq!(github_choice_words("build_failed"), "A build fails");
        assert_eq!(github_choice_words("mention"), "Somebody mentions me");
        assert_eq!(github_choice_words("other"), "");
    }

    #[test]
    fn the_command_is_drawerdeck_unless_an_appimage_runs_the_window() {
        assert_eq!(command_for(None), "drawerdeck");
        assert_eq!(command_for(Some("")), "drawerdeck");
        assert_eq!(
            command_for(Some("/home/river/Apps/DrawerDeck-x86_64.AppImage")),
            "/home/river/Apps/DrawerDeck-x86_64.AppImage"
        );
        assert_eq!(
            command_for(Some("/home/river/My Apps/DrawerDeck.AppImage")),
            "\"/home/river/My Apps/DrawerDeck.AppImage\""
        );
    }

    #[test]
    fn the_script_line_is_the_command_alert_and_the_words_in_quotes() {
        assert_eq!(
            script_line("drawerdeck", EXAMPLE_WORDS),
            "drawerdeck alert \"Backup is done\""
        );
    }

    #[test]
    fn github_is_one_short_line_in_each_state() {
        assert_eq!(github_short(&Status::NotSignedIn), "Not signed in");
        assert_eq!(
            github_short(&Status::SignedIn("river-dev".into())),
            "Signed in as river-dev"
        );
        assert_eq!(
            github_short(&Status::SigningIn(String::new())),
            "Signing in"
        );
        assert_eq!(github_short(&Status::NoGh), "Tool gh is not on this PC");
        for status in [
            Status::Unknown,
            Status::TooOften,
            Status::NoInternet,
            Status::Failed,
        ] {
            let line = github_short(&status);
            assert!(!line.is_empty() && line.chars().count() < 40, "{line}");
        }
    }

    #[test]
    fn a_project_is_added_as_owner_slash_name_once() {
        let list = vec!["river-dev/deck-site".to_string()];
        assert_eq!(
            with_project(&list, "  river-dev/notes "),
            Ok(vec![
                "river-dev/deck-site".to_string(),
                "river-dev/notes".to_string()
            ])
        );
        assert_eq!(with_project(&list, "river-dev/deck-site"), Ok(list.clone()));
        assert_eq!(with_project(&list, "notes"), Err(HandleError::Project));
        assert_eq!(with_project(&list, "a/b/c"), Err(HandleError::Project));
        assert_eq!(with_project(&list, ""), Err(HandleError::Project));
    }

    #[test]
    fn only_these_is_chosen_only_when_a_project_is_listed() {
        assert_eq!(from_index(&[]), 0, "no project: all of them");
        assert_eq!(from_index(&["a/b".to_string()]), 1);
    }
}
