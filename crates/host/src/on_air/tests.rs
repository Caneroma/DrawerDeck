//! On air: what the service shows of the mic and the cameras in use, from a fake reader. Nothing
//! here listens to a mic or opens a camera.

use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use async_trait::async_trait;
use deck_protocol::OnAir;
use tokio::sync::watch;

use super::camera::{Camera, Running, camera_connected, in_use_of, shown_name};
use super::{OnAirReader, OnAirService, Reading, on_air_of, without_own};

/// A reader that gives the readings it is given, one per read; the last one repeats.
struct Scripted {
    readings: Mutex<Vec<Reading>>,
    reads: AtomicUsize,
}

impl Scripted {
    fn new(readings: Vec<Reading>) -> Arc<Self> {
        Arc::new(Self {
            readings: Mutex::new(readings),
            reads: AtomicUsize::new(0),
        })
    }

    fn reads(&self) -> usize {
        self.reads.load(Ordering::SeqCst)
    }
}

#[async_trait]
impl OnAirReader for Scripted {
    async fn read(&self) -> Reading {
        let index = self.reads.fetch_add(1, Ordering::SeqCst);
        let readings = self.readings.lock().unwrap();
        readings[index.min(readings.len() - 1)].clone()
    }
}

fn reading(mic: &[&str], camera: &[&str], muted: Option<bool>) -> Reading {
    Reading {
        mic: Some(mic.iter().map(|name| name.to_string()).collect()),
        camera: Some(camera.iter().map(|name| name.to_string()).collect()),
        mic_muted: muted,
    }
}

async fn settle() {
    for _ in 0..20 {
        tokio::task::yield_now().await;
    }
}

fn current(states: &watch::Receiver<OnAir>) -> OnAir {
    states.borrow().clone()
}

#[test]
fn the_apps_own_microphone_is_not_listed() {
    let names = vec![
        "Discord".to_string(),
        "DrawerDeck".to_string(),
        "deck-desktop".to_string(),
        "Chrome".to_string(),
    ];
    assert_eq!(
        without_own(names),
        vec!["Discord".to_string(), "Chrome".to_string()]
    );
}

#[tokio::test(start_paused = true)]
async fn nothing_is_read_while_nobody_watches() {
    let scripted = Scripted::new(vec![reading(&["Discord"], &[], Some(false))]);
    let service = OnAirService::new(scripted.clone());
    settle().await;
    tokio::time::advance(Duration::from_secs(60)).await;
    settle().await;
    assert_eq!(scripted.reads(), 0);
    assert_eq!(current(&service.subscribe()), OnAir::default());
}

#[tokio::test(start_paused = true)]
async fn a_watched_pc_is_read_every_two_seconds_at_most() {
    let scripted = Scripted::new(vec![reading(&[], &[], Some(false))]);
    let service = OnAirService::new(scripted.clone());
    let _watch = service.watch();
    settle().await;
    assert_eq!(scripted.reads(), 1, "the first reading is at once");
    for _ in 0..5 {
        tokio::time::advance(Duration::from_secs(2)).await;
        settle().await;
    }
    assert_eq!(scripted.reads(), 6, "the first, then one every two seconds");
}

#[tokio::test(start_paused = true)]
async fn a_program_shows_with_its_name_and_the_time_of_the_first_look_that_saw_it() {
    let scripted = Scripted::new(vec![
        reading(&["Discord"], &["Chrome"], Some(false)),
        reading(&["Discord"], &["Chrome"], Some(false)),
        reading(&[], &[], Some(false)),
        reading(&["Discord"], &[], Some(false)),
    ]);
    let service = OnAirService::new(scripted.clone());
    let _watch = service.watch();
    let mut states = service.subscribe();
    settle().await;
    let first = current(&states);
    assert_eq!(first.mic.len(), 1);
    assert_eq!(first.mic[0].program, "Discord");
    assert_eq!(first.camera[0].program, "Chrome");
    let since = first.mic[0].since_ms;
    assert!(since > 0);
    tokio::time::advance(Duration::from_secs(2)).await;
    settle().await;
    assert_eq!(
        current(&states).mic[0].since_ms,
        since,
        "the same time while it goes on"
    );
    tokio::time::advance(Duration::from_secs(4)).await;
    settle().await;
    assert!(current(&states).mic.is_empty(), "gone when it stops");
    tokio::time::advance(Duration::from_secs(2)).await;
    settle().await;
    let again = current(&states);
    assert_eq!(again.mic[0].program, "Discord");
    assert!(
        again.mic[0].since_ms >= since,
        "a new time when it starts again"
    );
    let _ = states.borrow_and_update();
}

