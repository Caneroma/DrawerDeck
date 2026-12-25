//! Linux: a script runs in a session of its own, so what is its own is every
//! process of that session. A window cannot be asked for; a program that has one
//! is connected to the display server, which the kernel can tell.

use std::collections::HashSet;
use std::io::{Error, ErrorKind, Read as _, Result, Write as _};
use std::os::fd::{AsRawFd as _, FromRawFd as _, OwnedFd};
use std::path::{Path, PathBuf};
use std::time::Duration;

use tokio::time::Instant;

use super::{Proc, to_end};
use crate::programs::parse_stat;

/// How long a process has to end by itself once it was asked.
const KINDLY: Duration = Duration::from_secs(3);
const LOOK_EVERY: Duration = Duration::from_millis(100);

/// Ends the script whose process is `leader` and whose text is in `file`. True
/// when that process is left running: it has become a program with a window.
pub(in crate::macros) async fn end(leader: u32, file: PathBuf) -> bool {
    let look = {
        let file = file.clone();
        move || {
            let file = file.clone();
            tokio::task::spawn_blocking(move || targets(leader, &file))
        }
    };
    let Ok((first, left)) = look().await else {
        return false;
    };
    signal(&first, libc::SIGTERM);
    let deadline = Instant::now() + KINDLY;
    while Instant::now() < deadline {
        tokio::time::sleep(LOOK_EVERY).await;
        match look().await {
            Ok((remaining, _)) if remaining.is_empty() => return left,
            _ => {}
        }
    }
    // Held still first, so that none starts another while they are ended.
    for _ in 0..3 {
        let Ok((remaining, _)) = look().await else {
            break;
        };
        if remaining.is_empty() {
            break;
        }
        signal(&remaining, libc::SIGSTOP);
        let again = look().await.map(|(again, _)| again).unwrap_or_default();
        signal(&again, libc::SIGKILL);
        signal(&remaining, libc::SIGKILL);
        tokio::time::sleep(LOOK_EVERY).await;
    }
    left
}

/// For the end of the app, which cannot wait: ends the script's own process and
/// nothing it opened.
pub(in crate::macros) fn end_at_once(leader: u32, file: &Path) {
    let (members, still_script) = members(leader, file);
    if to_end(&members, leader, still_script).contains(&leader) {
        signal(&[leader], libc::SIGKILL);
    }
}

/// What to end now, and whether the script's process is left.
fn targets(leader: u32, file: &Path) -> (Vec<u32>, bool) {
    let (members, still_script) = members(leader, file);
    let end = to_end(&members, leader, still_script);
    let left = members.iter().any(|p| p.pid == leader) && !end.contains(&leader);
    (end, left)
}

fn signal(pids: &[u32], signal: libc::c_int) {
    let own = std::process::id();
    for &pid in pids {
        if pid <= 1 || pid == own {
            continue;
        }
        if let Ok(pid) = libc::pid_t::try_from(pid) {
            // SAFETY: a signal to one process; a positive id reaches no group.
            unsafe { libc::kill(pid, signal) };
        }
    }
}

/// The running processes of the session `leader` began, and whether the leader
/// still runs the script in `file`.
fn members(leader: u32, file: &Path) -> (Vec<Proc>, bool) {
    let display = display_clients().ok();
    let mut members = Vec::new();
    let mut still_script = true;
    let entries = std::fs::read_dir("/proc").into_iter().flatten().flatten();
    for entry in entries {
        let Some(pid) = entry.file_name().to_str().and_then(|n| n.parse().ok()) else {
            continue;
        };
        let at = entry.path();
        let Some((state, parent, session)) = std::fs::read(at.join("stat"))
            .ok()
            .and_then(|stat| parse_stat(&stat))
        else {
            continue;
        };
        // One that has ended and only waits to be reaped is gone.
        if session != leader || state == b'Z' || state == b'X' {
            continue;
        }
        let args = std::fs::read(at.join("cmdline")).unwrap_or_default();
        if pid == leader {
            let name = file.as_os_str().as_encoded_bytes();
            still_script = args.windows(name.len()).any(|part| part == name);
        }
        let windowed = match &display {
            Some(display) => has_window(&at, display),
            None => could_have_a_window(&at),
        };
        members.push(Proc {
            pid,
            parent,
            exe: std::fs::read_link(at.join("exe")).ok(),
            args,
            windowed,
        });
    }
    (members, still_script)
}

