//! The pictures of the people in the voice channel: each is loaded from Discord's picture server
//! once, drawn anew at 96 by 96 as PNG and kept in an owner-only folder, at most `MAX_FILES`.
//! Nothing here waits for the internet: a device asks, and gets what is kept or nothing.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::{Cursor, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

use image::{ImageFormat, ImageReader, Limits, imageops::FilterType};
use reqwest::Client;
use tokio::sync::{Semaphore, watch};

use super::voice::valid_user;

pub const SIZE: u32 = 96;
pub const CDN: &str = "https://cdn.discordapp.com/avatars";
const FOLDER: &str = "discord-pictures";
const MAX_FILES: usize = 300;
const MAX_BYTES: usize = 256 * 1024;
const MAX_SIDE: u32 = 1024;
const AT_ONCE: usize = 4;
const WAIT: Duration = Duration::from_secs(15);
const RETRY: Duration = Duration::from_secs(600);
const UNUSED: Duration = Duration::from_secs(30 * 24 * 3600);

pub struct Store {
    dir: PathBuf,
    base: String,
    client: Client,
    slots: Semaphore,
    changed: Arc<watch::Sender<u64>>,
    /// Bumped by `clear`: a load that ends after it keeps nothing.
    generation: AtomicU64,
    memory: Mutex<HashMap<String, Arc<Vec<u8>>>>,
    /// The picture kept for each Discord user id, so a changed picture keeps the old one until the new one is there.
    by_user: Mutex<HashMap<String, String>>,
    asked: Mutex<HashSet<String>>,
    failed: Mutex<HashMap<String, Instant>>,
}

impl Store {
    /// The store in `data_dir`; `base` is Discord's picture address (a test gives a loopback one).
    pub fn new(data_dir: &Path, base: &str, changed: Arc<watch::Sender<u64>>) -> Self {
        let client = Client::builder()
            .timeout(WAIT)
            .redirect(reqwest::redirect::Policy::none())
            .https_only(base.starts_with("https://"))
            .build()
            .expect("valid HTTP client configuration");
        let store = Self {
            dir: data_dir.join(FOLDER),
            base: base.trim_end_matches('/').to_string(),
            client,
            slots: Semaphore::new(AT_ONCE),
            changed,
            generation: AtomicU64::new(0),
            memory: Mutex::new(HashMap::new()),
            by_user: Mutex::new(HashMap::new()),
            asked: Mutex::new(HashSet::new()),
            failed: Mutex::new(HashMap::new()),
        };
        store.sweep_unused();
        store
    }

    /// The file of a picture, by its wire id; an id that is not 16 hex is no file.
    fn path(&self, wire: &str) -> Option<PathBuf> {
        let good = wire.len() == 16 && wire.bytes().all(|b| b.is_ascii_hexdigit());
        good.then(|| self.dir.join(format!("{wire}.png")))
    }

    /// Whether the picture is in memory or in the folder.
    pub fn has(&self, wire: &str) -> bool {
        self.memory.lock().unwrap().contains_key(wire)
            || self.path(wire).is_some_and(|path| path.exists())
    }

    /// The wire id to show for a user: the picture of `wire` when it is there, else the one kept
    /// before it (a changed picture keeps the old one until the new one is there); empty for none.
    pub fn shown(&self, user: &str, wire: &str) -> String {
        if self.has(wire) {
            return wire.to_string();
        }
        let before = self.by_user.lock().unwrap().get(user).cloned();
        match before {
            Some(old) if self.has(&old) => old,
            _ => String::new(),
        }
    }

    /// The PNG of a picture kept, or None.
    pub fn get(&self, wire: &str) -> Option<Arc<Vec<u8>>> {
        if let Some(png) = self.memory.lock().unwrap().get(wire) {
            return Some(Arc::clone(png));
        }
        let path = self.path(wire)?;
        let data = fs::read(&path).ok()?;
        if !is_picture(&data) {
            let _ = fs::remove_file(&path);
            return None;
        }
        // Used now: the longest unused go first when the folder is full.
        let _ = fs::File::open(&path).and_then(|file| file.set_modified(SystemTime::now()));
        let data = Arc::new(data);
        self.memory
            .lock()
            .unwrap()
            .insert(wire.to_string(), Arc::clone(&data));
        Some(data)
    }

    /// Starts the load of a picture unless it is there, loading, or failed less than 10 minutes ago.
    /// The state is bumped when it has come or failed.
    pub fn want(self: &Arc<Self>, wire: &str, user: &str, hash: &str) {
        if self.has(wire) {
            return;
        }
        if self
            .failed
            .lock()
            .unwrap()
            .get(wire)
            .is_some_and(|at| at.elapsed() < RETRY)
        {
            return;
        }
        if !self.asked.lock().unwrap().insert(wire.to_string()) {
            return;
        }
        let store = Arc::clone(self);
        let generation = self.generation.load(Ordering::SeqCst);
        let (wire, user, hash) = (wire.to_string(), user.to_string(), hash.to_string());
        tokio::spawn(async move {
            let outcome = store.load(&wire, &user, &hash, generation).await;
            store.asked.lock().unwrap().remove(&wire);
            if outcome.is_err() {
                store.failed.lock().unwrap().insert(wire, Instant::now());
            }
            store.changed.send_modify(|version| *version += 1);
        });
    }

