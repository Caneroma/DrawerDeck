#![cfg(target_os = "linux")]
//! Whether a program records sound from a microphone, read through the sound
//! server's own listings. A fake `pactl` in a folder of its own, first on PATH,
//! prints what each step of this test writes, and logs every call. The programs
//! are this test process and a short-lived child that the test starts and ends.
//! No sound is recorded, muted or played.

use std::path::{Path, PathBuf};
use std::process::Child;

use deck_host::macros::probes::this_pc;

/// The fake `pactl`: its listings are the files of its folder, and every call is logged.
fn fake_pactl(folder: &Path) {
    let script = format!(
        "#!/bin/sh\necho \"$*\" >> '{0}/calls.log'\ncase \"$*\" in\n\
         \"list source-outputs\") cat '{0}/streams.txt' ;;\n\
         \"list clients\") cat '{0}/clients.txt' ;;\n\
         \"list short sources\") cat '{0}/short.txt' ;;\n\
         \"list sources\") cat '{0}/sources.txt' ;;\n\
         *) exit 1 ;;\nesac\n",
        folder.display()
    );
    let path = folder.join("pactl");
    std::fs::write(&path, script).expect("the fake pactl");
    use std::os::unix::fs::PermissionsExt as _;
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).expect("executable");
}

fn set(folder: &Path, file: &str, text: &str) {
    std::fs::write(folder.join(file), text).expect("a listing");
}

fn unset(folder: &Path, file: &str) {
    let _ = std::fs::remove_file(folder.join(file));
}

/// One recording from `source`, paused or not, as `pactl list source-outputs` writes it.
fn stream(index: u32, client: u32, source: u32, paused: bool, props: &[(&str, &str)]) -> String {
    let mut text = format!(
        "Source Output #{index}\n\tDriver: protocol-native.c\n\tClient: {client}\n\tSource: {source}\n\tCorked: {}\n\tMute: no\n\tProperties:\n",
        if paused { "yes" } else { "no" }
    );
    for (key, value) in props {
        text.push_str(&format!("\t\t{key} = \"{value}\"\n"));
    }
    text
}

/// One client, as `pactl list clients` writes it.
fn client(index: u32, props: &[(&str, &str)]) -> String {
    let mut text = format!("Client #{index}\n\tDriver: protocol-native.c\n\tProperties:\n");
    for (key, value) in props {
        text.push_str(&format!("\t\t{key} = \"{value}\"\n"));
    }
    text
}

fn spawn_child() -> Child {
    std::process::Command::new("sleep")
        .arg("60")
        .spawn()
        .expect("a child process")
}

/// Whether the program `name` records from a microphone, as the PC answers for it alone.
async fn records(name: &str) -> Option<bool> {
    this_pc(std::env::temp_dir().join("unused-program-mics.json"))
        .records(vec![name.to_string()])
        .await[0]
}