#[tokio::test(start_paused = true)]
async fn a_reading_that_does_not_change_is_not_sent_again() {
    let scripted = Scripted::new(vec![reading(&["Discord"], &[], Some(true))]);
    let service = OnAirService::new(scripted.clone());
    let _watch = service.watch();
    let mut states = service.subscribe();
    settle().await;
    states.borrow_and_update();
    tokio::time::advance(Duration::from_secs(6)).await;
    settle().await;
    assert!(
        !states.has_changed().unwrap(),
        "unchanged: nothing new is sent"
    );
    assert!(current(&states).mic_muted);
}

#[tokio::test(start_paused = true)]
async fn the_last_watcher_leaving_clears_the_state_and_stops_the_reads() {
    let scripted = Scripted::new(vec![reading(&["Discord"], &[], Some(false))]);
    let service = OnAirService::new(scripted.clone());
    let watch = service.watch();
    let states = service.subscribe();
    settle().await;
    assert_eq!(current(&states).mic.len(), 1);
    drop(watch);
    settle().await;
    assert_eq!(current(&states), OnAir::default());
    let reads = scripted.reads();
    tokio::time::advance(Duration::from_secs(20)).await;
    settle().await;
    assert_eq!(scripted.reads(), reads);
}

const WEBCAM: &str = r"HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\webcam";
const T0: u64 = 1_800_000_000;

/// The FILETIME of a Unix time, as `reg query` writes it.
fn file_time(unix: u64) -> String {
    format!("0x{:x}", (unix + 11_644_473_600) * 10_000_000)
}

/// One desktop program's entry: its last start, and its last stop when it has one.
fn desktop(path: &str, start: u64, stop: Option<&str>) -> String {
    let mut text = format!(
        "{WEBCAM}\\NonPackaged\\{path}\r\n    LastUsedTimeStart    REG_QWORD    {}\r\n",
        file_time(start)
    );
    if let Some(stop) = stop {
        text += &format!("    LastUsedTimeStop    REG_QWORD    {stop}\r\n");
    }
    text
}

fn process(path: Option<&str>, name: &str, started_s: u64) -> Running {
    Running {
        path: path.map(str::to_string),
        name: name.to_string(),
        started_s,
    }
}

#[test]
fn a_camera_is_in_use_while_its_stop_is_zero_and_its_program_started_before_it() {
    let text = desktop(r"C:#Program Files#Discord#Discord.exe", T0, Some("0x0"));
    let running = [process(
        Some(r"C:\Program Files\Discord\Discord.exe"),
        "Discord.exe",
        T0 - 60,
    )];
    assert_eq!(
        in_use_of(&text, &running),
        vec![Camera {
            name: "Discord.exe".to_string(),
            store: false
        }]
    );
    assert_eq!(
        in_use_of(&text, &[]),
        Vec::new(),
        "no process: nothing in use"
    );
}

#[test]
fn a_stale_entry_after_a_crash_or_a_restart_of_the_pc_is_not_in_use() {
    let running = [process(Some(r"C:\Tools\old.exe"), "old.exe", T0 - 60)];
    // The program ended with its stop time set, or never wrote one (a crash).
    let closed = desktop(r"C:#Tools#old.exe", T0, Some("0x1d1a94a2000"));
    let crashed = desktop(r"C:#Tools#old.exe", T0, None);
    assert!(in_use_of(&closed, &running).is_empty());
    assert!(in_use_of(&crashed, &running).is_empty());
    // After a restart the program runs again, but it started after the camera did.
    let restarted = desktop(r"C:#Tools#old.exe", T0, Some("0x0"));
    let later = [process(Some(r"C:\Tools\old.exe"), "old.exe", T0 + 100)];
    assert!(in_use_of(&restarted, &later).is_empty());
    // Two seconds of slack are allowed.
    let slack = [process(Some(r"C:\Tools\old.exe"), "old.exe", T0 + 2)];
    assert_eq!(in_use_of(&restarted, &slack).len(), 1);
}

