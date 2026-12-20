//! Working copy of the PC-owned page layout for the Pages section. Changes stay
//! here until `apply` saves them through the host's `LayoutStore`, which
//! publishes the new layout to every phone and tablet watching this PC. Pure
//! logic; the window draws the rows.
#![cfg_attr(not(test), allow(dead_code))]

use deck_host::layout::{LayoutError, LayoutStore};
use deck_protocol::{HostConfig, PageConfig};

/// Shown when a change would switch off the last page that is on.
pub const LAST_PAGE_MESSAGE: &str = "Keep at least one page on";

/// A phone page the PC can switch on or off, with the words shown beside it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PageInfo {
    pub id: &'static str,
    pub title: &'static str,
    pub description: &'static str,
}

/// The six pages, in the default order the host uses.
pub const PAGE_INFO: [PageInfo; 6] = [
    PageInfo {
        id: "usage",
        title: "Usage",
        description: "Your AI usage limits and how much of each is left",
    },
    PageInfo {
        id: "system",
        title: "System",
        description: "CPU, memory, GPU and temperatures",
    },
    PageInfo {
        id: "macros",
        title: "Macros",
        description: "Buttons you set up on this PC",
    },
    PageInfo {
        id: "media",
        title: "Media",
        description: "Now playing, playback and volume",
    },
    PageInfo {
        id: "keyboard",
        title: "Keyboard",
        description: "Type text and press keys on this PC",
    },
    PageInfo {
        id: "touchpad",
        title: "Touchpad",
        description: "Move the pointer with the phone",
    },
];

/// The words for one page id, or `None` for an id the host does not know.
pub fn page_info(id: &str) -> Option<&'static PageInfo> {
    PAGE_INFO.iter().find(|info| info.id == id)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PagesModel {
    saved: Vec<PageConfig>,
    working: Vec<PageConfig>,
}

impl PagesModel {
    /// A model whose working copy and saved copy both match `config`.
    pub fn from_config(config: &HostConfig) -> Self {
        Self {
            saved: config.pages.clone(),
            working: config.pages.clone(),
        }
    }

    /// A model for the layout the store holds now.
    pub fn from_store(store: &LayoutStore) -> Self {
        Self::from_config(&store.current())
    }

    /// The working rows, in the order the phones will show them.
    pub fn rows(&self) -> &[PageConfig] {
        &self.working
    }

    pub fn enabled_count(&self) -> usize {
        self.working.iter().filter(|row| row.enabled).count()
    }

