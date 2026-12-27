//! The info tiles' values: what a disk, an AI limit, the days to a date and the time in
//! another city show. `values` makes each value from plain data; `service` reads the
//! sources and keeps the values for the devices that watch the buttons. This module
//! says what a device may see of a value.

pub mod script;
pub mod service;
pub mod values;

use deck_protocol::{InfoKind, InfoValue};

use crate::macros::info::Shows;

/// What a connection may see of the sources of the info tiles: the disks need the system
/// right, an AI limit needs the usage right, GitHub's tiles need that connection on and the
/// device in its list, the calendar's the same for the calendar. The days, the cities and
/// the scripts need nothing more.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InfoRights {
    pub system: bool,
    pub usage: bool,
    pub github: bool,
    pub calendar: bool,
}

/// What a device with `rights` gets for a tile of the kind `shows` (its word, as the
/// catalogue has it) whose value is `value`, none while nothing was read. A device without
/// the right gets "Off on this device" even with no value, and nothing of the value; a kind
/// it does not know is off too. With the right, the value is as it is, none included.
pub fn for_device(shows: &str, value: Option<InfoValue>, rights: InfoRights) -> Option<InfoValue> {
    let allowed = match Shows::parse(shows) {
        Some(Shows::Disk) => rights.system,
        Some(Shows::Limit) => rights.usage,
        Some(Shows::Days | Shows::City | Shows::Script) => true,
        Some(Shows::Reviews | Shows::Build) => rights.github,
        Some(Shows::Meeting) => rights.calendar,
        None => false,
    };
    if allowed {
        return value;
    }
    Some(InfoValue {
        value: String::new(),
        line: "Off on this device".to_string(),
        meter: None,
        warn: false,
        at_ms: 0,
        kind: InfoKind::Old as i32,
        zone: String::new(),
    })
}

#[cfg(test)]
mod tests {
    use deck_protocol::{InfoKind, InfoValue};

    use super::{InfoRights, for_device};

    fn shown() -> Option<InfoValue> {
        Some(InfoValue {
            value: "94%".into(),
            line: "Almost full".into(),
            meter: Some(0.94),
            warn: true,
            at_ms: 42,
            kind: InfoKind::Ok as i32,
            zone: String::new(),
        })
    }

    fn rights(system: bool, usage: bool, github: bool, calendar: bool) -> InfoRights {
        InfoRights {
            system,
            usage,
            github,
            calendar,
        }
    }

    /// The line a device sees for a tile with no value yet.
    fn line_without_value(kind: &str, rights: InfoRights) -> Option<String> {
        for_device(kind, None, rights).map(|value| value.line)
    }

    #[test]
    fn each_kind_needs_only_its_own_right() {
        let none = rights(false, false, false, false);
        let system = rights(true, false, false, false);
        let usage = rights(false, true, false, false);
        assert_eq!(for_device("disk", shown(), system), shown());
        assert_eq!(
            for_device("disk", shown(), usage).map(|v| v.line),
            Some("Off on this device".to_string())
        );
        assert_eq!(for_device("limit", shown(), usage), shown());
        assert_eq!(
            for_device("limit", shown(), system).map(|v| v.line),
            Some("Off on this device".to_string())
        );
        for rights in [none, system, usage] {
            assert_eq!(for_device("days", shown(), rights), shown());
            assert_eq!(for_device("city", shown(), rights), shown());
            assert_eq!(for_device("script", shown(), rights), shown());
        }
    }

    #[test]
    fn github_tiles_need_github_and_the_calendar_tile_the_calendar() {
        let github = rights(false, false, true, false);
        let calendar = rights(false, false, false, true);
        let everything = rights(true, true, true, true);
        assert_eq!(for_device("reviews", shown(), github), shown());
        assert_eq!(for_device("build", shown(), github), shown());
        assert_eq!(for_device("meeting", shown(), calendar), shown());
        assert_eq!(
            for_device("reviews", shown(), calendar).map(|v| v.line),
            Some("Off on this device".to_string())
        );
        assert_eq!(
            for_device("build", shown(), calendar).map(|v| v.line),
            Some("Off on this device".to_string())
        );
        assert_eq!(
            for_device("meeting", shown(), github).map(|v| v.line),
            Some("Off on this device".to_string())
        );
        assert_eq!(for_device("meeting", shown(), everything), shown());
    }

    #[test]
    fn a_hidden_value_says_nothing_of_the_value() {
        let hidden = for_device("disk", shown(), rights(false, true, false, false)).unwrap();
        assert_eq!(hidden.value, "");
        assert_eq!(hidden.meter, None);
        assert!(!hidden.warn);
        assert_eq!(hidden.at_ms, 0);
        assert_eq!(hidden.kind, InfoKind::Old as i32);
        assert!(!format!("{hidden:?}").contains("94%"));
        let hidden_build = for_device("build", shown(), rights(true, true, false, true));
        assert!(!format!("{hidden_build:?}").contains("94%"));
    }

    #[test]
    fn without_the_right_a_device_is_off_even_before_any_reading() {
        // No value yet: a device without the right still learns that it is off.
        assert_eq!(
            line_without_value("disk", rights(false, true, false, false)).unwrap(),
            "Off on this device"
        );
        assert_eq!(
            line_without_value("limit", rights(true, false, false, false)).unwrap(),
            "Off on this device"
        );
        assert_eq!(
            line_without_value("reviews", rights(true, true, false, true)).unwrap(),
            "Off on this device"
        );
        assert_eq!(
            line_without_value("meeting", rights(true, true, true, false)).unwrap(),
            "Off on this device"
        );
        // With the right and no reading, there is still nothing to show.
        assert_eq!(
            for_device("disk", None, rights(true, false, false, false)),
            None
        );
        assert_eq!(
            for_device("reviews", None, rights(false, false, true, false)),
            None
        );
    }

    #[test]
    fn a_kind_it_does_not_know_is_not_shown() {
        let everything = rights(true, true, true, true);
        assert_eq!(
            for_device("unknown", shown(), everything).map(|v| v.line),
            Some("Off on this device".to_string())
        );
    }
}