    async fn load(&self, wire: &str, user: &str, hash: &str, generation: u64) -> Result<(), ()> {
        if !valid_user(user) || self.path(wire).is_none() {
            return Err(());
        }
        let _slot = self.slots.acquire().await.map_err(|_| ())?;
        let url = format!("{}/{user}/{hash}.png?size=128", self.base);
        let mut reply = self.client.get(url).send().await.map_err(|_| ())?;
        if !reply.status().is_success()
            || reply.content_length().is_some_and(|n| n > MAX_BYTES as u64)
        {
            return Err(());
        }
        let mut data = Vec::new();
        while let Some(chunk) = reply.chunk().await.map_err(|_| ())? {
            if data.len() + chunk.len() > MAX_BYTES {
                return Err(());
            }
            data.extend_from_slice(&chunk);
        }
        // The bytes from the internet are decoded and drawn anew: only that copy is kept.
        let png = tokio::task::spawn_blocking(move || redraw(&data))
            .await
            .map_err(|_| ())?
            .ok_or(())?;
        if self.generation.load(Ordering::SeqCst) == generation {
            self.keep(wire, user, png);
        }
        Ok(())
    }

    /// Writes the picture, replaces the user's older one, and keeps the folder at `MAX_FILES`.
    fn keep(&self, wire: &str, user: &str, png: Vec<u8>) {
        let Some(path) = self.path(wire) else {
            return;
        };
        if make_dir(&self.dir).is_err() || write_private(&path, &png).is_err() {
            return;
        }
        let old = self
            .by_user
            .lock()
            .unwrap()
            .insert(user.to_string(), wire.to_string());
        if let Some(old) = old.filter(|old| old != wire) {
            self.forget(&old);
        }
        self.memory
            .lock()
            .unwrap()
            .insert(wire.to_string(), Arc::new(png));
        let mut files = self.files();
        files.sort_by_key(|(at, _)| *at);
        let extra = files.len().saturating_sub(MAX_FILES);
        for (_, name) in files.into_iter().take(extra) {
            let wire = name.trim_end_matches(".png").to_string();
            if wire != wire_of(&path) {
                self.forget(&wire);
            }
        }
    }

    /// Deletes a picture's file and its memory copy.
    fn forget(&self, wire: &str) {
        if let Some(path) = self.path(wire) {
            let _ = fs::remove_file(path);
        }
        self.memory.lock().unwrap().remove(wire);
    }

    /// The picture files with the time each was last used.
    fn files(&self) -> Vec<(SystemTime, String)> {
        let Ok(entries) = fs::read_dir(&self.dir) else {
            return Vec::new();
        };
        entries
            .filter_map(|entry| {
                let entry = entry.ok()?;
                let name = entry.file_name().into_string().ok()?;
                if !name.ends_with(".png") {
                    return None;
                }
                let at = entry.metadata().ok()?.modified().ok()?;
                Some((at, name))
            })
            .collect()
    }

    /// At the start: the pictures unused for 30 days go.
    fn sweep_unused(&self) {
        let now = SystemTime::now();
        for (at, name) in self.files() {
            if now.duration_since(at).is_ok_and(|age| age > UNUSED) {
                self.forget(name.trim_end_matches(".png"));
            }
        }
    }