/// Whether one of the process's open files is a connection to a display server.
/// A process whose files cannot be seen counts as having a window: it is left.
fn has_window(at: &Path, display: &HashSet<u64>) -> bool {
    let files = match std::fs::read_dir(at.join("fd")) {
        Ok(files) => files,
        Err(error) => return error.kind() == ErrorKind::PermissionDenied,
    };
    files.flatten().any(|file| {
        std::fs::read_link(file.path()).is_ok_and(|link| {
            link.to_str()
                .and_then(|link| link.strip_prefix("socket:["))
                .and_then(|rest| rest.strip_suffix(']'))
                .and_then(|inode| inode.parse().ok())
                .is_some_and(|inode: u64| display.contains(&inode))
        })
    })
}

/// Where the kernel cannot tell who is connected: a program that has loaded what
/// windows are made with is left.
fn could_have_a_window(at: &Path) -> bool {
    match std::fs::read_to_string(at.join("maps")) {
        Ok(maps) => ["libwayland-client", "libX11.so", "libxcb.so"]
            .iter()
            .any(|library| maps.contains(library)),
        Err(error) => error.kind() == ErrorKind::PermissionDenied,
    }
}

/// Whether a socket of this name is where a display server listens.
fn is_display(name: &[u8], wayland: Option<&[u8]>) -> bool {
    let name = name.strip_prefix(&[0]).unwrap_or(name);
    let name = name.split(|&byte| byte == 0).next().unwrap_or(name);
    let file = name.rsplit(|&byte| byte == b'/').next().unwrap_or(name);
    name.starts_with(b"/tmp/.X11-unix/X")
        || (file.starts_with(b"wayland-") && !file.ends_with(b".lock"))
        || wayland.is_some_and(|own| !own.is_empty() && file == own)
}

const SOCK_DIAG_BY_FAMILY: u16 = 20;
const NLMSG_ERROR: u16 = 2;
const NLMSG_DONE: u16 = 3;
const UDIAG_SHOW_NAME: u32 = 1;
const UDIAG_SHOW_PEER: u32 = 4;
const UNIX_DIAG_NAME: u16 = 0;
const UNIX_DIAG_PEER: u16 = 2;
const HEADER: usize = 16;
const UNIX_MESSAGE: usize = 16;

/// The inodes of the sockets that are the other end of a display server's:
/// what the kernel's socket list (`sock_diag`) says.
fn display_clients() -> Result<HashSet<u64>> {
    // SAFETY: a new socket, owned from here on.
    let socket = unsafe {
        libc::socket(
            libc::AF_NETLINK,
            libc::SOCK_RAW | libc::SOCK_CLOEXEC,
            libc::NETLINK_SOCK_DIAG,
        )
    };
    if socket < 0 {
        return Err(Error::last_os_error());
    }
    // SAFETY: `socket` is open and nothing else owns it.
    let mut socket = std::fs::File::from(unsafe { OwnedFd::from_raw_fd(socket) });
    let wait = libc::timeval {
        tv_sec: 2,
        tv_usec: 0,
    };
    // SAFETY: `wait` lives for the call and its size is given.
    unsafe {
        libc::setsockopt(
            socket.as_raw_fd(),
            libc::SOL_SOCKET,
            libc::SO_RCVTIMEO,
            std::ptr::from_ref(&wait).cast(),
            size_of::<libc::timeval>() as libc::socklen_t,
        )
    };

    let mut request = Vec::with_capacity(40);
    request.extend_from_slice(&40u32.to_ne_bytes());
    request.extend_from_slice(&SOCK_DIAG_BY_FAMILY.to_ne_bytes());
    let dump = (libc::NLM_F_REQUEST | libc::NLM_F_DUMP) as u16;
    request.extend_from_slice(&dump.to_ne_bytes());
    request.extend_from_slice(&[0; 8]); // sequence and sender
    request.extend_from_slice(&[libc::AF_UNIX as u8, 0, 0, 0]);
    request.extend_from_slice(&u32::MAX.to_ne_bytes()); // every state
    request.extend_from_slice(&[0; 4]); // every inode
    request.extend_from_slice(&(UDIAG_SHOW_NAME | UDIAG_SHOW_PEER).to_ne_bytes());
    request.extend_from_slice(&[0; 8]); // cookie
    socket.write_all(&request)?;

    let wayland = std::env::var_os("WAYLAND_DISPLAY");
    let wayland = wayland
        .as_deref()
        .and_then(|name| Path::new(name).file_name())
        .map(|name| name.as_encoded_bytes().to_vec());
    let mut clients = HashSet::new();
    let mut buffer = vec![0u8; 64 * 1024];
    loop {
        let read = socket.read(&mut buffer)?;
        if read < HEADER || take_sockets(&buffer[..read], wayland.as_deref(), &mut clients)? {
            return Ok(clients);
        }
    }
}

