//! Best-effort mDNS advertisement so a paired phone can find this PC again
//! after its LAN address changes.
//!
//! The advertisement only tells the phone where to try. It carries no secret
//! and does not replace the pinned certificate check: a spoofed record can at
//! worst make a connection attempt fail. Multicast is often blocked by routers,
//! client isolation and firewalls, so every failure here is logged and the host
//! keeps running without discovery.

use std::net::{IpAddr, SocketAddr};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread::JoinHandle;
use std::time::Duration;

use mdns_sd::{ServiceDaemon, ServiceInfo};
use thiserror::Error;

/// DNS-SD service type the phone browses for.
pub const SERVICE_TYPE: &str = "_deck._tcp.local.";

/// Instance name used when the host name has no printable characters.
const FALLBACK_INSTANCE_NAME: &str = "DrawerDeck";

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

/// How often the PC's LAN IPv4 addresses are re-read while the host runs.
const REFRESH_INTERVAL: Duration = Duration::from_secs(30);

/// A registered `_deck._tcp` service. A worker re-reads the LAN addresses every
/// [`REFRESH_INTERVAL`] and re-registers when they change. Dropping the
/// advertiser stops the worker, unregisters the service and shuts the daemon down.
pub struct Advertiser {
    daemon: ServiceDaemon,
    fullname: String,
    refresh_stop: Option<Sender<()>>,
    refresh: Option<JoinHandle<()>>,
}

/// Everything except the addresses needed to build the same service record.
#[derive(Clone)]
struct Registration {
    instance: String,
    hostname: String,
    port: u16,
    txt: Vec<(String, String)>,
}

impl Registration {
    fn info(&self, addrs: &[IpAddr]) -> Result<ServiceInfo, DiscoveryError> {
        ServiceInfo::new(
            SERVICE_TYPE,
            &self.instance,
            &self.hostname,
            addrs,
            self.port,
            self.txt.as_slice(),
        )
        .map_err(|error| DiscoveryError::Register(error.to_string()))
    }
}

impl Advertiser {
    /// Register this host on the LAN. `lan_addrs` are the addresses already
    /// chosen for the pairing QR; anything that is not a usable IPv4 LAN
    /// address is dropped. Later address changes are picked up by the worker.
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
        let registration = Registration {
            instance: instance_name(host_name),
            hostname: hostname_label(host_id),
            port,
            txt: txt_records(host_id),
        };
        let info = registration.info(&addrs)?;
        let daemon =
            ServiceDaemon::new().map_err(|error| DiscoveryError::Daemon(error.to_string()))?;
        let fullname = info.get_fullname().to_string();
        if let Err(error) = daemon.register(info) {
            let _ = daemon.shutdown();
            return Err(DiscoveryError::Register(error.to_string()));
        }
        let (stop_tx, stop_rx) = mpsc::channel::<()>();
        let worker_daemon = daemon.clone();
        let refresh = std::thread::Builder::new()
            .name("deck-mdns-refresh".to_string())
            .spawn(move || {
                refresh_loop(
                    worker_daemon,
                    registration,
                    addrs,
                    stop_rx,
                    REFRESH_INTERVAL,
                )
            });
        let refresh = match refresh {
            Ok(handle) => handle,
            Err(error) => {
                let _ = daemon.shutdown();
                return Err(DiscoveryError::Daemon(format!(
                    "could not start the address refresh thread: {error}"
                )));
            }
        };
        Ok(Self {
            daemon,
            fullname,
            refresh_stop: Some(stop_tx),
            refresh: Some(refresh),
        })
    }
}

impl Drop for Advertiser {
    fn drop(&mut self) {
        // Dropping the sender wakes the worker so it exits without waiting a full interval.
        self.refresh_stop = None;
        if let Some(handle) = self.refresh.take() {
            let _ = handle.join();
        }
        if let Ok(status) = self.daemon.unregister(&self.fullname) {
            let _ = status.recv_timeout(SHUTDOWN_WAIT);
        }
        if let Ok(status) = self.daemon.shutdown() {
            let _ = status.recv_timeout(SHUTDOWN_WAIT);
        }
    }
}

/// Re-reads the LAN addresses until told to stop, re-registering the service
/// with the same instance name whenever the usable set changes. A refresh that
/// finds no addresses keeps the last advertisement, so a brief network gap
/// does not withdraw the service.
fn refresh_loop(
    daemon: ServiceDaemon,
    registration: Registration,
    mut registered: Vec<IpAddr>,
    stop: Receiver<()>,
    interval: Duration,
) {
    loop {
        match stop.recv_timeout(interval) {
            Err(RecvTimeoutError::Timeout) => {}
            Ok(()) | Err(RecvTimeoutError::Disconnected) => return,
        }
        let current = current_lan_ipv4();
        if current.is_empty() || !addresses_changed(&registered, &current) {
            continue;
        }
        let result = registration.info(&current).and_then(|info| {
            daemon
                .register(info)
                .map_err(|error| DiscoveryError::Register(error.to_string()))
        });
        match result {
            Ok(()) => {
                tracing::debug!(
                    addresses = current.len(),
                    "re-advertising DrawerDeck on the current LAN addresses"
                );
                registered = current;
            }
            Err(error) => {
                tracing::warn!(error = %error, "could not refresh the LAN advertisement");
            }
        }
    }
}

