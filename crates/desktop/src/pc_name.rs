//! Rules for the PC name row in Settings. The name phones see is stored in the
//! host identity; the window writes it and the host reads it on the next start.

pub const LABEL: &str = "PC name";
pub const HELP: &str =
    "The name phones and browsers show for this PC. Takes effect the next time Open Deck starts.";
pub const SAVED: &str = "Saved. Phones see the new name after Open Deck restarts.";
/// Matches the longest host name the identity accepts.
pub const NAME_CHAR_LIMIT: usize = 40;

/// Save is offered when the typed name is not blank and differs from the name
/// it would replace. Both sides are trimmed, as the identity trims them.
pub fn can_save(typed: &str, saved: &str) -> bool {
    let typed = typed.trim();
    !typed.is_empty() && typed != saved.trim()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blank_names_cannot_be_saved() {
        assert!(!can_save("", "Open Deck"));
        assert!(!can_save("   ", "Open Deck"));
    }

    #[test]
    fn an_unchanged_name_cannot_be_saved_even_with_spaces_around_it() {
        assert!(!can_save("Open Deck", "Open Deck"));
        assert!(!can_save("  Open Deck ", "Open Deck"));
    }

    #[test]
    fn a_different_name_can_be_saved() {
        assert!(can_save("Studio PC", "Open Deck"));
        assert!(can_save(" Studio PC ", "Open Deck"));
    }

    #[test]
    fn help_text_is_the_plain_sentence_from_the_brief() {
        assert_eq!(
            HELP,
            "The name phones and browsers show for this PC. Takes effect the next time Open Deck starts."
        );
    }
}
