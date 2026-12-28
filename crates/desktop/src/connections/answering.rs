//! The rules of "Can answer": which devices may answer the AI chats, and the answering switch
//! that each AI program keeps (Claude Code's asks, OpenCode's switch in DrawerDeck's own file).
//! Pure: the switches are a small trait, so the rules are tested with fakes and the window only
//! carries out what they say.
//!
//! The rules: the first device asks once; "Sees the chats" comes before "Can answer"; with one
//! right given, every program that is on has its answering switch on, and one switched on later
//! gets it then; the last right gone, or the program off, takes its answering switch off.
//! While a write of a switch runs or waits, its state is unknown and the wish is always handed on,
//! so the last wish wins. Nothing is written by itself: the window calls these only after a press.

/// One program's answering switch, as the window reads it.
pub trait AnswerSwitch {
    /// Whether the switch is on: `Some` for the real state, `None` while a write of it runs or waits.
    fn state(&self) -> Option<bool>;
}

/// One AI program as the rules see it: whether it is on, and its answering switch when it has one.
#[derive(Clone, Copy)]
pub struct Program<'a> {
    pub on: bool,
    pub switch: Option<&'a dyn AnswerSwitch>,
}

/// One step of giving a device the right to answer, in the order the host takes them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Sees,
    Answers,
}

/// Whether a press on "Can answer" asks first: only while no device has the right.
pub fn asks_first(any_right: bool) -> bool {
    !any_right
}

/// The steps that give a device the right to answer: "Sees the chats" first when it does not see
/// the chats yet, because the host takes the right only from a device that sees them.
pub fn give_right_steps(sees: bool) -> Vec<Step> {
    if sees {
        vec![Step::Answers]
    } else {
        vec![Step::Sees, Step::Answers]
    }
}

/// The right a device keeps after its "Sees the chats" changes: when it no longer sees the
/// chats, it cannot answer them either.
pub fn answers_after_sees(sees: bool, answers: bool) -> bool {
    sees && answers
}

/// The answering switches that must change now, as (index into `programs`, wanted on). A program
/// that is on gets its switch on while any device has the right; a program that is off, or any
/// program once no device has the right, has it off. A switch whose state is unknown is always
/// given the wish, so that the last wish of a press is the one written. A program without a
/// switch is left alone.
pub fn follow(any_right: bool, programs: &[Program]) -> Vec<(usize, bool)> {
    programs
        .iter()
        .enumerate()
        .filter_map(|(index, program)| {
            let switch = program.switch?;
            let wanted = any_right && program.on;
            match switch.state() {
                None => Some((index, wanted)),
                Some(on) => (on != wanted).then_some((index, wanted)),
            }
        })
        .collect()
}

/// Whether the card of a program says that its devices cannot answer it yet: the program is on,
/// a device has the right, and its answering switch is known to be off. While a write runs the
/// card says nothing.
pub fn cannot_answer_yet(any_right: bool, program: &Program) -> bool {
    program.on
        && any_right
        && program
            .switch
            .is_some_and(|switch| switch.state() == Some(false))
}

/// The device whose "Can answer" is framed when a device asked for it: the one it named, when it is
/// still paired; else the first paired device without the right. Nothing when the named device is
/// gone, or when every device has the right. `devices` holds (id, has the right) in order.
pub fn frame_target(asked: Option<&str>, devices: &[(&str, bool)]) -> Option<String> {
    match asked {
        Some(id) => devices
            .iter()
            .any(|(device, _)| *device == id)
            .then(|| id.to_string()),
        None => devices
            .iter()
            .find(|(_, answers)| !answers)
            .map(|(device, _)| device.to_string()),
    }
}

/// OpenCode's switch with the window's knowledge of its write: unknown while one runs or waits.
pub struct OpenCodeState<'a> {
    pub switch: &'a deck_host::asks::opencode_switch::OpenCodeSwitch,
    pub writing: bool,
}

impl AnswerSwitch for OpenCodeState<'_> {
    fn state(&self) -> Option<bool> {
        (!self.writing).then(|| self.switch.is_on())
    }
}

/// Codex's answering switch: on while devices may answer its asks.
impl AnswerSwitch for deck_host::codex_switch::CodexSwitch {
    fn state(&self) -> Option<bool> {
        Some(self.answers_on())
    }
}

impl AnswerSwitch for deck_host::asks::handle::AskHandle {
    fn state(&self) -> Option<bool> {
        match self.state() {
            deck_host::asks::handle::SwitchState::Working => None,
            deck_host::asks::handle::SwitchState::On { .. } => Some(true),
            _ => Some(false),
        }
    }
}