#[tokio::test]
async fn a_program_is_recording_from_a_microphone_by_the_sound_servers_listings() {
    let folder: PathBuf = tempfile::tempdir().expect("a folder").keep();
    fake_pactl(&folder);
    let old_path = std::env::var("PATH").unwrap_or_default();
    // SAFETY: this is the only test of this binary, and it sets the variable before
    // any other thread of this process is made.
    unsafe { std::env::set_var("PATH", format!("{}:{old_path}", folder.display())) };

    // This test process is the program: its own name, and its own id.
    let me = std::fs::read_to_string("/proc/self/comm")
        .expect("its name")
        .trim()
        .to_string();
    let my_pid = std::process::id().to_string();
    let mut child = spawn_child();
    let child_pid = child.id().to_string();
    let calls = folder.join("calls.log");

    // 1. The recording names its process by its own id; no source listing is read.
    set(
        &folder,
        "streams.txt",
        &stream(
            1,
            1,
            3,
            false,
            &[
                ("application.name", "tool-one"),
                ("application.process.id", &my_pid),
            ],
        ),
    );
    set(&folder, "clients.txt", "");
    assert_eq!(records(&me).await, Some(true), "own id");

    // 2. The recording has no id: its client's id names the process.
    set(
        &folder,
        "streams.txt",
        &stream(2, 7, 3, false, &[("application.name", "tool-two")]),
    );
    set(
        &folder,
        "clients.txt",
        &client(
            7,
            &[
                ("application.process.id", &my_pid),
                ("application.process.binary", "sound-server"),
                ("other.sec.pid", "1"),
            ],
        ),
    );
    assert_eq!(records(&me).await, Some(true), "client id");

    // 3. The process is a child that the program started: its parent is the program.
    set(
        &folder,
        "streams.txt",
        &stream(3, 1, 3, false, &[("application.process.id", &child_pid)]),
    );
    set(&folder, "clients.txt", "");
    assert_eq!(
        records(&me).await,
        Some(true),
        "the parent of the recording"
    );
    assert_eq!(records("no-such-tool").await, Some(false), "another name");

    // 4. The library's name ends in the process id.
    set(
        &folder,
        "streams.txt",
        &stream(
            4,
            1,
            3,
            false,
            &[("application.name", &format!("cpal-host-{my_pid}"))],
        ),
    );
    set(&folder, "clients.txt", "");
    assert_eq!(
        records(&me).await,
        Some(true),
        "the id at the end of the name"
    );

    // 5. Nothing names a process but the recording's own name.
    set(
        &folder,
        "streams.txt",
        &stream(5, 1, 3, false, &[("application.name", &me)]),
    );
    set(&folder, "clients.txt", "");
    assert_eq!(records(&me).await, Some(true), "the names");

    // The listings of the sources are read when the recording counts, and the
    // short one says the source is a microphone.
    set(
        &folder,
        "short.txt",
        "3\tusb-mic\tmodule-x\ts16le\tRUNNING\n",
    );
    unset(&folder, "sources.txt");
    assert_eq!(records(&me).await, Some(true), "a microphone");

    // A recording of the PC's own output is no microphone.
    set(
        &folder,
        "short.txt",
        "3\tspeakers.monitor\tmodule-x\ts16le\tRUNNING\n",
    );
    assert_eq!(records(&me).await, Some(false), "the monitor by its name");
    set(
        &folder,
        "short.txt",
        "3\tline-out\tmodule-x\ts16le\tRUNNING\n",
    );
    set(
        &folder,
        "sources.txt",
        "Source #3\n\tName: line-out\n\tProperties:\n\t\tdevice.class = \"monitor\"\n",
    );
    assert_eq!(
        records(&me).await,
        Some(false),
        "the monitor by its properties"
    );
    set(
        &folder,
        "sources.txt",
        "Source #3\n\tName: line-out\n\tProperties:\n\t\tdevice.class = \"sound\"\n",
    );
    assert_eq!(
        records(&me).await,
        Some(true),
        "not a monitor by its properties"
    );

    // A source the short listing lacks is no microphone.
    set(
        &folder,
        "short.txt",
        "1\tusb-mic\tmodule-x\ts16le\tRUNNING\n",
    );
    assert_eq!(
        records(&me).await,
        Some(false),
        "a source that is not listed"
    );
    unset(&folder, "short.txt");
    unset(&folder, "sources.txt");

    // A paused recording does not count, whatever its source.
    set(
        &folder,
        "short.txt",
        "3\tusb-mic\tmodule-x\ts16le\tRUNNING\n",
    );
    set(
        &folder,
        "streams.txt",
        &stream(6, 1, 3, true, &[("application.process.id", &my_pid)]),
    );
    assert_eq!(records(&me).await, Some(false), "paused");

    // A client that stays connected while nothing is recorded is no recording,
    // and no source listing is read for it.
    set(&folder, "streams.txt", "");
    set(
        &folder,
        "clients.txt",
        &client(7, &[("application.process.id", &my_pid)]),
    );
    std::fs::write(&calls, "").expect("calls cleared");
    assert_eq!(records(&me).await, Some(false), "a client alone");
    let logged = std::fs::read_to_string(&calls).expect("calls");
    assert!(
        !logged.contains("short sources") && !logged.contains("list sources"),
        "{logged}"
    );

    // Where the sound server cannot be asked, nothing is known.
    unset(&folder, "streams.txt");
    assert_eq!(records(&me).await, None, "no listing");

    let _ = child.kill();
    let _ = child.wait();
    let _ = std::fs::remove_dir_all(&folder);
}
