//! Whether the connection of this PC counts its data. Linux's NetworkManager says so in its
//! `Metered` property; anything else, or a failed read, is not known.

use async_trait::async_trait;

use super::Metered;

/// NetworkManager's word for "metered", "guessed metered", "not metered", "guessed not metered".
pub fn metered_of(value: u32) -> Option<bool> {
    match value {
        1 | 2 => Some(true),
        3 | 4 => Some(false),
        _ => None,
    }
}

/// The metered word of this PC's connection.
pub struct ThisPcMetered;

#[async_trait]
impl Metered for ThisPcMetered {
    async fn metered(&self) -> Option<bool> {
        #[cfg(target_os = "linux")]
        {
            networkmanager_metered().await
        }
        #[cfg(not(target_os = "linux"))]
        {
            None
        }
    }
}

/// Reads NetworkManager's `Metered` property over the system bus, for at most two seconds.
#[cfg(target_os = "linux")]
async fn networkmanager_metered() -> Option<bool> {
    let read = async {
        let connection = zbus::Connection::system().await.ok()?;
        let reply = connection
            .call_method(
                Some("org.freedesktop.NetworkManager"),
                "/org/freedesktop/NetworkManager",
                Some("org.freedesktop.DBus.Properties"),
                "Get",
                &("org.freedesktop.NetworkManager", "Metered"),
            )
            .await
            .ok()?;
        let value: zbus::OwnedVariant = reply.body().deserialize().ok()?;
        metered_of(u32::try_from(value).ok()?)
    };
    tokio::time::timeout(std::time::Duration::from_secs(2), read)
        .await
        .ok()
        .flatten()
}

/// A connection whose metered word is never known.
pub struct NotKnown;

#[async_trait]
impl Metered for NotKnown {
    async fn metered(&self) -> Option<bool> {
        None
    }
}
