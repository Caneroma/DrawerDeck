//! Scripts that nobody closes: a person stops them, a written limit stops them,
//! and quitting ends the script's own process. What has a window or a session of
//! its own is left alone.
#![cfg(target_os = "linux")]

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use deck_host::macros::{MacroError, MacroRegistry, MacroService, MacroSettings};
use deck_protocol::{MacroRun, MacroRunState};

/// A script button whose text is `body`, run by sh.
fn button(id: &str, body: &str, extra: &str) -> String {
    format!(
        "[[macros]]\nid = \"{id}\"\nlabel = \"{id}\"\nkind = \"script\"\ninterpreter = \"sh\"\n{extra}script = '''\n{body}\n'''\n"
    )
}

fn service(toml: &str) -> MacroService {
    MacroService::new(
        MacroRegistry::from_toml(toml).expect("valid macros"),
        MacroSettings::default(),
    )
}

fn run_of(service: &MacroService, run_id: &str) -> MacroRun {
    let runs = service.catalog().runs;
    runs.into_iter()
        .find(|run| run.run_id == run_id)
        .expect("the run is listed")
}

async fn ended(service: &MacroService, run_id: &str) -> MacroRun {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let run = run_of(service, run_id);
        if run.state != MacroRunState::Running as i32 {
            return run;
        }
        assert!(Instant::now() < deadline, "the run did not end");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

/// Alive and not only waiting to be reaped.
fn alive(pid: i32) -> bool {
    std::fs::read_to_string(format!("/proc/{pid}/stat")).is_ok_and(|stat| {
        stat.rsplit_once(')')
            .is_some_and(|(_, rest)| !rest.trim_start().starts_with('Z'))
    })
}

/// Kills what a test left running, also when the test fails.
#[derive(Default)]
struct Leftovers(Vec<i32>);

impl Leftovers {
    async fn pid(&mut self, file: &Path) -> i32 {
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            if let Some(pid) = std::fs::read_to_string(file)
                .ok()
                .and_then(|text| text.trim().parse().ok())
            {
                self.0.push(pid);
                return pid;
            }
            assert!(Instant::now() < deadline, "no process id in {file:?}");
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }
}

impl Drop for Leftovers {
    fn drop(&mut self) {
        for &pid in &self.0 {
            if alive(pid) {
                // SAFETY: a signal to one process this test started.
                unsafe { libc::kill(pid, libc::SIGKILL) };
            }
        }
    }
}

async fn appears(file: &Path) {
    let deadline = Instant::now() + Duration::from_secs(8);
    while !file.exists() {
        assert!(Instant::now() < deadline, "{file:?} did not appear");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

fn path(dir: &tempfile::TempDir, name: &str) -> PathBuf {
    dir.path().join(name)
}

#[tokio::test]
async fn stopping_ends_the_script_and_what_it_started() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path().display();
    let body = format!(
        "echo $$ > {d}/leader\nsleep 30 &\necho $! > {d}/child\nsh -c 'sleep 31 & echo $! > {d}/grandchild; wait' &\nwait"
    );
    let service = service(&button("a", &body, ""));
    let run = service.run("a", false).unwrap().run_id;
    let mut left = Leftovers::default();
    let pids = [
        left.pid(&path(&dir, "leader")).await,
        left.pid(&path(&dir, "child")).await,
        left.pid(&path(&dir, "grandchild")).await,
    ];

    let asked = Instant::now();
    service.stop("a").unwrap();
    let run = ended(&service, &run).await;
    assert!(
        asked.elapsed() < Duration::from_secs(2),
        "{:?}",
        asked.elapsed()
    );
    assert!(run.stopped);
    assert_eq!(run.state, MacroRunState::Failed as i32);
    assert_eq!(run.error, "Stopped");
    for pid in pids {
        assert!(!alive(pid), "{pid} is left");
    }
    // Stopping what is not running is no error, and neither is a second press.
    service.stop("a").unwrap();
    assert!(matches!(service.stop("nope"), Err(MacroError::NotFound(_))));
}

#[tokio::test]
async fn a_script_that_ignores_the_kind_signal_is_ended_after_three_seconds() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path().display();
    let body = format!(
        "trap '' TERM\necho $$ > {d}/leader\nsleep 30 &\necho $! > {d}/child\nwhile :; do sleep 0.2; done"
    );
    let service = service(&button("a", &body, ""));
    let run = service.run("a", false).unwrap().run_id;
    let mut left = Leftovers::default();
    let leader = left.pid(&path(&dir, "leader")).await;
    let child = left.pid(&path(&dir, "child")).await;

    let asked = Instant::now();
    service.stop("a").unwrap();
    tokio::time::sleep(Duration::from_millis(1500)).await;
    assert!(alive(leader), "the kind way comes first and takes its time");
    let run = ended(&service, &run).await;
    let took = asked.elapsed();
    assert!(
        took >= Duration::from_millis(2900) && took < Duration::from_secs(6),
        "{took:?}"
    );
    assert!(run.stopped);
    assert!(!alive(leader) && !alive(child));
}

#[tokio::test]
async fn a_script_may_tidy_up_when_it_is_stopped() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path().display();
    let body = format!(
        "trap 'sleep 0.3; echo done > {d}/tidied; exit 0' TERM\necho $$ > {d}/leader\nsleep 30 & wait"
    );
    let service = service(&button("a", &body, ""));
    let run = service.run("a", false).unwrap().run_id;
    let mut left = Leftovers::default();
    left.pid(&path(&dir, "leader")).await;
    service.stop("a").unwrap();
    assert!(ended(&service, &run).await.stopped);
    assert!(path(&dir, "tidied").exists());
}

