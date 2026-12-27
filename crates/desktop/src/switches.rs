//! The switch in Settings that decides the power right of the paired phones: the power
//! buttons. It decides its right for every phone in the list: on gives it to each phone,
//! off takes it from each phone, and a phone paired later gets it while the switch is on.
//! The AI chats right is not decided here: Connections gives and takes it per device, and
//! this file never touches it. The rights themselves are stored per phone in the host
//! (`Scope::SystemPower`).

use deck_protocol::Scope;

/// One paired phone: its id and whether it has the power right now.
pub type Phone<'a> = (&'a str, bool);

/// The change one phone needs: the right to set, with its new value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    pub id: String,
    pub set: Vec<(Scope, bool)>,
}

/// A change that could not be made: the phone, what it was to get, and the reason.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refused {
    pub id: String,
    pub set: Vec<(Scope, bool)>,
    pub error: String,
}

/// The changes that make every phone match the switch. Phones that already match are
/// left out.
pub fn changes(phones: &[Phone<'_>], power: bool) -> Vec<Change> {
    phones
        .iter()
        .filter(|(_, has)| *has != power)
        .map(|(id, _)| Change {
            id: (*id).to_string(),
            set: vec![(Scope::SystemPower, power)],
        })
        .collect()
}

/// Makes every phone match the switch, one phone at a time with `set`. Stops at the
/// first phone that cannot be changed; the phones after it are left as they are until
/// the next try.
pub fn settle<F>(phones: &[Phone<'_>], power: bool, mut set: F) -> Result<(), Refused>
where
    F: FnMut(&str, &[(Scope, bool)]) -> Result<(), String>,
{
    for Change { id, set: rights } in changes(phones, power) {
        if let Err(error) = set(&id, &rights) {
            return Err(Refused {
                id,
                set: rights,
                error,
            });
        }
    }
    Ok(())
}

/// The power switch's value at the first start with this version, when it has never
/// been stored: on only if every phone already has the power right. With no phones
/// it is off, and so it is when only some of them have it.
pub fn first_start(phones: &[Phone<'_>]) -> bool {
    !phones.is_empty() && phones.iter().all(|(_, has)| *has)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn power_on_gives_the_power_right_to_each_phone_that_lacks_it() {
        let phones = [("a", false), ("b", true), ("c", false)];
        assert_eq!(
            changes(&phones, true),
            [
                Change {
                    id: "a".to_string(),
                    set: vec![(Scope::SystemPower, true)]
                },
                Change {
                    id: "c".to_string(),
                    set: vec![(Scope::SystemPower, true)]
                },
            ]
        );
    }

    #[test]
    fn power_off_takes_the_power_right_from_each_phone_that_has_it() {
        let phones = [("a", false), ("b", true), ("c", true)];
        assert_eq!(
            changes(&phones, false),
            [
                Change {
                    id: "b".to_string(),
                    set: vec![(Scope::SystemPower, false)]
                },
                Change {
                    id: "c".to_string(),
                    set: vec![(Scope::SystemPower, false)]
                },
            ]
        );
    }

    #[test]
    fn phones_that_already_match_the_switch_are_left_alone() {
        assert!(changes(&[("a", true)], true).is_empty());
        assert!(changes(&[("a", false)], false).is_empty());
        assert!(changes(&[], true).is_empty());
    }

    #[test]
    fn settle_changes_each_phone_that_lacks_the_right_and_reports_success() {
        let mut asked = Vec::new();
        let result = settle(&[("a", false), ("b", true)], true, |id, set| {
            asked.push((id.to_string(), set.to_vec()));
            Ok(())
        });
        assert_eq!(result, Ok(()));
        assert_eq!(asked, [("a".to_string(), vec![(Scope::SystemPower, true)])]);
    }

    #[test]
    fn settle_stops_at_the_first_phone_that_cannot_be_changed() {
        let mut asked = Vec::new();
        let result = settle(
            &[("a", false), ("b", false), ("c", false)],
            true,
            |id, _| {
                asked.push(id.to_string());
                if id == "b" {
                    Err("nope".to_string())
                } else {
                    Ok(())
                }
            },
        );
        assert_eq!(
            result,
            Err(Refused {
                id: "b".to_string(),
                set: vec![(Scope::SystemPower, true)],
                error: "nope".to_string(),
            })
        );
        assert_eq!(asked, ["a", "b"], "c is left for a later try");
    }

    #[test]
    fn power_first_start_with_no_phones_is_off() {
        assert!(!first_start(&[]));
    }

    #[test]
    fn power_first_start_with_every_phone_holding_the_right_is_on() {
        assert!(first_start(&[("a", true), ("b", true)]));
    }
}
