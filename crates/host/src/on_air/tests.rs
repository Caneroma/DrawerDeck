//! On air: what the service shows of the mic and the cameras in use, from a fake reader. Nothing
//! here listens to a mic or opens a camera.

use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use async_trait::async_trait;
use deck_protocol::OnAir;
use tokio::sync::watch;

use super::{OnAirReader, OnAirService, Reading, without_own};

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
        mic: mic.iter().map(|name| name.to_string()).collect(),
        camera: camera.iter().map(|name| name.to_string()).collect(),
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

#[test]
fn a_camera_is_in_use_while_its_stop_time_is_zero_and_only_desktop_programs_count() {
    let text = "HKEY_CURRENT_USER\\Software\\Microsoft\\Windows\\CurrentVersion\\CapabilityAccessManager\\ConsentStore\\webcam\\NonPackaged\\C:#Program Files#Discord#Discord.exe\r\n    LastUsedTimeStart    REG_QWORD    0x1d9a0b0c1d2e3f4\r\n    LastUsedTimeStop    REG_QWORD    0x0\r\n\r\n\
HKEY_CURRENT_USER\\Software\\Microsoft\\Windows\\CurrentVersion\\CapabilityAccessManager\\ConsentStore\\webcam\\NonPackaged\\C:#Tools#old.exe\r\n    LastUsedTimeStart    REG_QWORD    0x1\r\n    LastUsedTimeStop    REG_QWORD    0x2\r\n\r\n\
HKEY_CURRENT_USER\\Software\\Microsoft\\Windows\\CurrentVersion\\CapabilityAccessManager\\ConsentStore\\webcam\\Microsoft.Camera_8wekyb3d8bbwe\r\n    LastUsedTimeStart    REG_QWORD    0x5\r\n    LastUsedTimeStop    REG_QWORD    0x0\r\n\r\n\
HKEY_CURRENT_USER\\Software\\Microsoft\\Windows\\CurrentVersion\\CapabilityAccessManager\\ConsentStore\\webcam\\NonPackaged\\C:#Tools#never.exe\r\n    LastUsedTimeStop    REG_QWORD    0x0\r\n";
    assert_eq!(
        super::camera::in_use_of(text),
        vec!["Discord.exe".to_string()]
    );
    assert_eq!(super::camera::in_use_of(""), Vec::<String>::new());
}

#[test]
fn a_camera_held_by_the_sound_server_or_an_unlisted_program_is_a_program() {
    use super::camera::holder_label;
    assert_eq!(holder_label("pipewire", Some("Chrome")), "A program");
    assert_eq!(holder_label("wireplumber", None), "A program");
    assert_eq!(holder_label("obs", None), "A program");
    assert_eq!(holder_label("obs", Some("OBS Studio")), "OBS Studio");
}

#[test]
fn a_windows_camera_is_the_listed_name_or_the_file_name_with_a_capital() {
    use super::camera::shown_file_name;
    use crate::programs::Program;
    let programs = vec![Program {
        name: "Discord".to_string(),
        command: r"C:\Program Files\Discord\Discord.exe".to_string(),
        ..Program::default()
    }];
    assert_eq!(shown_file_name("discord.exe", &programs), "Discord");
    assert_eq!(shown_file_name("tools.exe", &programs), "Tools.exe");
}