/// Whether the question names Claude Code's settings file: only while Claude Code is on.
pub fn names_claude_settings(claude_on: bool) -> bool {
    claude_on
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    /// A switch whose state the test sets: on, off, or unknown while a write is on its way.
    struct Fake(Cell<Option<bool>>);

    impl AnswerSwitch for Fake {
        fn state(&self) -> Option<bool> {
            self.0.get()
        }
    }

    fn fake(on: bool) -> Fake {
        Fake(Cell::new(Some(on)))
    }

    fn unknown() -> Fake {
        Fake(Cell::new(None))
    }

    #[test]
    fn the_frame_goes_to_the_device_that_asked_when_it_is_still_paired() {
        let devices = [("a", false), ("b", true)];
        assert_eq!(frame_target(Some("b"), &devices), Some("b".to_string()));
        assert_eq!(frame_target(Some("gone"), &devices), None);
    }

    #[test]
    fn without_a_device_the_frame_goes_to_the_first_one_without_the_right() {
        assert_eq!(
            frame_target(None, &[("a", true), ("b", false), ("c", false)]),
            Some("b".to_string())
        );
        assert_eq!(frame_target(None, &[("a", true)]), None);
    }

    #[test]
    fn the_first_device_asks_and_a_later_one_does_not() {
        assert!(asks_first(false));
        assert!(!asks_first(true));
    }

    #[test]
    fn sees_the_chats_comes_before_can_answer_when_the_device_does_not_see_them() {
        assert_eq!(give_right_steps(false), vec![Step::Sees, Step::Answers]);
        assert_eq!(give_right_steps(true), vec![Step::Answers]);
    }

    #[test]
    fn sees_the_chats_off_takes_the_right_away() {
        assert!(answers_after_sees(true, true));
        assert!(!answers_after_sees(false, true));
        assert!(!answers_after_sees(true, false));
    }

    #[test]
    fn with_one_right_every_program_that_is_on_gets_its_switch_on() {
        let claude = fake(false);
        let opencode = fake(false);
        let programs = [
            Program {
                on: true,
                switch: Some(&claude),
            },
            Program {
                on: true,
                switch: Some(&opencode),
            },
        ];
        assert_eq!(follow(true, &programs), vec![(0, true), (1, true)]);
    }

    #[test]
    fn a_program_switched_on_later_gets_its_switch_then() {
        let claude = fake(true);
        let opencode = fake(false);
        let programs = [
            Program {
                on: true,
                switch: Some(&claude),
            },
            Program {
                on: true,
                switch: Some(&opencode),
            },
        ];
        assert_eq!(follow(true, &programs), vec![(1, true)]);
    }

    #[test]
    fn the_last_right_gone_takes_every_answering_switch_off() {
        let claude = fake(true);
        let opencode = fake(true);
        let programs = [
            Program {
                on: true,
                switch: Some(&claude),
            },
            Program {
                on: true,
                switch: Some(&opencode),
            },
        ];
        assert_eq!(follow(false, &programs), vec![(0, false), (1, false)]);
    }

    #[test]
    fn a_program_switched_off_loses_its_answering_switch() {
        let opencode = fake(true);
        let programs = [Program {
            on: false,
            switch: Some(&opencode),
        }];
        assert_eq!(follow(true, &programs), vec![(0, false)]);
    }

    #[test]
    fn a_switch_already_as_wanted_is_not_written_again() {
        let claude = fake(true);
        let programs = [Program {
            on: true,
            switch: Some(&claude),
        }];
        assert_eq!(follow(true, &programs), vec![]);
    }

    #[test]
    fn a_switch_whose_state_is_unknown_is_always_given_the_wish() {
        let claude = unknown();
        let programs = [Program {
            on: true,
            switch: Some(&claude),
        }];
        assert_eq!(follow(true, &programs), vec![(0, true)]);
        assert_eq!(follow(false, &programs), vec![(0, false)]);
    }

    #[test]
    fn a_program_without_a_switch_is_left_alone() {
        let programs = [Program {
            on: true,
            switch: None,
        }];
        assert_eq!(follow(true, &programs), vec![]);
    }

    #[test]
    fn a_program_on_with_a_device_right_but_no_switch_says_it_cannot_answer_yet() {
        let opencode = fake(false);
        let program = Program {
            on: true,
            switch: Some(&opencode),
        };
        assert!(cannot_answer_yet(true, &program));
        assert!(!cannot_answer_yet(false, &program));
        let on = fake(true);
        assert!(!cannot_answer_yet(
            true,
            &Program {
                on: true,
                switch: Some(&on)
            }
        ));
        assert!(!cannot_answer_yet(
            true,
            &Program {
                on: false,
                switch: Some(&opencode)
            }
        ));
    }

    #[test]
    fn while_a_write_runs_the_card_says_nothing() {
        let busy_switch = unknown();
        let program = Program {
            on: true,
            switch: Some(&busy_switch),
        };
        assert!(!cannot_answer_yet(true, &program));
    }

    #[test]
    fn the_question_names_claude_code_settings_only_while_claude_code_is_on() {
        assert!(names_claude_settings(true));
        assert!(!names_claude_settings(false));
    }
}