#[tokio::test]
async fn what_has_a_session_of_its_own_stays() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path().display();
    let body = format!(
        "setsid sh -c 'echo $$ > {d}/own; exec sleep 30' &\necho $$ > {d}/leader\nsleep 30"
    );
    let service = service(&button("a", &body, ""));
    let run = service.run("a", false).unwrap().run_id;
    let mut left = Leftovers::default();
    let own = left.pid(&path(&dir, "own")).await;
    left.pid(&path(&dir, "leader")).await;
    service.stop("a").unwrap();
    ended(&service, &run).await;
    assert!(alive(own));
}

/// A program that "has a window": it is connected to a display server, which is
/// pretended by a socket with the name of one. It prints after a while and then
/// writes `late`, which it only gets to do if printing still works.
fn windowed_program(dir: &Path) -> String {
    let d = dir.display();
    std::fs::write(
        dir.join("window.py"),
        format!(
            "import socket, subprocess, time, os\ns = socket.socket(socket.AF_UNIX)\ns.connect('{d}/wayland-7')\nhelper = subprocess.Popen(['sleep', '30'])\nopen('{d}/helper', 'w').write(str(helper.pid))\nopen('{d}/window', 'w').write(str(os.getpid()))\ntime.sleep(2.5)\nprint('still here', flush=True)\nopen('{d}/late', 'w').write('x')\ntime.sleep(30)\n"
        ),
    )
    .unwrap();
    format!("python3 {d}/window.py")
}

/// The pretended display server: it takes every connection and keeps it.
fn display(dir: &Path) {
    let listener = std::os::unix::net::UnixListener::bind(dir.join("wayland-7")).expect("socket");
    std::thread::spawn(move || {
        let mut connected = Vec::new();
        for connection in listener.incoming() {
            connected.push(connection);
        }
    });
}

#[tokio::test]
async fn a_program_with_a_window_stays_with_what_belongs_to_it() {
    let dir = tempfile::tempdir().unwrap();
    display(dir.path());
    let d = dir.path().display();
    let body = format!(
        "{} &\nsleep 30 &\necho $! > {d}/other\necho $$ > {d}/leader\nwait",
        windowed_program(dir.path())
    );
    let service = service(&button("a", &body, ""));
    let run = service.run("a", false).unwrap().run_id;
    let mut left = Leftovers::default();
    let window = left.pid(&path(&dir, "window")).await;
    let helper = left.pid(&path(&dir, "helper")).await;
    let other = left.pid(&path(&dir, "other")).await;
    let leader = left.pid(&path(&dir, "leader")).await;

    let asked = Instant::now();
    service.stop("a").unwrap();
    assert!(ended(&service, &run).await.stopped);
    assert!(
        asked.elapsed() < Duration::from_secs(2),
        "{:?}",
        asked.elapsed()
    );
    assert!(!alive(leader) && !alive(other));
    assert!(alive(window) && alive(helper));
    // The run is over, and what the program prints now does not end it.
    appears(&path(&dir, "late")).await;
    assert!(alive(window));
}

#[tokio::test]
async fn a_script_that_became_a_program_with_a_window_is_left_open() {
    let dir = tempfile::tempdir().unwrap();
    display(dir.path());
    let body = format!("exec {}", windowed_program(dir.path()));
    let service = service(&button("a", &body, ""));
    let run = service.run("a", false).unwrap().run_id;
    let mut left = Leftovers::default();
    let window = left.pid(&path(&dir, "window")).await;
    left.pid(&path(&dir, "helper")).await;
    service.stop("a").unwrap();
    assert!(ended(&service, &run).await.stopped);
    appears(&path(&dir, "late")).await;
    assert!(alive(window));
}

#[tokio::test]
async fn what_a_finished_script_left_running_can_go_on_printing() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path().display();
    let body = format!("sh -c 'sleep 1.5; echo late; echo x > {d}/late' &\necho first");
    let service = service(&button("a", &body, ""));
    let run = service.run("a", false).unwrap().run_id;
    let run = ended(&service, &run).await;
    assert_eq!(run.state, MacroRunState::Succeeded as i32);
    assert!(run.output_tail.contains("first"), "{:?}", run.output_tail);
    appears(&path(&dir, "late")).await;
}

