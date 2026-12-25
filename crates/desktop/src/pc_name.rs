//! Rules for the PC name row in Settings. The name is stored in the host identity
//! as the window saves it; the pairing code carries it from then on.

pub const LABEL: &str = "PC name";
/// Matches the longest host name the identity accepts.
pub const NAME_CHAR_LIMIT: usize = 40;

/// What to store for a typed name: the trimmed name, at most `NAME_CHAR_LIMIT`
/// characters, when it is not blank and differs from the saved one. A blank name
/// stores nothing, and the field goes back to the saved name.
pub fn name_to_store(typed: &str, saved: &str) -> Option<String> {
    let typed: String = typed.trim().chars().take(NAME_CHAR_LIMIT).collect();
    let typed = typed.trim_end();
    (!typed.is_empty() && typed != saved.trim()).then(|| typed.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_blank_name_stores_nothing_so_the_old_name_comes_back() {
        assert_eq!(name_to_store("", "DrawerDeck"), None);
        assert_eq!(name_to_store("   ", "DrawerDeck"), None);
    }

    #[test]
    fn an_unchanged_name_stores_nothing_even_with_spaces_around_it() {
        assert_eq!(name_to_store("DrawerDeck", "DrawerDeck"), None);
        assert_eq!(name_to_store("  DrawerDeck ", "DrawerDeck"), None);
    }

    #[test]
    fn a_name_is_stored_with_at_most_forty_characters() {
        let long = "x".repeat(60);
        assert_eq!(
            name_to_store(&long, "DrawerDeck").map(|n| n.chars().count()),
            Some(NAME_CHAR_LIMIT)
        );
    }

    #[test]
    fn a_different_name_is_stored_trimmed() {
        assert_eq!(
            name_to_store("Studio PC", "DrawerDeck"),
            Some("Studio PC".to_string())
        );
        assert_eq!(
            name_to_store(" Studio PC ", "DrawerDeck"),
            Some("Studio PC".to_string())
        );
    }
}
