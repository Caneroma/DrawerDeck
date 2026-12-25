//! The two switches in Settings that decide rights of the paired phones: the power
//! buttons and the AI chats. Each switch decides its right for every phone in the
//! list: on gives it to each phone, off takes it from each phone, and a phone paired
//! later gets it while the switch is on. Nobody gets more than the switches allow.
//! A phone that needs both changes gets them in one step, so its live connection is
//! closed once. The rights themselves are stored per phone in the host
//! (`Scope::SystemPower`, `Scope::ChatsRead`).

use deck_protocol::Scope;

/// The two rights the switches decide, as one phone has them now, or as a switch wants them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rights {
    pub power: bool,
    pub chats: bool,
}

/// One paired phone: its id and the rights it has now.
pub type Phone<'a> = (&'a str, Rights);

/// The chats switch is off the first time, whatever the phones hold.
pub const CHATS_START_ON: bool = false;

/// The change one phone needs: the rights to set, each with its new value. Only the
/// rights that differ are listed.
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

/// The changes that make every phone match both switches. Phones that already
/// match are left out.
pub fn changes(phones: &[Phone<'_>], wanted: Rights) -> Vec<Change> {
    phones
        .iter()
        .filter_map(|(id, has)| {
            let mut set = Vec::new();
            if has.power != wanted.power {
                set.push((Scope::SystemPower, wanted.power));
            }
            if has.chats != wanted.chats {
                set.push((Scope::ChatsRead, wanted.chats));
            }
            (!set.is_empty()).then(|| Change {
                id: (*id).to_string(),
                set,
            })
        })
        .collect()
}

/// Makes every phone match the switches, one phone at a time with `set`, which gets
/// the rights of one change together. Stops at the first phone that cannot be
/// changed; the phones after it are left as they are until the next try.
pub fn settle<F>(phones: &[Phone<'_>], wanted: Rights, mut set: F) -> Result<(), Refused>
where
    F: FnMut(&str, &[(Scope, bool)]) -> Result<(), String>,
{
    for Change { id, set: rights } in changes(phones, wanted) {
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

/// Names the rights of a change for a line under the box: "the power buttons",
/// "AI chats", or both.
pub fn describe(set: &[(Scope, bool)]) -> &'static str {
    let power = set.iter().any(|(scope, _)| *scope == Scope::SystemPower);
    let chats = set.iter().any(|(scope, _)| *scope == Scope::ChatsRead);
    match (power, chats) {
        (true, true) => "the power buttons and AI chats",
        (true, false) => "the power buttons",
        _ => "AI chats",
    }
}

/// The power switch's value at the first start with this version, when it has never
/// been stored: on only if every phone already has the power right. With no phones
/// it is off, and so it is when only some of them have it.
pub fn first_start(phones: &[Phone<'_>]) -> bool {
    !phones.is_empty() && phones.iter().all(|(_, has)| has.power)
}

#[cfg(test)]
mod tests {
    use super::*;

    const NONE: Rights = Rights {
        power: false,
        chats: false,
    };
    const POWER: Rights = Rights {
        power: true,
        chats: false,
    };
    const CHATS: Rights = Rights {
        power: false,
        chats: true,
    };
    const BOTH: Rights = Rights {
        power: true,
        chats: true,
    };

    fn power_on() -> Rights {
        Rights {
            power: true,
            chats: CHATS_START_ON,
        }
    }

    #[test]
    fn power_on_gives_the_power_right_to_each_phone_that_lacks_it() {
        let phones = [("a", NONE), ("b", POWER), ("c", NONE)];
        assert_eq!(
            changes(&phones, power_on()),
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
        let phones = [("a", NONE), ("b", POWER), ("c", POWER)];
        let off = Rights {
            power: false,
            chats: false,
        };
        assert_eq!(
            changes(&phones, off),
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
    fn chats_on_gives_the_chats_right_to_each_phone_that_lacks_it() {
        let phones = [("a", NONE), ("b", CHATS)];
        let wanted = Rights {
            power: false,
            chats: true,
        };
        assert_eq!(
            changes(&phones, wanted),
            [Change {
                id: "a".to_string(),
                set: vec![(Scope::ChatsRead, true)]
            }]
        );
    }

    #[test]
    fn chats_off_takes_the_chats_right_from_each_phone_that_has_it_even_one_that_is_away() {
        // A phone that is away is in the list too: its stored right is changed all the same.
        let phones = [("here", CHATS), ("away", CHATS), ("plain", NONE)];
        let off = Rights {
            power: false,
            chats: false,
        };
        assert_eq!(
            changes(&phones, off),
            [
                Change {
                    id: "here".to_string(),
                    set: vec![(Scope::ChatsRead, false)]
                },
                Change {
                    id: "away".to_string(),
                    set: vec![(Scope::ChatsRead, false)]
                },
            ]
        );
    }

    #[test]
    fn a_phone_paired_while_a_switch_is_on_gets_only_that_right() {
        let phones = [("old", POWER), ("new", NONE)];
        assert_eq!(
            changes(&phones, power_on()),
            [Change {
                id: "new".to_string(),
                set: vec![(Scope::SystemPower, true)]
            }]
        );
        let phones = [("old", CHATS), ("new", NONE)];
        let chats_on = Rights {
            power: false,
            chats: true,
        };
        assert_eq!(
            changes(&phones, chats_on),
            [Change {
                id: "new".to_string(),
                set: vec![(Scope::ChatsRead, true)]
            }]
        );
    }

    #[test]
    fn both_switches_on_give_a_phone_both_rights_in_one_change() {
        let phones = [("a", NONE), ("b", POWER), ("c", CHATS), ("d", BOTH)];
        let both_on = BOTH;
        assert_eq!(
            changes(&phones, both_on),
            [
                Change {
                    id: "a".to_string(),
                    set: vec![(Scope::SystemPower, true), (Scope::ChatsRead, true)]
                },
                Change {
                    id: "b".to_string(),
                    set: vec![(Scope::ChatsRead, true)]
                },
                Change {
                    id: "c".to_string(),
                    set: vec![(Scope::SystemPower, true)]
                },
            ],
            "a phone with neither right is changed once, for both"
        );
    }

    #[test]
    fn phones_that_already_match_both_switches_are_left_alone() {
        assert!(changes(&[("a", BOTH)], BOTH).is_empty());
        assert!(changes(&[("a", NONE)], NONE).is_empty());
        assert!(changes(&[], BOTH).is_empty());
        assert!(changes(&[("a", POWER)], POWER).is_empty());
    }

    #[test]
    fn the_chats_switch_is_off_at_the_first_start_even_with_power_on_and_phones_paired() {
        const { assert!(!CHATS_START_ON) };
        // Phones that have the power right from before, but never the chats right: the
        // chats switch at its start value changes nothing for them.
        let phones = [("old", POWER), ("older", POWER)];
        let start = Rights {
            power: true,
            chats: CHATS_START_ON,
        };
        assert!(changes(&phones, start).is_empty());
    }

    #[test]
    fn settle_changes_each_phone_that_lacks_a_right_and_reports_success() {
        let phones = [("a", NONE), ("b", POWER), ("c", NONE)];
        let mut asked = Vec::new();
        let result = settle(&phones, power_on(), |id, set| {
            asked.push((id.to_string(), set.to_vec()));
            Ok(())
        });
        assert_eq!(result, Ok(()));
        assert_eq!(
            asked,
            [
                ("a".to_string(), vec![(Scope::SystemPower, true)]),
                ("c".to_string(), vec![(Scope::SystemPower, true)]),
            ]
        );
    }

    #[test]
    fn settle_with_every_phone_matching_changes_nothing() {
        let phones = [("a", BOTH)];
        let result = settle(&phones, BOTH, |_, _| panic!("nothing to change"));
        assert_eq!(result, Ok(()));
        assert_eq!(settle(&[], BOTH, |_, _| panic!("no phones")), Ok(()));
    }

    #[test]
    fn settle_stops_at_the_first_phone_that_cannot_be_changed_and_says_what_it_was_to_get() {
        let phones = [("a", NONE), ("b", NONE), ("c", NONE)];
        let mut asked = Vec::new();
        let result = settle(&phones, CHATS, |id, _| {
            asked.push(id.to_string());
            if id == "b" {
                Err("the host refused".to_string())
            } else {
                Ok(())
            }
        });
        assert_eq!(
            result,
            Err(Refused {
                id: "b".to_string(),
                set: vec![(Scope::ChatsRead, true)],
                error: "the host refused".to_string(),
            })
        );
        assert_eq!(asked, ["a", "b"], "c is left for a later try");
    }

    #[test]
    fn a_refused_change_names_the_rights_it_was_to_give() {
        assert_eq!(describe(&[(Scope::SystemPower, true)]), "the power buttons");
        assert_eq!(describe(&[(Scope::ChatsRead, false)]), "AI chats");
        assert_eq!(
            describe(&[(Scope::SystemPower, true), (Scope::ChatsRead, true)]),
            "the power buttons and AI chats"
        );
    }

    #[test]
    fn power_first_start_with_no_phones_is_off() {
        assert!(!first_start(&[]));
    }

    #[test]
    fn power_first_start_with_no_phone_holding_the_right_is_off() {
        assert!(!first_start(&[("a", NONE), ("b", CHATS)]));
    }

    #[test]
    fn power_first_start_with_every_phone_holding_the_right_is_on() {
        assert!(first_start(&[("a", POWER), ("b", BOTH)]));
    }

    #[test]
    fn power_first_start_with_only_some_phones_holding_it_is_off_and_takes_it_from_them() {
        let phones = [("a", POWER), ("b", NONE)];
        assert!(!first_start(&phones));
        let off = Rights {
            power: false,
            chats: false,
        };
        assert_eq!(
            changes(&phones, off),
            [Change {
                id: "a".to_string(),
                set: vec![(Scope::SystemPower, false)]
            }]
        );
    }
}