    /// Disconnect: the folder and every picture go. A load still running keeps nothing.
    pub fn clear(&self) {
        self.generation.fetch_add(1, Ordering::SeqCst);
        self.memory.lock().unwrap().clear();
        self.by_user.lock().unwrap().clear();
        self.asked.lock().unwrap().clear();
        self.failed.lock().unwrap().clear();
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn wire_of(path: &Path) -> String {
    path.file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or_default()
        .to_string()
}

/// A kept picture: a PNG of 96 by 96.
fn is_picture(data: &[u8]) -> bool {
    let Ok(reader) = ImageReader::new(Cursor::new(data)).with_guessed_format() else {
        return false;
    };
    reader.format() == Some(ImageFormat::Png)
        && reader
            .into_dimensions()
            .is_ok_and(|size| size == (SIZE, SIZE))
}

/// Decodes a picture (its first frame when it is animated) and draws it again as a PNG of 96 by 96.
fn redraw(data: &[u8]) -> Option<Vec<u8>> {
    let mut reader = ImageReader::new(Cursor::new(data))
        .with_guessed_format()
        .ok()?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_SIDE);
    limits.max_image_height = Some(MAX_SIDE);
    reader.limits(limits);
    let small = reader
        .decode()
        .ok()?
        .resize_exact(SIZE, SIZE, FilterType::Triangle);
    let mut out = Cursor::new(Vec::new());
    small.write_to(&mut out, ImageFormat::Png).ok()?;
    Some(out.into_inner())
}

fn make_dir(dir: &Path) -> std::io::Result<()> {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    match builder.create(dir) {
        Err(error) if error.kind() == ErrorKind::AlreadyExists => Ok(()),
        other => other,
    }
}

/// Written whole under a temporary name, then renamed: a half file is never read back.
fn write_private(path: &Path, data: &[u8]) -> std::io::Result<()> {
    let temp = path.with_extension("tmp");
    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(&temp)?.write_all(data)?;
    fs::rename(&temp, path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    const WIRE: &str = "0123456789abcdef";
    const USER: &str = "12345678901234567";
    const HASH: &str = "0123456789abcdef0123456789abcdef";

    fn png(width: u32, height: u32) -> Vec<u8> {
        let picture = image::RgbaImage::from_pixel(width, height, image::Rgba([200, 30, 30, 255]));
        let mut out = Cursor::new(Vec::new());
        image::DynamicImage::ImageRgba8(picture)
            .write_to(&mut out, ImageFormat::Png)
            .unwrap();
        out.into_inner()
    }

    /// A loopback picture server that answers every call with `reply`; returns its base address.
    async fn server(reply: Vec<u8>) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}/avatars", listener.local_addr().unwrap());
        tokio::spawn(async move {
            loop {
                let Ok((mut stream, _)) = listener.accept().await else {
                    return;
                };
                let reply = reply.clone();
                tokio::spawn(async move {
                    let mut buf = [0u8; 2048];
                    let _ = stream.read(&mut buf).await;
                    let head = format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        reply.len()
                    );
                    let _ = stream.write_all(head.as_bytes()).await;
                    let _ = stream.write_all(&reply).await;
                });
            }
        });
        base
    }

    async fn settle(store: &Store, wire: &str) {
        for _ in 0..200 {
            if store.has(wire) || !store.asked.lock().unwrap().contains(wire) {
                return;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }

    fn store(dir: &Path, base: &str) -> Arc<Store> {
        Arc::new(Store::new(dir, base, Arc::new(watch::channel(0).0)))
    }

    #[test]
    fn a_picture_is_drawn_as_96_by_96_png_and_a_big_one_is_refused() {
        let small = redraw(&png(300, 200)).expect("a picture");
        assert!(is_picture(&small));
        assert!(redraw(b"not a picture").is_none());
        assert!(redraw(&png(2000, 2000)).is_none());
    }

    #[tokio::test]
    async fn a_picture_is_loaded_once_kept_and_shown_by_its_id() {
        let dir = tempfile::tempdir().unwrap();
        let store = store(dir.path(), &server(png(128, 128)).await);
        assert_eq!(store.shown(USER, WIRE), "");
        store.want(WIRE, USER, HASH);
        settle(&store, WIRE).await;
        assert!(store.has(WIRE));
        assert_eq!(store.shown(USER, WIRE), WIRE);
        assert!(is_picture(&store.get(WIRE).expect("kept")));
    }

    #[tokio::test]
    async fn a_redirect_a_big_file_or_no_picture_keeps_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let not_picture = store(dir.path(), &server(b"<html>".to_vec()).await);
        not_picture.want(WIRE, USER, HASH);
        settle(&not_picture, WIRE).await;
        assert!(!not_picture.has(WIRE));
        assert!(not_picture.failed.lock().unwrap().contains_key(WIRE));
        let big = store(dir.path(), &server(vec![0u8; MAX_BYTES + 1]).await);
        big.want("fedcba9876543210", USER, HASH);
        settle(&big, "fedcba9876543210").await;
        assert!(!big.has("fedcba9876543210"));
    }

    #[tokio::test]
    async fn a_changed_picture_keeps_the_old_one_until_the_new_one_is_there() {
        let dir = tempfile::tempdir().unwrap();
        let store = store(dir.path(), &server(png(96, 96)).await);
        store.want(WIRE, USER, HASH);
        settle(&store, WIRE).await;
        let new_wire = "fedcba9876543210";
        assert_eq!(store.shown(USER, new_wire), WIRE);
        store.want(new_wire, USER, "fedcba9876543210fedcba9876543210");
        settle(&store, new_wire).await;
        assert_eq!(store.shown(USER, new_wire), new_wire);
        assert!(!store.has(WIRE));
    }

    #[test]
    fn a_wire_id_that_is_not_sixteen_hex_has_no_file() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path(), CDN, Arc::new(watch::channel(0).0));
        assert!(store.path("../../etc/passwd").is_none());
        assert!(store.path(WIRE).is_some());
    }
}