#[test]
fn a_hidden_path_is_matched_by_file_name_and_two_programs_are_both_listed() {
    let text = format!(
        "{}{}",
        desktop(r"C:#Apps#one.exe", T0, Some("0x0")),
        desktop(r"C:#Apps#two.exe", T0, Some("0x0"))
    );
    let running = [
        process(None, "ONE.exe", T0 - 5),
        process(Some(r"C:\Apps\two.exe"), "two.exe", T0 - 5),
    ];
    let names: Vec<String> = in_use_of(&text, &running)
        .into_iter()
        .map(|camera| camera.name)
        .collect();
    assert_eq!(names, vec!["one.exe".to_string(), "two.exe".to_string()]);
}

#[test]
fn a_store_app_is_in_use_by_a_process_in_its_folder_and_is_shown_split() {
    let text = format!(
        "{WEBCAM}\\Microsoft.WindowsCamera_8wekyb3d8bbwe\r\n    LastUsedTimeStart    REG_QWORD    {}\r\n    LastUsedTimeStop    REG_QWORD    0x0\r\n",
        file_time(T0)
    );
    let inside = [process(
        Some(
            r"C:\Program Files\WindowsApps\Microsoft.WindowsCamera_2025.1.0.0_x64__8wekyb3d8bbwe\Camera.exe",
        ),
        "Camera.exe",
        T0 - 10,
    )];
    let other = [process(
        Some(r"C:\Program Files\WindowsApps\Microsoft.Other_1.0_x64__8wekyb3d8bbwe\Other.exe"),
        "Other.exe",
        T0 - 10,
    )];
    let found = in_use_of(&text, &inside);
    assert_eq!(
        found,
        vec![Camera {
            name: "Microsoft.WindowsCamera".to_string(),
            store: true
        }]
    );
    assert_eq!(shown_name(&found[0], &[]), "Windows Camera");
    assert!(in_use_of(&text, &other).is_empty());
}

#[test]
fn broken_lines_and_a_missing_stop_do_not_count_and_do_not_panic() {
    let text = format!(
        "garbage\r\n{WEBCAM}\\NonPackaged\\C:#Apps#odd.exe\r\n    LastUsedTimeStart    REG_QWORD    0xzz\r\n    LastUsedTimeStop    REG_QWORD    not-a-number\r\n{}",
        desktop(r"C:#Apps#no-stop.exe", T0, None)
    );
    let running = [
        process(None, "odd.exe", T0 - 5),
        process(None, "no-stop.exe", T0 - 5),
    ];
    assert!(in_use_of(&text, &running).is_empty());
    assert!(in_use_of("", &running).is_empty());
}

#[test]
fn a_connected_camera_is_read_from_its_class_and_an_unplugged_one_is_not() {
    let connected = "HKEY_LOCAL_MACHINE\\SYSTEM\r\n    Linked    REG_DWORD    0x1\r\n";
    let unplugged = "HKEY_LOCAL_MACHINE\\SYSTEM\r\n    Linked    REG_DWORD    0x0\r\n";
    assert!(camera_connected(connected));
    assert!(!camera_connected(unplugged));
    assert!(!camera_connected(""));
}

#[test]
fn a_windows_camera_is_the_listed_name_or_the_file_stem_with_a_capital() {
    use crate::programs::Program;
    let programs = vec![Program {
        name: "Discord".to_string(),
        command: r"C:\Program Files\Discord\Discord.exe".to_string(),
        ..Program::default()
    }];
    let desktop_camera = |name: &str| Camera {
        name: name.to_string(),
        store: false,
    };
    assert_eq!(
        shown_name(&desktop_camera("discord.exe"), &programs),
        "Discord"
    );
    assert_eq!(shown_name(&desktop_camera("tools.exe"), &programs), "Tools");
    assert_eq!(shown_name(&desktop_camera("chrome.exe"), &[]), "Chrome");
}

