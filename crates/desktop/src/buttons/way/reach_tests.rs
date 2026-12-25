use super::*;
use crate::buttons::way::reach::NOT_OFFERED;

/// Each answer is its own: a probe that fails does not take the other one away.
#[test]
fn keys_and_the_mic_are_offered_only_when_their_own_answer_works() {
    use Answer::{Fails, Works};
    assert_eq!(
        Reach::from_answers(Works, Works),
        Reach {
            keys: true,
            mic: true,
            levels: NOT_OFFERED,
        }
    );
    assert_eq!(
        Reach::from_answers(Fails, Works),
        Reach {
            keys: false,
            mic: true,
            levels: NOT_OFFERED,
        },
        "no KWin on the bus: no keys, but the mic is still offered"
    );
    assert_eq!(
        Reach::from_answers(Works, Fails),
        Reach {
            keys: true,
            mic: false,
            levels: NOT_OFFERED,
        },
        "recordings that cannot be read: no mic, but the keys are still offered"
    );
    assert_eq!(Reach::from_answers(Fails, Fails), Reach::default());
}

/// Until an answer is in, nothing is offered for it.
#[test]
fn an_answer_not_known_yet_offers_nothing() {
    use Answer::{Unknown, Works};
    assert_eq!(Reach::from_answers(Unknown, Unknown), Reach::default());
    assert_eq!(
        Reach::from_answers(Unknown, Works),
        Reach {
            keys: false,
            mic: true,
            levels: NOT_OFFERED,
        }
    );
    assert_eq!(
        Reach::from_answers(Works, Unknown),
        Reach {
            keys: true,
            mic: false,
            levels: NOT_OFFERED,
        }
    );
}

/// Works is kept; a "no" is asked again once its wait is over; a probe that is
/// going is never started again.
#[test]
fn a_probe_is_asked_again_only_when_it_failed_and_its_wait_is_over() {
    use Answer::{Fails, Unknown, Works};
    let base = std::time::Instant::now();
    let at = |secs: u64| base + std::time::Duration::from_secs(secs);
    assert!(!due(Works, Some(base), false, at(3600)), "works is kept");
    assert!(!due(Fails, Some(base), false, at(9)), "a no 9 s ago waits");
    assert!(
        due(Fails, Some(base), false, at(11)),
        "a no 11 s ago is asked again"
    );
    assert!(
        !due(Fails, Some(base), true, at(11)),
        "still asking: not again"
    );
    assert!(due(Unknown, None, false, base), "never asked: asked");
    assert!(
        !due(Unknown, Some(base), false, at(9)),
        "a start that failed waits too"
    );
    assert!(
        due(Unknown, Some(base), false, at(11)),
        "and is tried again after the wait"
    );
}

/// A kind not known to be missing says the usual line of its option; only a
/// probe that said no makes the button say the PC cannot do it.
#[test]
fn the_cannot_line_is_said_only_for_a_probe_that_said_no() {
    use crate::buttons::way::options::{ONE_PROGRAM_MISSING, one_program_line, program_line};
    use Answer::{Fails, Unknown, Works};
    assert_eq!(program_line(true, Fails), ONE_PROGRAM_MISSING);
    assert_eq!(
        program_line(true, Unknown),
        one_program_line(true),
        "not known yet is not cannot"
    );
    assert_eq!(program_line(true, Works), one_program_line(true));
    assert_eq!(program_line(false, Fails), one_program_line(false));
}
