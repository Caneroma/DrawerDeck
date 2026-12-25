//! The tips under the title of "Your Decks": one short line after each of the
//! first four buttons the way adds, then none. Pure.

/// The tip after the first, second, third and fourth button added.
const TIPS: [&str; 4] = [
    "There it is. Now press it on your phone.",
    "Drag buttons to sort them.",
    "Faster: press N, type what you want, press Enter.",
    "Tip: a deck for work, one for games. Your phone swipes between them.",
];

/// The tip shown under the title, once `made` buttons have been added; none
/// before the first and from the fifth on.
pub fn tip_after(made: u32) -> Option<&'static str> {
    let at = usize::try_from(made).ok()?.checked_sub(1)?;
    TIPS.get(at).copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_tip_before_the_first_button_is_added() {
        assert_eq!(tip_after(0), None);
    }

    #[test]
    fn each_of_the_first_four_buttons_has_a_tip_of_its_own() {
        let tips: Vec<&str> = (1..=4).filter_map(tip_after).collect();
        assert_eq!(tips.len(), 4);
        assert_eq!(tips[0], "There it is. Now press it on your phone.");
        assert_eq!(tips[1], "Drag buttons to sort them.");
        assert_eq!(tips[2], "Faster: press N, type what you want, press Enter.");
        assert_eq!(
            tips[3],
            "Tip: a deck for work, one for games. Your phone swipes between them."
        );
    }

    #[test]
    fn no_tip_from_the_fifth_button_on() {
        assert_eq!(tip_after(5), None);
        assert_eq!(tip_after(6), None);
        assert_eq!(tip_after(u32::MAX), None);
    }
}
