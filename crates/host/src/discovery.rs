//! Best-effort mDNS advertisement so a paired phone can find this PC again
//! after its LAN address changes.
//!
//! The advertisement only tells the phone where to try. It carries no secret
//! and does not replace the pinned certificate check: a spoofed record can at
//! worst make a connection attempt fail. Multicast is often blocked by routers,
//! client isolation and firewalls, so every failure here is logged and the host
//! keeps running without discovery.

use std::net::{IpAddr, SocketAddr};
use std::time::Duration;

use mdns_sd::{ServiceDaemon, ServiceInfo};
use thiserror::Error;

/// DNS-SD service type the phone browses for.
pub const SERVICE_TYPE: &str = "_deck._tcp.local.";

/// Instance name used when the host name has no printable characters.
const FALLBACK_INSTANCE_NAME: &str = "Deck Host";

/// A DNS label holds at most 63 bytes.
const MAX_INSTANCE_BYTES: usize = 63;

/// How long shutdown waits for the daemon to confirm the unregister.
const SHUTDOWN_WAIT: Duration = Duration::from_millis(300);

/// Errors from starting the mDNS advertisement.
#[derive(Debug, Error)]
pub enum DiscoveryError {
    #[error("no LAN IPv4 address to advertise")]
    NoAddresses,

    #[error("could not start the mDNS daemon: {0}")]
    Daemon(String),

    #[error("could not register the mDNS service: {0}")]
    Register(String),
}

/// A registered `_deck._tcp` service. Dropping it unregisters the service and
/// shuts the mDNS daemon down.
pub struct Advertiser {
    daemon: ServiceDaemon,
    fullname: String,
}

impl Advertiser {
    /// Register this host on the LAN. `lan_addrs` are the addresses already
    /// chosen for the pairing QR; anything that is not a usable IPv4 LAN
    /// address is dropped.
    pub fn start(
        host_id: &str,
        host_name: &str,
        port: u16,
        lan_addrs: &[IpAddr],
    ) -> Result<Self, DiscoveryError> {
        let addrs = advertised_ipv4(lan_addrs);
        if addrs.is_empty() {
            return Err(DiscoveryError::NoAddresses);
        }
        let instance = instance_name(host_name);
        let hostname = hostname_label(host_id);
        let txt = txt_records(host_id);
        let info = ServiceInfo::new(
            SERVICE_TYPE,
            &instance,
            &hostname,
            addrs.as_slice(),
            port,
            txt.as_slice(),
        )
        .map_err(|error| DiscoveryError::Register(error.to_string()))?;
        let daemon =
            ServiceDaemon::new().map_err(|error| DiscoveryError::Daemon(error.to_string()))?;
        let fullname = info.get_fullname().to_string();
        if let Err(error) = daemon.register(info) {
            let _ = daemon.shutdown();
            return Err(DiscoveryError::Register(error.to_string()));
        }
        Ok(Self { daemon, fullname })
    }
}

impl Drop for Advertiser {
    fn drop(&mut self) {
        if let Ok(status) = self.daemon.unregister(&self.fullname) {
            let _ = status.recv_timeout(SHUTDOWN_WAIT);
        }
        if let Ok(status) = self.daemon.shutdown() {
            let _ = status.recv_timeout(SHUTDOWN_WAIT);
        }
    }
}

/// Start the advertisement for a listener that is already bound. Returns
/// `None` for loopback binds and on any failure, logging a warning without
/// secrets. Discovery never stops the host.
pub fn start_best_effort(
    host_id: &str,
    host_name: &str,
    local_addr: SocketAddr,
    addresses: &[String],
) -> Option<Advertiser> {
    if local_addr.ip().is_loopback() {
        return None;
    }
    let lan_addrs = ips_from_addresses(addresses);
    match Advertiser::start(host_id, host_name, local_addr.port(), &lan_addrs) {
        Ok(advertiser) => {
            tracing::info!(port = local_addr.port(), "advertising Deck Host on the LAN");
            Some(advertiser)
        }
        Err(error) => {
            tracing::warn!(
                error = %error,
                "LAN discovery is unavailable; paired phones must use saved addresses"
            );
            None
        }
    }
}

/// Parse the `ip:port` strings used for the pairing QR and keep their IPs.
/// Entries that are not socket addresses (host names from config) are skipped.
pub fn ips_from_addresses(addresses: &[String]) -> Vec<IpAddr> {
    addresses
        .iter()
        .filter_map(|address| address.trim().parse::<SocketAddr>().ok())
        .map(|addr| addr.ip())
        .collect()
}

/// Keep IPv4 addresses that a phone on the same network can reach: drops
/// loopback, link-local, unspecified and multicast, removes duplicates and
/// keeps the input order.
pub fn advertised_ipv4(addrs: &[IpAddr]) -> Vec<IpAddr> {
    let mut kept: Vec<IpAddr> = Vec::new();
    for addr in addrs {
        let IpAddr::V4(v4) = addr else {
            continue;
        };
        if v4.is_loopback() || v4.is_link_local() || v4.is_unspecified() || v4.is_multicast() {
            continue;
        }
        if !kept.contains(addr) {
            kept.push(*addr);
        }
    }
    kept
}

