//! Manual check for the Linux media backend. It connects to the session bus
//! (`DBUS_SESSION_BUS_ADDRESS`, or the default), prints a snapshot, sends Next
//! and PlayPause, then SeekBy, SeekTo, SetShuffle and SetRepeat, printing the
//! snapshot after each step. Keys go to a mock sink, so no
//! real input is sent. Run it against a fake player inside a container, not on
//! a desktop session with real players.

#[cfg(target_os = "linux")]
#[tokio::main]
async fn main() -> std::process::ExitCode {
    use std::sync::Arc;
    use std::time::Duration;

    use deck_host::input::{InputController, MockInputSink};
    use deck_host::media::linux::LinuxMediaBackend;
    use deck_host::media::{MediaBackend, MediaCommand};
    use deck_protocol::RepeatMode;

    let input = InputController::new(Arc::new(MockInputSink::new()));
    let backend = match LinuxMediaBackend::connect(input).await {
        Ok(backend) => backend,
        Err(error) => {
            println!("connect failed: {error}");
            return std::process::ExitCode::FAILURE;
        }
    };

    print_snapshot("before", &backend).await;
    report("Next", backend.control(MediaCommand::Next).await);
    tokio::time::sleep(Duration::from_millis(300)).await;
    print_snapshot("after next", &backend).await;
    report("PlayPause", backend.control(MediaCommand::PlayPause).await);
    tokio::time::sleep(Duration::from_millis(300)).await;
    print_snapshot("after play/pause", &backend).await;
    let steps = [
        ("SeekBy -1000", MediaCommand::SeekBy { offset_ms: -1000 }),
        (
            "SeekTo 10000",
            MediaCommand::SeekTo {
                position_ms: 10_000,
            },
        ),
        ("SetShuffle on", MediaCommand::SetShuffle(true)),
        (
            "SetRepeat track",
            MediaCommand::SetRepeat(RepeatMode::Track),
        ),
    ];
    for (label, command) in steps {
        report(label, backend.control(command).await);
        tokio::time::sleep(Duration::from_millis(300)).await;
        print_snapshot(&format!("after {label}"), &backend).await;
    }
    std::process::ExitCode::SUCCESS
}

#[cfg(target_os = "linux")]
fn report(action: &str, result: Result<(), deck_host::media::MediaError>) {
    match result {
        Ok(()) => println!("control {action}: ok"),
        Err(error) => println!("control {action}: {error:?}"),
    }
}

#[cfg(target_os = "linux")]
async fn print_snapshot(label: &str, backend: &dyn deck_host::media::MediaBackend) {
    let snapshot = backend.snapshot().await;
    println!("== snapshot {label}");
    println!(
        "available={} reason={:?}",
        snapshot.available, snapshot.unavailable_reason
    );
    for player in &snapshot.players {
        println!(
            "player id={} name={:?} state={:?}",
            player.id, player.name, player.state
        );
    }
    println!(
        "active={:?} title={:?} artist={:?} album={:?} state={:?}",
        snapshot.active_player_id, snapshot.title, snapshot.artist, snapshot.album, snapshot.state
    );
    println!(
        "position_ms={} duration_ms={} can_control={} can_seek={} can_next={} can_previous={}",
        snapshot.position_ms,
        snapshot.duration_ms,
        snapshot.can_control,
        snapshot.can_seek,
        snapshot.can_next,
        snapshot.can_previous
    );
    println!(
        "artwork_id={:?} volume={:?} muted={:?} shuffle={} repeat={:?}",
        snapshot.artwork_id, snapshot.volume, snapshot.muted, snapshot.shuffle, snapshot.repeat
    );
}

#[cfg(not(target_os = "linux"))]
fn main() {
    println!("mpris_probe runs on Linux only");
}