fn number(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_ne_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

fn short(bytes: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_ne_bytes(bytes.get(at..at + 2)?.try_into().ok()?))
}

/// Reads one answer of the kernel: of every socket that bears a display's name,
/// the other end goes into `clients`. True once the list is at its end.
fn take_sockets(
    mut answer: &[u8],
    wayland: Option<&[u8]>,
    clients: &mut HashSet<u64>,
) -> Result<bool> {
    while answer.len() >= HEADER {
        let length = number(answer, 0).unwrap_or(0) as usize;
        if length < HEADER || length > answer.len() {
            break;
        }
        match short(answer, 4) {
            Some(NLMSG_DONE) => return Ok(true),
            Some(NLMSG_ERROR) => {
                return Err(Error::other("the kernel does not list sockets"));
            }
            _ => {}
        }
        let message = &answer[HEADER..length];
        let (mut name, mut peer) = (None, None);
        let mut rest = message.get(UNIX_MESSAGE..).unwrap_or_default();
        while rest.len() >= 4 {
            let size = usize::from(short(rest, 0).unwrap_or(0));
            if size < 4 || size > rest.len() {
                break;
            }
            match short(rest, 2) {
                Some(UNIX_DIAG_NAME) => name = Some(&rest[4..size]),
                Some(UNIX_DIAG_PEER) => peer = number(rest, 4),
                _ => {}
            }
            rest = rest.get(size.next_multiple_of(4)..).unwrap_or_default();
        }
        if let (Some(name), Some(peer)) = (name, peer)
            && is_display(name, wayland)
        {
            clients.insert(u64::from(peer));
        }
        answer = answer.get(length.next_multiple_of(4)..).unwrap_or_default();
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use std::os::unix::net::{UnixListener, UnixStream};

    use super::*;

    #[test]
    fn a_display_is_known_by_the_name_of_its_socket() {
        for name in [
            "/run/user/1000/wayland-0",
            "/tmp/.X11-unix/X0",
            "\0/tmp/.X11-unix/X1",
            "/run/user/1000/.flatpak/x/wayland-1",
        ] {
            assert!(is_display(name.as_bytes(), None), "{name:?}");
        }
        for name in [
            "/run/user/1000/wayland-0.lock",
            "/run/user/1000/bus",
            "/run/user/1000/pipewire-0",
            "/tmp/.ICE-unix/1",
        ] {
            assert!(!is_display(name.as_bytes(), None), "{name:?}");
        }
        assert!(is_display(
            b"/run/user/1000/gamescope-0",
            Some(b"gamescope-0")
        ));
    }

    #[test]
    fn the_kernel_tells_who_is_connected_to_a_display() {
        let dir = tempfile::tempdir().unwrap();
        let server = UnixListener::bind(dir.path().join("wayland-9")).unwrap();
        let other = UnixListener::bind(dir.path().join("bus")).unwrap();
        let client = UnixStream::connect(dir.path().join("wayland-9")).unwrap();
        let elsewhere = UnixStream::connect(dir.path().join("bus")).unwrap();
        let _accepted = (server.accept().unwrap(), other.accept().unwrap());

        let inode = |socket: &UnixStream| {
            let link = std::fs::read_link(format!("/proc/self/fd/{}", socket.as_raw_fd())).unwrap();
            let link = link.to_str().unwrap();
            link["socket:[".len()..link.len() - 1]
                .parse::<u64>()
                .unwrap()
        };
        let clients = display_clients().expect("the kernel lists sockets");
        assert!(clients.contains(&inode(&client)));
        assert!(!clients.contains(&inode(&elsewhere)));
    }
}
