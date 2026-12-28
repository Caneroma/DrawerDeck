//! The level buttons as the service looks them up: the stored buttons of the
//! macro service, read as they are now, so that a button changed or deleted is
//! seen at once.

use crate::macros::MacroService;
use crate::macros::few::FewSpec;
use crate::macros::level::LevelSpec;
use crate::macros::registry::MacroKind;

/// The level buttons as they are stored now.
pub trait LevelButtons: Send + Sync {
    /// Every level button, with what it sets.
    fn all(&self) -> Vec<(String, LevelSpec)>;
    /// What the level button `macro_id` sets now; None when there is no such button.
    fn spec(&self, macro_id: &str) -> Option<LevelSpec>;
    /// Whether the button `macro_id` may be used now: a button not allowed yet is refused by the
    /// service itself, so no window path can pass it. Test doubles allow everything.
    fn allowed(&self, _macro_id: &str) -> bool {
        true
    }
    /// Every button of one of a few, with the outputs it chooses from. Read with the
    /// levels, by the same reader.
    fn few(&self) -> Vec<(String, FewSpec)> {
        Vec::new()
    }
    /// The outputs of the one-of-a-few button `macro_id` now; None when there is no such button.
    fn few_spec(&self, _macro_id: &str) -> Option<FewSpec> {
        None
    }
}

impl LevelButtons for MacroService {
    fn allowed(&self, macro_id: &str) -> bool {
        self.definition(macro_id)
            .is_some_and(|definition| definition.allowed)
    }

    fn all(&self) -> Vec<(String, LevelSpec)> {
        self.definitions()
            .into_iter()
            .filter(|definition| definition.allowed)
            .filter_map(|definition| match (definition.kind, definition.level) {
                (MacroKind::Level, Some(spec)) => Some((definition.id, spec)),
                _ => None,
            })
            .collect()
    }

    fn spec(&self, macro_id: &str) -> Option<LevelSpec> {
        self.definition(macro_id)
            .and_then(|definition| match definition.kind {
                MacroKind::Level => definition.level,
                _ => None,
            })
    }

    fn few(&self) -> Vec<(String, FewSpec)> {
        self.definitions()
            .into_iter()
            .filter(|definition| definition.allowed)
            .filter_map(|definition| match (definition.kind, definition.few) {
                (MacroKind::Few, Some(spec)) => Some((definition.id, spec)),
                _ => None,
            })
            .collect()
    }

    fn few_spec(&self, macro_id: &str) -> Option<FewSpec> {
        self.definition(macro_id)
            .and_then(|definition| match definition.kind {
                MacroKind::Few => definition.few,
                _ => None,
            })
    }
}