/// The mDNS instance name: the host name without control characters, trimmed
/// to 63 bytes on a character boundary.
pub fn instance_name(host_name: &str) -> String {
    let cleaned: String = host_name.chars().filter(|ch| !ch.is_control()).collect();
    let trimmed = cleaned.trim();
    let mut name = String::new();
    for ch in trimmed.chars() {
        if name.len() + ch.len_utf8() > MAX_INSTANCE_BYTES {
            break;
        }
        name.push(ch);
    }
    if name.is_empty() {
        FALLBACK_INSTANCE_NAME.to_string()
    } else {
        name
    }
}

/// The advertised host name, `deck-<first 8 host id characters>.local.`.
pub fn hostname_label(host_id: &str) -> String {
    let tag: String = host_id
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric())
        .take(8)
        .collect();
    if tag.is_empty() {
        "deck.local.".to_string()
    } else {
        format!("deck-{tag}.local.")
    }
}

/// TXT records: protocol version and the host id the phone matches against.
pub fn txt_records(host_id: &str) -> Vec<(String, String)> {
    vec![
        ("v".to_string(), "1".to_string()),
        ("id".to_string(), host_id.to_string()),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{Ipv4Addr, Ipv6Addr};

    const HOST_ID: &str = "3f9c2a10-7d4e-4b8a-9c11-5e6f7a8b9c0d";

    fn v4(a: u8, b: u8, c: u8, d: u8) -> IpAddr {
        IpAddr::V4(Ipv4Addr::new(a, b, c, d))
    }

    #[test]
    fn instance_name_keeps_plain_host_names() {
        assert_eq!(instance_name("Rijhan-PC"), "Rijhan-PC");
        assert_eq!(instance_name("  Desk top  "), "Desk top");
    }

    #[test]
    fn instance_name_strips_control_characters() {
        assert_eq!(instance_name("Desk\ntop\t\u{7f}"), "Desktop");
        assert_eq!(instance_name("\u{0}Pixel\r"), "Pixel");
    }

    #[test]
    fn instance_name_falls_back_when_nothing_printable_is_left() {
        assert_eq!(instance_name(""), FALLBACK_INSTANCE_NAME);
        assert_eq!(instance_name("   "), FALLBACK_INSTANCE_NAME);
        assert_eq!(instance_name("\n\t"), FALLBACK_INSTANCE_NAME);
    }

    #[test]
    fn instance_name_trims_to_63_bytes_on_a_character_boundary() {
        let long = "a".repeat(100);
        assert_eq!(instance_name(&long).len(), 63);

        // Each 'é' is two bytes, so 31 of them fill 62 bytes and the 32nd does not fit.
        let accented = "é".repeat(40);
        let trimmed = instance_name(&accented);
        assert_eq!(trimmed.len(), 62);
        assert_eq!(trimmed.chars().count(), 31);
    }

    #[test]
    fn hostname_label_uses_the_first_eight_host_id_characters() {
        assert_eq!(hostname_label(HOST_ID), "deck-3f9c2a10.local.");
        assert_eq!(hostname_label("ab"), "deck-ab.local.");
        assert_eq!(hostname_label(""), "deck.local.");
    }

    #[test]
    fn txt_records_carry_version_and_host_id() {
        assert_eq!(
            txt_records(HOST_ID),
            vec![
                ("v".to_string(), "1".to_string()),
                ("id".to_string(), HOST_ID.to_string()),
            ]
        );
    }

    #[test]
    fn advertised_ipv4_drops_unusable_addresses_and_duplicates() {
        let input = vec![
            IpAddr::V4(Ipv4Addr::LOCALHOST),
            IpAddr::V4(Ipv4Addr::UNSPECIFIED),
            v4(169, 254, 10, 20),
            IpAddr::V6(Ipv6Addr::LOCALHOST),
            IpAddr::V6(Ipv6Addr::new(0xfe80, 0, 0, 0, 0, 0, 0, 1)),
            v4(224, 0, 0, 251),
            v4(192, 168, 1, 20),
            v4(192, 168, 1, 20),
            v4(10, 0, 0, 7),
        ];
        assert_eq!(
            advertised_ipv4(&input),
            vec![v4(192, 168, 1, 20), v4(10, 0, 0, 7)]
        );
    }

    #[test]
    fn ips_from_addresses_parses_socket_addresses_only() {
        let input = vec![
            "192.168.1.20:47653".to_string(),
            " 10.0.0.7:47653 ".to_string(),
            "pc.example:47653".to_string(),
            "[fe80::1]:47653".to_string(),
        ];
        assert_eq!(
            ips_from_addresses(&input),
            vec![
                v4(192, 168, 1, 20),
                v4(10, 0, 0, 7),
                IpAddr::V6(Ipv6Addr::new(0xfe80, 0, 0, 0, 0, 0, 0, 1))
            ]
        );
    }

    #[test]
    fn start_refuses_when_there_is_no_lan_address() {
        let result = Advertiser::start(HOST_ID, "Desk", 47653, &[IpAddr::V4(Ipv4Addr::LOCALHOST)]);
        assert!(matches!(result, Err(DiscoveryError::NoAddresses)));
    }

    #[test]
    fn loopback_binds_never_start_discovery() {
        let loopback: SocketAddr = "127.0.0.1:47653".parse().expect("addr");
        let addresses = vec!["192.168.1.20:47653".to_string()];
        assert!(start_best_effort(HOST_ID, "Desk", loopback, &addresses).is_none());
    }
}
