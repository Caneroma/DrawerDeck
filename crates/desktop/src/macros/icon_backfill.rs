//! Site icons for web-link buttons saved before icon fetching existed. A pass
//! fetches the icon of every web link that has none, one at a time, on a
//! background thread. A pass runs at app start and after every save. Failures
//! are silent and are only retried by the next pass.

use std::sync::{Arc, Mutex, PoisonError};
use std::thread;

use deck_host::macros::MacroKind;
use deck_host::macros::MacroStore;
use deck_host::macros::icons::{IconError, SiteIcon, fetch_site_icon_blocking};

use super::ops;
use super::site_icon;

/// Held by a running pass, so passes never fetch in parallel.
static PASS_LOCK: Mutex<()> = Mutex::new(());

/// Starts a pass in the background. `repaint` wakes the window after each
/// icon, when the window exists.
pub fn request(store: Arc<MacroStore>, repaint: Option<eframe::egui::Context>) {
    thread::spawn(move || {
        let _pass = PASS_LOCK.lock().unwrap_or_else(PoisonError::into_inner);
        run_pass(&store, fetch_site_icon_blocking, || {
            if let Some(ctx) = &repaint {
                ctx.request_repaint();
            }
        });
    });
}

/// Fetches and stores the missing icons of the web links in `store`. `fetch`
/// is injected so tests never use the network. A link whose address changed
/// while its icon was fetched is skipped, so the icon of the old site never
/// lands on the new one.
fn run_pass<F, D>(store: &MacroStore, fetch: F, mut done_one: D)
where
    F: Fn(&str) -> Result<SiteIcon, IconError>,
    D: FnMut(),
{
    let missing: Vec<(String, String)> = store
        .list()
        .into_iter()
        .filter(|definition| definition.kind == MacroKind::Url && definition.site_icon.is_none())
        .map(|definition| (definition.id, definition.url))
        .collect();
    for (id, url) in missing {
        if let Ok(icon) = fetch(&url) {
            let still_same = store.list().into_iter().any(|definition| {
                definition.id == id && definition.url == url && definition.site_icon.is_none()
            });
            if still_same && site_icon::decode(&icon.data).is_some() {
                let _ = ops::set_icon(store, &id, &icon);
            }
        }
        done_one();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use deck_host::macros::{MacroRegistry, MacroService, MacroSettings, SystemMacroActions};
    use std::cell::RefCell;
    use std::io::Cursor;

    fn png() -> Vec<u8> {
        let mut bytes = Vec::new();
        image::RgbaImage::new(2, 2)
            .write_to(&mut Cursor::new(&mut bytes), image::ImageFormat::Png)
            .expect("encode png");
        bytes
    }

    fn icon() -> SiteIcon {
        SiteIcon {
            mime_type: "image/png",
            data: png(),
        }
    }

    fn store_in(dir: &std::path::Path) -> MacroStore {
        let registry = MacroRegistry::from_definitions(Vec::new()).expect("empty registry");
        let service = MacroService::with_icon_dir(
            registry,
            MacroSettings::default(),
            std::sync::Arc::new(SystemMacroActions::without_input()),
            dir.join("macro-icons"),
        );
        MacroStore::new(dir.join("macros.toml"), service)
    }

    #[test]
    fn a_pass_fetches_only_web_links_without_an_icon() {
        let dir = tempfile::tempdir().expect("temp dir");
        let store = store_in(dir.path());
        let link = ops::save(
            &store,
            &crate::macros::model::MacroForm {
                label: "Video".into(),
                kind: MacroKind::Url,
                url: "https://www.youtube.com".into(),
                ..Default::default()
            },
            &[],
        )
        .expect("saved link");
        let command = crate::macros::model::MacroForm {
            label: "Lock".into(),
            kind: MacroKind::Command,
            program: "loginctl".into(),
            ..Default::default()
        };
        let command_id = ops::save(&store, &command, &[]).expect("saved command");

        let fetched = RefCell::new(Vec::new());
        run_pass(
            &store,
            |url| {
                fetched.borrow_mut().push(url.to_string());
                Ok(icon())
            },
            || {},
        );

        assert_eq!(
            *fetched.borrow(),
            vec!["https://www.youtube.com".to_string()]
        );
        let stored = store.list();
        let saved_link = stored.iter().find(|d| d.id == link).expect("link");
        assert!(saved_link.site_icon.is_some(), "the icon is stored");
        let saved_command = stored.iter().find(|d| d.id == command_id).expect("command");
        assert!(saved_command.site_icon.is_none());
    }

    #[test]
    fn a_failed_fetch_is_silent_and_leaves_the_link_without_an_icon() {
        let dir = tempfile::tempdir().expect("temp dir");
        let store = store_in(dir.path());
        let link = ops::save(
            &store,
            &crate::macros::model::MacroForm {
                label: "Video".into(),
                kind: MacroKind::Url,
                url: "https://www.youtube.com".into(),
                ..Default::default()
            },
            &[],
        )
        .expect("saved link");

        let mut progress = 0;
        run_pass(&store, |_| Err(IconError::NotFound), || progress += 1);

        assert_eq!(progress, 1, "the pass still moves on");
        let stored = store.list();
        let saved = stored.iter().find(|d| d.id == link).expect("link");
        assert!(saved.site_icon.is_none());
    }
}
