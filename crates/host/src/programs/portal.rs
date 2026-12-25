//! The PC's own file window, asked for through the desktop portal
//! (`org.freedesktop.portal.FileChooser`). The portal answers the question at
//! once with the name of a request, and sends the person's answer to that name
//! when they have made it.

use std::collections::HashMap;
use std::ffi::OsString;
use std::os::unix::ffi::OsStringExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use futures_util::StreamExt;
use zbus::message::Type as MessageType;
use zbus::{Connection, MessageStream, OwnedObjectPath, OwnedVariant, Variant};

use super::NoFileWindow;

const PORTAL: &str = "org.freedesktop.portal.Desktop";
const PORTAL_PATH: &str = "/org/freedesktop/portal/desktop";
const FILE_CHOOSER: &str = "org.freedesktop.portal.FileChooser";
const REQUEST: &str = "org.freedesktop.portal.Request";
/// How long the bus and the portal have to take the question. The person's
/// answer has no limit.
const CALL_TIMEOUT: Duration = Duration::from_secs(10);

pub fn choose(folder: bool, title: &str) -> Result<Option<PathBuf>, NoFileWindow> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|_| NoFileWindow)?;
    runtime.block_on(ask(folder, title))
}

async fn within<T>(call: impl Future<Output = zbus::Result<T>>) -> Result<T, NoFileWindow> {
    tokio::time::timeout(CALL_TIMEOUT, call)
        .await
        .map_err(|_| NoFileWindow)?
        .map_err(|_| NoFileWindow)
}

async fn ask(folder: bool, title: &str) -> Result<Option<PathBuf>, NoFileWindow> {
    static ASKED: AtomicU64 = AtomicU64::new(0);
    let connection = within(Connection::session()).await?;
    let rule = format!("type='signal',interface='{REQUEST}',member='Response'");
    within(connection.call_method(
        Some("org.freedesktop.DBus"),
        "/org/freedesktop/DBus",
        Some("org.freedesktop.DBus"),
        "AddMatch",
        &(rule,),
    ))
    .await?;
    // Listened for from before the question, so that a quick answer is not missed.
    let mut messages = MessageStream::from(&connection);
    let number = ASKED.fetch_add(1, Ordering::Relaxed);
    let token = format!("drawerdeck{}_{number}", std::process::id());
    let options: HashMap<&str, Variant> = HashMap::from([
        ("handle_token", Variant::from(token)),
        ("modal", Variant::from(true)),
        ("directory", Variant::from(folder)),
    ]);
    let reply = within(connection.call_method(
        Some(PORTAL),
        PORTAL_PATH,
        Some(FILE_CHOOSER),
        "OpenFile",
        &("", title, options),
    ))
    .await?;
    let request: OwnedObjectPath = reply.body().deserialize().map_err(|_| NoFileWindow)?;
    while let Some(message) = messages.next().await {
        let message = message.map_err(|_| NoFileWindow)?;
        let header = message.header();
        if header.message_type() != MessageType::Signal
            || header.path().map(|path| path.as_str()) != Some(request.as_str())
            || header.member().map(|member| member.as_str()) != Some("Response")
        {
            continue;
        }
        let (response, mut results): (u32, HashMap<String, OwnedVariant>) =
            message.body().deserialize().map_err(|_| NoFileWindow)?;
        return match response {
            0 => {
                let addresses = results
                    .remove("uris")
                    .and_then(|uris| Vec::<String>::try_from(uris).ok())
                    .ok_or(NoFileWindow)?;
                Ok(addresses.first().and_then(|address| path_of(address)))
            }
            // 1: the person closed it.
            1 => Ok(None),
            _ => Err(NoFileWindow),
        };
    }
    Err(NoFileWindow)
}

/// The path of a `file://` address of this PC, or None for any other address.
fn path_of(address: &str) -> Option<PathBuf> {
    let rest = address.strip_prefix("file://")?;
    let path = rest.strip_prefix("localhost").unwrap_or(rest);
    if !path.starts_with('/') {
        return None;
    }
    let mut bytes = Vec::with_capacity(path.len());
    let mut rest = path.bytes();
    while let Some(byte) = rest.next() {
        if byte != b'%' {
            bytes.push(byte);
            continue;
        }
        let digit = |b: Option<u8>| (b? as char).to_digit(16);
        let high = digit(rest.next())?;
        let low = digit(rest.next())?;
        bytes.push((high * 16 + low) as u8);
    }
    (!bytes.contains(&0)).then(|| PathBuf::from(OsString::from_vec(bytes)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_address_is_read_back_to_its_path() {
        assert_eq!(
            path_of("file:///home/u/My%20Apps/%C3%A9%25.AppImage"),
            Some(PathBuf::from("/home/u/My Apps/é%.AppImage"))
        );
        assert_eq!(
            path_of("file://localhost/tmp/a"),
            Some(PathBuf::from("/tmp/a"))
        );
        for other in [
            "https://example.invalid/x",
            "file://elsewhere/tmp/a",
            "file:relative",
            "file:///a%00b",
            "file:///a%2",
            "",
        ] {
            assert_eq!(path_of(other), None, "{other:?}");
        }
    }
}
