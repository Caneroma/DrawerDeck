//! Tests of the Docker link against a pretended `docker` script in a temporary folder. The
//! containers are invented; the real `docker` of this PC is never run or read.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use deck_protocol::InfoTone;
#[cfg(unix)]
use deck_protocol::RowCan;

use super::*;
use crate::apps::{AppLink, AppName, AppSpec, Does};
use crate::connections::store::ConnectionsStore;

const LIST: &str = concat!(
    r#"{"Names":"web-shop-db","State":"running","Status":"Up 3 hours","Labels":"com.docker.compose.project=web-shop"}"#,
    "\n",
    r#"{"Names":"web-shop-api","State":"exited","Status":"Exited (1) 2 days ago","Labels":"com.docker.compose.project=web-shop"}"#,
    "\n",
    r#"{"Names":"web-shop-web","State":"exited","Status":"Exited (0) 5 minutes ago","Labels":"com.docker.compose.project=web-shop"}"#,
    "\n",
    r#"{"Names":"notes","State":"running","Status":"Up 2 days","Labels":""}"#,
    "\n",
);

/// A `docker` script that prints `list` for `ps`, notes `start` and `stop` in `log`, and
/// answers `ps` with `failure` instead when given one.
fn pretend(dir: &Path, list: &str, failure: Option<&str>) -> PathBuf {
    let list_file = dir.join("list.json");
    std::fs::write(&list_file, list).unwrap();
    let log = dir.join("log.txt");
    let ps = match failure {
        Some(text) => format!("echo '{text}' >&2; exit 1"),
        None => format!("cat '{}'", list_file.display()),
    };
    let script = format!(
        "#!/bin/sh\ncase \"$1\" in\nps) {ps} ;;\nstart|stop) echo \"$*\" >> '{}' ;;\n*) exit 2 ;;\nesac\n",
        log.display()
    );
    let path = dir.join("docker");
    std::fs::write(&path, script).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    path
}

fn store(dir: &Path) -> Arc<ConnectionsStore> {
    let store = ConnectionsStore::load(Some(dir.join("connections.toml")));
    store
        .update(|connections| connections.get_mut(AppName::Docker.connection()).on = true)
        .unwrap();
    Arc::new(store)
}

fn link(dir: &Path, tool: Option<PathBuf>) -> DockerLink {
    DockerLink::with_finder(store(dir), Arc::new(move || tool.clone()))
}

fn spec(does: Does, target: &str) -> AppSpec {
    AppSpec::new(AppName::Docker, does, target).unwrap()
}