    /// Switches the page at `index` on or off. Switching off the last page
    /// that is on is refused and leaves the row as it was.
    pub fn toggle(&mut self, index: usize) -> Result<(), &'static str> {
        let enabled = self
            .working
            .get(index)
            .ok_or("That page is not in the list")?
            .enabled;
        if enabled && self.enabled_count() == 1 {
            return Err(LAST_PAGE_MESSAGE);
        }
        self.working[index].enabled = !enabled;
        Ok(())
    }

    /// Moves the page at `index` one place up. False at the top or for a bad index.
    pub fn move_up(&mut self, index: usize) -> bool {
        if index == 0 || index >= self.working.len() {
            return false;
        }
        self.working.swap(index - 1, index);
        true
    }

    /// Moves the page at `index` one place down. False at the bottom or for a bad index.
    pub fn move_down(&mut self, index: usize) -> bool {
        if index.saturating_add(1) >= self.working.len() {
            return false;
        }
        self.working.swap(index, index + 1);
        true
    }

    /// Whether the working copy differs from what the store last held.
    pub fn is_dirty(&self) -> bool {
        self.working != self.saved
    }

    /// The working layout as the host's page list.
    pub fn to_pages(&self) -> Vec<PageConfig> {
        self.working.clone()
    }

    /// Drops the working changes and goes back to the saved layout.
    pub fn revert(&mut self) {
        self.working = self.saved.clone();
    }

    /// Saves the working layout through the store. On success the model matches
    /// what the store now holds. On failure the changes stay in the model.
    pub fn apply(&mut self, store: &LayoutStore) -> Result<HostConfig, LayoutError> {
        let saved = store.set_pages(self.to_pages())?;
        *self = Self::from_config(&saved);
        Ok(saved)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use deck_host::layout::{PAGE_IDS, default_layout};
    use std::fs;

    fn config(pages: &[(&str, bool)]) -> HostConfig {
        HostConfig {
            revision: 4,
            pages: pages
                .iter()
                .map(|(id, enabled)| PageConfig {
                    id: (*id).to_string(),
                    enabled: *enabled,
                })
                .collect(),
        }
    }

    fn ids(rows: &[PageConfig]) -> Vec<&str> {
        rows.iter().map(|row| row.id.as_str()).collect()
    }

    #[test]
    fn page_info_covers_the_six_pages_in_host_order_with_plain_words() {
        let info_ids: Vec<&str> = PAGE_INFO.iter().map(|info| info.id).collect();
        assert_eq!(info_ids, PAGE_IDS);
        for info in PAGE_INFO {
            assert!(!info.title.is_empty(), "{}", info.id);
            assert!(!info.description.is_empty(), "{}", info.id);
            assert!(!info.description.contains('\n'), "{}", info.id);
            assert!(!info.description.contains('!'), "{}", info.id);
            assert!(!info.description.contains('—'), "{}", info.id);
        }
        assert_eq!(page_info("macros").map(|info| info.title), Some("Macros"));
        assert_eq!(page_info("lock"), None);
    }

    #[test]
    fn from_config_keeps_the_saved_order_and_states_and_is_clean() {
        let saved = config(&[("macros", true), ("media", false), ("usage", true)]);
        let model = PagesModel::from_config(&saved);
        assert_eq!(model.rows(), saved.pages.as_slice());
        assert_eq!(model.enabled_count(), 2);
        assert!(!model.is_dirty());
        assert_eq!(model.to_pages(), saved.pages);
    }

    #[test]
    fn toggle_flips_one_page_and_going_back_is_clean_again() {
        let mut model = PagesModel::from_config(&default_layout());
        model.toggle(2).expect("macros can be switched off");
        assert!(!model.rows()[2].enabled);
        assert_eq!(model.rows()[2].id, "macros");
        assert!(model.is_dirty());

        model.toggle(2).expect("macros can be switched back on");
        assert!(model.rows()[2].enabled);
        assert!(!model.is_dirty());
    }

    #[test]
    fn toggle_refuses_to_switch_off_the_last_page_that_is_on() {
        let only_macros = config(&[
            ("usage", false),
            ("system", false),
            ("macros", true),
            ("media", false),
            ("keyboard", false),
            ("touchpad", false),
        ]);
        let mut model = PagesModel::from_config(&only_macros);
        assert_eq!(model.toggle(2), Err(LAST_PAGE_MESSAGE));
        assert!(model.rows()[2].enabled);
        assert!(!model.is_dirty());

        model
            .toggle(0)
            .expect("turning a page on is always allowed");
        assert_eq!(model.enabled_count(), 2);
        model
            .toggle(2)
            .expect("another page is on, so macros can go off");
        assert_eq!(model.enabled_count(), 1);
    }

    #[test]
    fn toggle_refuses_a_row_that_does_not_exist() {
        let mut model = PagesModel::from_config(&default_layout());
        assert!(model.toggle(6).is_err());
        assert!(!model.is_dirty());
    }

    #[test]
    fn move_up_and_down_swap_neighbours_and_stop_at_the_ends() {
        let mut model = PagesModel::from_config(&default_layout());
        assert!(!model.move_up(0));
        assert!(!model.move_down(5));
        assert!(!model.move_up(9));
        assert!(!model.is_dirty());

        assert!(model.move_up(1));
        assert_eq!(ids(model.rows())[..2], ["system", "usage"]);
        assert!(model.is_dirty());

        assert!(model.move_down(0));
        assert_eq!(ids(model.rows()), PAGE_IDS);
        assert!(!model.is_dirty());
    }

    #[test]
    fn a_moved_page_keeps_its_on_or_off_state() {
        let mut model = PagesModel::from_config(&default_layout());
        model.toggle(3).expect("media off");
        assert!(model.move_up(3));
        let media = model
            .rows()
            .iter()
            .find(|row| row.id == "media")
            .expect("media row");
        assert!(!media.enabled);
        assert_eq!(model.enabled_count(), 5);
    }

    #[test]
    fn to_pages_lists_the_working_order() {
        let mut model = PagesModel::from_config(&default_layout());
        model.move_up(1);
        assert_eq!(model.to_pages()[0].id, "system");
        assert_eq!(model.to_pages()[1].id, "usage");
    }

    #[test]
    fn revert_goes_back_to_the_saved_layout() {
        let saved = default_layout();
        let mut model = PagesModel::from_config(&saved);
        model.toggle(0).expect("usage off");
        model.move_down(1);
        assert!(model.is_dirty());
        model.revert();
        assert!(!model.is_dirty());
        assert_eq!(model.rows(), saved.pages.as_slice());
    }

    #[test]
    fn apply_saves_through_the_store_and_clears_the_dirty_flag() {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join("layout.toml");
        let store = LayoutStore::load(path.clone());
        let mut model = PagesModel::from_store(&store);
        model.toggle(5).expect("touchpad off");
        model.move_up(0);
        let expected = model.to_pages();

        let saved = model.apply(&store).expect("save succeeds");
        assert_eq!(saved.revision, 2);
        assert_eq!(saved.pages, expected);
        assert_eq!(store.current().pages, expected);
        assert!(!model.is_dirty());
        assert_eq!(model.rows(), saved.pages.as_slice());

        let reopened = LayoutStore::load(path);
        assert_eq!(reopened.current().pages, expected);
    }

    #[test]
    fn a_failed_apply_keeps_the_changes_in_the_model() {
        let dir = tempfile::tempdir().expect("temp dir");
        let blocker = dir.path().join("blocker");
        fs::write(&blocker, "not a folder").expect("write blocker");
        let store = LayoutStore::load(blocker.join("layout.toml"));
        let mut model = PagesModel::from_store(&store);
        model.toggle(1).expect("system off");

        assert_eq!(model.apply(&store), Err(LayoutError::Save));
        assert!(model.is_dirty());
        assert!(!model.rows()[1].enabled);
        assert_eq!(store.current(), default_layout());
    }
}