#[tokio::test]
async fn a_written_limit_stops_the_script_the_same_way() {
    let dir = tempfile::tempdir().unwrap();
    display(dir.path());
    let d = dir.path().display();
    let body = format!(
        "{} &\ntrap '' TERM\necho $$ > {d}/leader\nwhile :; do sleep 0.2; done",
        windowed_program(dir.path())
    );
    let service = service(&button("a", &body, "timeout_secs = 1\n"));
    let asked = Instant::now();
    let run = service.run("a", false).unwrap().run_id;
    let mut left = Leftovers::default();
    let window = left.pid(&path(&dir, "window")).await;
    left.pid(&path(&dir, "helper")).await;
    let leader = left.pid(&path(&dir, "leader")).await;
    let run = ended(&service, &run).await;
    let took = asked.elapsed();
    assert!(
        took >= Duration::from_millis(3900) && took < Duration::from_secs(7),
        "{took:?}"
    );
    assert_eq!(run.state, MacroRunState::TimedOut as i32);
    assert!(!run.stopped);
    assert!(!alive(leader));
    assert!(alive(window));
}

#[tokio::test]
async fn a_script_that_goes_on_does_not_keep_others_waiting() {
    let toml: String = ["a", "b", "c", "d", "e"]
        .map(|id| button(id, "sleep 30", ""))
        .join("\n");
    let service = service(&toml);
    service.count_scripts_for(Duration::from_millis(400));
    for id in ["a", "b", "c", "d"] {
        service.run(id, false).unwrap();
    }
    assert!(matches!(service.run("e", false), Err(MacroError::Busy)));
    tokio::time::sleep(Duration::from_millis(500)).await;
    service.run("e", false).unwrap();
    // The same button still runs once at a time.
    assert!(matches!(service.run("a", false), Err(MacroError::Busy)));
    let runs = service.catalog().runs;
    for id in ["a", "b", "c", "d", "e"] {
        service.stop(id).unwrap();
    }
    for run in runs {
        assert!(ended(&service, &run.run_id).await.stopped);
    }
}

/// Set for the copy of this test program that runs a script and then ends.
const APP_DIR: &str = "DECK_TEST_APP_DIR";

/// Not a test of its own: the app of the test below, in a process that can end.
#[test]
fn an_app_that_quits_while_a_script_runs() {
    let Some(dir) = std::env::var_os(APP_DIR).map(PathBuf::from) else {
        return;
    };
    let d = dir.display();
    let body = format!(
        "sh -c 'echo $$ > {d}/opened; sleep 1.5; echo late; echo late >&2; echo x > {d}/late; exec sleep 30' &\necho $$ > {d}/leader\nsleep 30 &\necho $! > {d}/waiting\nwait"
    );
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap();
    runtime.block_on(async {
        let service = service(&button("a", &body, ""));
        service.run("a", false).unwrap();
        appears(&dir.join("opened")).await;
        appears(&dir.join("waiting")).await;
    });
    runtime.shutdown_timeout(Duration::from_millis(250));
}

#[tokio::test]
async fn quitting_ends_the_script_and_leaves_what_it_opened() {
    let dir = tempfile::tempdir().unwrap();
    let app = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "an_app_that_quits_while_a_script_runs"])
        .env(APP_DIR, dir.path())
        .stdout(std::process::Stdio::null())
        .status()
        .unwrap();
    assert!(app.success());
    let mut left = Leftovers::default();
    let leader = left.pid(&path(&dir, "leader")).await;
    let opened = left.pid(&path(&dir, "opened")).await;
    left.pid(&path(&dir, "waiting")).await;
    let deadline = Instant::now() + Duration::from_secs(3);
    while alive(leader) {
        assert!(Instant::now() < deadline, "the script is still there");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    // The app is gone: what the script opened prints and goes on all the same.
    appears(&path(&dir, "late")).await;
    assert!(alive(opened));
}

/// The try of a script that is not stored is ended by its own run, and a stored
/// script beside it keeps running.
#[tokio::test]
async fn a_try_that_is_not_stored_is_ended_by_its_run_and_the_stored_script_goes_on() {
    let service = service(&button("kept", "sleep 30", ""));
    let kept = service.run("kept", false).unwrap().run_id;
    let definition = MacroRegistry::from_toml(&button("try", "sleep 30", ""))
        .unwrap()
        .macros()[0]
        .clone();
    let trying = service.run_unstored(definition, false).unwrap().run_id;
    let asked = Instant::now();
    service.stop_run(&trying);
    let run = ended(&service, &trying).await;
    assert!(run.stopped, "the try is stopped");
    assert!(
        asked.elapsed() < Duration::from_secs(5),
        "{:?}",
        asked.elapsed()
    );
    assert_eq!(run_of(&service, &kept).state, MacroRunState::Running as i32);
    service.stop_run(&kept);
    assert!(ended(&service, &kept).await.stopped);
    // A run that has ended, or an id that is not a run, is no error.
    service.stop_run(&trying);
    service.stop_run("no-such-run");
}