async fn wait_read(link: &DockerLink) {
    for _ in 0..200 {
        if link.shared.lock().read {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("the list was not read");
}

#[cfg(unix)]
fn log(dir: &Path) -> String {
    std::fs::read_to_string(dir.join("log.txt")).unwrap_or_default()
}

#[test]
fn the_lines_of_the_list_are_read_by_name_project_and_state() {
    let found = parse::lines(LIST);
    assert_eq!(found.len(), 4);
    assert_eq!(found[1].exit_code(), Some(1));
    assert_eq!(found[3].project, None);
}

#[cfg(unix)]
#[tokio::test]
async fn a_button_saved_without_its_name_says_to_choose_it_on_the_pc() {
    let dir = tempfile::tempdir().unwrap();
    let link = link(dir.path(), Some(pretend(dir.path(), LIST, None)));
    let _watching = link.watch();
    wait_read(&link).await;

    for does in [Does::Container, Does::Project] {
        let empty = link.value(&spec(does, ""));
        assert_eq!(empty.line, "Choose it on the PC");
        assert!(empty.dimmed);
        assert!(empty.value.is_empty());
    }
}

#[tokio::test]
async fn a_container_shows_its_state_and_a_stop_asks_first() {
    let dir = tempfile::tempdir().unwrap();
    let link = link(dir.path(), Some(pretend(dir.path(), LIST, None)));
    let _watching = link.watch();
    wait_read(&link).await;

    let running = link.value(&spec(Does::Container, "web-shop-db"));
    assert_eq!(running.value, "Running, 3 h");
    assert!(running.lit);
    assert_eq!(running.ask, "Stop web-shop-db?");

    let failed = link.value(&spec(Does::Container, "web-shop-api"));
    assert_eq!(failed.value, "Stopped by itself");
    assert_eq!(failed.tone, InfoTone::Waits as i32);
    assert!(failed.ask.is_empty());

    let stopped = link.value(&spec(Does::Container, "web-shop-web"));
    assert_eq!(stopped.value, "Stopped");
    assert!(!stopped.lit);
}

#[cfg(unix)]
#[tokio::test]
async fn a_project_lists_its_containers_and_its_start_and_stop_rows() {
    let dir = tempfile::tempdir().unwrap();
    let link = link(dir.path(), Some(pretend(dir.path(), LIST, None)));
    let _watching = link.watch();
    wait_read(&link).await;

    let project = link.value(&spec(Does::Project, "web-shop"));
    assert_eq!(project.value, "1 of 3 running");
    let ids: Vec<&str> = project.rows.iter().map(|row| row.id.as_str()).collect();
    assert_eq!(
        ids,
        [
            "all:start",
            "all:stop",
            "web-shop-db",
            "web-shop-api",
            "web-shop-web"
        ]
    );
    assert_eq!(project.rows[0].can, RowCan::Start as i32);
    assert_eq!(project.rows[1].ask, "Stop all of web-shop?");
}

#[cfg(unix)]
#[tokio::test]
async fn a_start_and_a_stop_run_the_tool_with_the_name_only() {
    let dir = tempfile::tempdir().unwrap();
    let link = link(dir.path(), Some(pretend(dir.path(), LIST, None)));
    let _watching = link.watch();
    wait_read(&link).await;

    let stop = spec(Does::Container, "web-shop-db");
    assert_eq!(link.run(&stop, None).await, Ok(()));
    let start = spec(Does::Container, "web-shop-api");
    assert_eq!(link.run(&start, None).await, Ok(()));
    assert_eq!(log(dir.path()), "stop web-shop-db\nstart web-shop-api\n");

    let all_stop = link
        .run(&spec(Does::Project, "web-shop"), Some("all:stop"))
        .await;
    assert_eq!(all_stop, Ok(()));
    assert_eq!(
        log(dir.path()),
        "stop web-shop-db\nstart web-shop-api\nstop web-shop-db\n"
    );
}

#[cfg(unix)]
#[tokio::test]
async fn a_name_that_is_not_in_the_list_is_never_passed_on() {
    let dir = tempfile::tempdir().unwrap();
    let link = link(dir.path(), Some(pretend(dir.path(), LIST, None)));
    let _watching = link.watch();
    wait_read(&link).await;

    let unknown = spec(Does::Container, "web shop; rm");
    assert_eq!(link.run(&unknown, None).await, Err(NOT_HERE));
    assert_eq!(log(dir.path()), "");
}

#[cfg(unix)]
#[tokio::test]
async fn the_words_for_no_daemon_and_no_tool_are_one_sentence_each() {
    let dir = tempfile::tempdir().unwrap();
    let down = link(
        dir.path(),
        Some(pretend(
            dir.path(),
            "",
            Some("Cannot connect to the Docker daemon"),
        )),
    );
    let _watching = down.watch();
    wait_read(&down).await;
    assert_eq!(down.value(&spec(Does::Container, "x")).line, NOT_RUNNING);

    let none = link(dir.path(), None);
    let _watching = none.watch();
    wait_read(&none).await;
    assert_eq!(none.value(&spec(Does::Container, "x")).line, NOT_INSTALLED);
    assert_eq!(
        none.targets(Does::Container).await.err(),
        Some(Problem(NOT_INSTALLED))
    );
}

#[cfg(unix)]
#[tokio::test]
async fn start_all_runs_one_command_with_every_name_that_is_down() {
    let dir = tempfile::tempdir().unwrap();
    let link = link(dir.path(), Some(pretend(dir.path(), LIST, None)));
    let _watching = link.watch();
    wait_read(&link).await;

    let all_start = link
        .run(&spec(Does::Project, "web-shop"), Some("all:start"))
        .await;
    assert_eq!(all_start, Ok(()));
    assert_eq!(log(dir.path()), "start web-shop-api web-shop-web\n");
}