/// The PC's current usable LAN IPv4 addresses, read from the interfaces.
pub fn current_lan_ipv4() -> Vec<IpAddr> {
    let addrs: Vec<IpAddr> = crate::lan::lan_ipv4_addresses()
        .into_iter()
        .map(IpAddr::V4)
        .collect();
    advertised_ipv4(&addrs)
}

/// True when the usable IPv4 set differs. Order, duplicates, loopback,
/// link-local and IPv6 entries do not count.
pub fn addresses_changed(registered: &[IpAddr], current: &[IpAddr]) -> bool {
    normalised_ipv4(registered) != normalised_ipv4(current)
}

fn normalised_ipv4(addrs: &[IpAddr]) -> Vec<IpAddr> {
    let mut usable = advertised_ipv4(addrs);
    usable.sort();
    usable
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
            tracing::info!(
                port = local_addr.port(),
                "advertising DrawerDeck on the LAN"
            );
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
    let name = name.trim_end().to_string();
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
        assert_eq!(FALLBACK_INSTANCE_NAME, "DrawerDeck");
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
    fn instance_name_keeps_spaces_and_dots_within_the_label_limit() {
        let name = "Studio. Main PC v2.1";
        assert_eq!(instance_name(name), name);

        let long = format!("{}. {}", "Desk.".repeat(10), "Tower".repeat(10));
        let label = instance_name(&long);
        assert!(label.len() <= MAX_INSTANCE_BYTES, "{label:?}");
        assert!(!label.ends_with(' '), "{label:?}");
    }

    #[test]
    fn registration_with_spaces_and_dots_builds_a_service_record() {
        let registration = Registration {
            instance: instance_name("Studio. Main PC v2.1"),
            hostname: hostname_label(HOST_ID),
            port: 47653,
            txt: txt_records(HOST_ID),
        };
        let info = registration
            .info(&[v4(192, 168, 1, 20)])
            .expect("record with spaces and dots");
        assert_eq!(info.get_port(), 47653);
        assert!(info.get_fullname().ends_with(SERVICE_TYPE));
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
    fn addresses_changed_ignores_order_and_duplicates() {
        let a = v4(192, 168, 1, 20);
        let b = v4(10, 0, 0, 7);
        assert!(!addresses_changed(&[a, b], &[b, a]));
        assert!(!addresses_changed(&[a, a], &[a]));
        assert!(!addresses_changed(&[], &[]));
    }

    #[test]
    fn addresses_changed_ignores_loopback_link_local_and_ipv6() {
        let a = v4(192, 168, 1, 20);
        let noise = [
            IpAddr::V4(Ipv4Addr::LOCALHOST),
            v4(169, 254, 3, 4),
            IpAddr::V4(Ipv4Addr::UNSPECIFIED),
            IpAddr::V6(Ipv6Addr::LOCALHOST),
            IpAddr::V6(Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 5)),
        ];
        let mut with_noise = vec![a];
        with_noise.extend_from_slice(&noise);
        assert!(!addresses_changed(&[a], &with_noise));
        assert!(!addresses_changed(&with_noise, &[a]));
        assert!(!addresses_changed(&noise, &[]));
    }

    #[test]
    fn addresses_changed_detects_added_removed_and_replaced_addresses() {
        let a = v4(192, 168, 1, 20);
        let b = v4(10, 0, 0, 7);
        let c = v4(192, 168, 50, 9);
        assert!(addresses_changed(&[a], &[a, b]));
        assert!(addresses_changed(&[a, b], &[a]));
        assert!(addresses_changed(&[a], &[c]));
        assert!(addresses_changed(&[a], &[]));
    }

    #[test]
    fn registration_keeps_instance_and_fullname_when_addresses_change() {
        let registration = Registration {
            instance: instance_name("Desk"),
            hostname: hostname_label(HOST_ID),
            port: 47653,
            txt: txt_records(HOST_ID),
        };
        let before = registration
            .info(&[v4(192, 168, 1, 20)])
            .expect("first record");
        let after = registration
            .info(&[v4(10, 0, 0, 7)])
            .expect("second record");
        assert_eq!(before.get_fullname(), after.get_fullname());
        assert_eq!(before.get_port(), 47653);
        assert_eq!(after.get_port(), 47653);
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
