//! The write of OpenCode's answering switch in the window: one write at a time, the last wish
//! written after it, and the reason a write could not be saved. Pure: the thread that writes is
//! in `answer.rs`; here its results are taken as they come.

/// OpenCode's writes as the window holds them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OpenCodeRow {
    /// A write of the switch is on its way, to this value.
    pub writing: Option<bool>,
    /// The last wish that came while a write was on its way: it is written after that one.
    pub wish: Option<bool>,
    /// Why the last write could not be saved, said under the card.
    pub note: Option<String>,
}

impl OpenCodeRow {
    /// A write was asked. While another write is on its way, the wish waits and nothing starts;
    /// only the last wish counts. Returns true when a write may start now.
    pub fn start_write(&mut self, on: bool) -> bool {
        if self.writing.is_some() {
            self.wish = Some(on);
            return false;
        }
        self.writing = Some(on);
        true
    }

    /// The write is done. A failure says why and drops the waiting wish; a saved setting clears
    /// the note and returns the waiting wish, to be written now.
    pub fn finish_write(&mut self, result: Result<(), String>) -> Option<bool> {
        self.writing = None;
        let wish = self.wish.take();
        match result {
            Ok(()) => {
                self.note = None;
                wish
            }
            Err(reason) => {
                self.note = Some(reason);
                None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_write_says_why_until_a_write_is_saved() {
        let mut row = OpenCodeRow::default();
        assert!(row.start_write(true));
        assert_eq!(
            row.finish_write(Err("The setting could not be saved.".into())),
            None
        );
        assert_eq!(row.note.as_deref(), Some("The setting could not be saved."));
        assert!(row.start_write(true));
        assert_eq!(row.finish_write(Ok(())), None);
        assert_eq!(row.note, None);
    }

    #[test]
    fn a_write_on_its_way_blocks_another_one_at_a_time() {
        let mut row = OpenCodeRow::default();
        assert!(row.start_write(true));
        assert!(!row.start_write(false));
        assert_eq!(row.writing, Some(true));
    }

    #[test]
    fn the_last_wish_during_a_write_is_written_after_it() {
        let mut row = OpenCodeRow::default();
        assert!(row.start_write(true));
        assert!(!row.start_write(false));
        assert!(!row.start_write(true));
        assert_eq!(row.finish_write(Ok(())), Some(true));
    }

    #[test]
    fn a_failed_write_drops_the_wish_that_waited() {
        let mut row = OpenCodeRow::default();
        assert!(row.start_write(true));
        assert!(!row.start_write(false));
        assert_eq!(row.finish_write(Err("No.".into())), None);
        assert_eq!(row.wish, None);
    }
}