#[test]
fn a_list_that_cannot_be_read_keeps_the_last_one_until_the_third_look_in_a_row() {
    let mut kept = super::Kept::default();
    let discord = Some(vec!["Discord".to_string()]);
    assert_eq!(kept.settle(discord.clone()), discord);
    assert_eq!(kept.settle(None), discord);
    assert_eq!(kept.settle(None), discord);
    assert_eq!(kept.settle(None), None);
    assert_eq!(kept.settle(Some(Vec::new())), Some(Vec::new()));
}

#[test]
fn a_mic_that_cannot_be_read_is_unknown_only_at_the_third_look_in_a_row() {
    let mut since = super::Since::default();
    let read = |mic: Option<&[&str]>| Reading {
        mic: mic.map(|names| names.iter().map(|name| name.to_string()).collect()),
        camera: Some(Vec::new()),
        mic_muted: None,
    };
    assert!(!on_air_of(read(Some(&["Discord"])), 0, &mut since).mic_unknown);
    let first = on_air_of(read(None), 0, &mut since);
    assert!(!first.mic_unknown && first.mic.len() == 1);
    assert!(!on_air_of(read(None), 0, &mut since).mic_unknown);
    let third = on_air_of(read(None), 0, &mut since);
    assert!(third.mic_unknown && third.mic.is_empty());
    assert!(!third.camera_unknown);
}

#[test]
fn a_camera_held_by_the_sound_server_or_an_unlisted_program_is_a_program() {
    use super::camera::holder_label;
    assert_eq!(holder_label("pipewire", Some("Chrome")), "A program");
    assert_eq!(holder_label("wireplumber", None), "A program");
    assert_eq!(holder_label("obs", None), "A program");
    assert_eq!(holder_label("obs", Some("OBS Studio")), "OBS Studio");
}

/// A consent entry as bytes: `reg` writes its text in the console's code page, so a letter of the
/// person's own comes out as a byte that is no UTF-8 letter.
fn desktop_bytes(path: &[u8]) -> Vec<u8> {
    let mut bytes = format!("{WEBCAM}\\NonPackaged\\").into_bytes();
    bytes.extend_from_slice(path);
    bytes.extend_from_slice(
        format!(
            "\r\n    LastUsedTimeStart    REG_QWORD    {}\r\n    LastUsedTimeStop    REG_QWORD    0x0\r\n",
            file_time(T0)
        )
        .as_bytes(),
    );
    bytes
}

#[test]
fn a_camera_of_a_person_with_letters_of_their_own_is_found_by_its_file_name() {
    let oldest = |name: &str| vec![process(Some(r"C:\Users\Jürgen\Tool.exe"), name, T0 - 60)];
    // Code page 850: the `ü` is byte 0x81, which is no UTF-8 letter.
    let cp850 =
        String::from_utf8_lossy(&desktop_bytes(b"C:#Users#J\x81rgen#Tool.exe")).into_owned();
    assert_eq!(
        in_use_of(&cp850, &oldest("Tool.exe")),
        vec![Camera {
            name: "Tool.exe".to_string(),
            store: false
        }]
    );
    // The file name itself is broken: the plain letters and the `.exe` must match the program's name.
    let broken_file =
        String::from_utf8_lossy(&desktop_bytes(b"C:#Users#Me#J\x81rgen.exe")).into_owned();
    let found = in_use_of(
        &broken_file,
        &[process(
            Some(r"C:\Users\Me\Jürgen.exe"),
            "Jürgen.exe",
            T0 - 60,
        )],
    );
    assert_eq!(found[0].name, "Jürgen.exe");
    assert_eq!(shown_name(&found[0], &[]), "Jürgen");
    // A broken name with no plain letter before it matches nothing.
    let nameless = String::from_utf8_lossy(&desktop_bytes(b"C:#Users#Me#\x81.exe")).into_owned();
    assert!(in_use_of(&nameless, &[process(None, "Other.exe", T0 - 60)]).is_empty());
    // Correct UTF-8 text is matched the same way.
    let utf8 = desktop_bytes("C:#Users#Jürgen#Tool.exe".as_bytes());
    let utf8 = String::from_utf8(utf8).expect("utf-8");
    assert_eq!(in_use_of(&utf8, &oldest("Tool.exe")).len(), 1);
}
