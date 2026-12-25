//! Wake-on-LAN target collection for the system snapshot.
//!
//! A wake target pairs an interface's unicast MAC address with its IPv4 broadcast
//! address. Loopback, down, point-to-point, and unusable addresses are skipped.

use std::net::Ipv4Addr;

use deck_protocol::WakeTarget;

/// Collect wake targets for the current host. Linux reads the interface MAC
/// addresses from `/sys/class/net/<iface>/address` and the broadcast addresses
/// from `if-addrs`; Windows uses `GetAdaptersAddresses`.
pub fn collect_wake_targets() -> Vec<WakeTarget> {
    #[cfg(target_os = "linux")]
    {
        collect_linux_wake_targets(std::path::Path::new("/sys/class/net"))
    }
    #[cfg(windows)]
    {
        collect_windows_wake_targets()
    }
    #[cfg(not(any(target_os = "linux", windows)))]
    {
        Vec::new()
    }
}

/// Parse and normalize a six-byte unicast MAC address into lowercase
/// colon-separated form. All-zero, multicast, and broadcast addresses are
/// rejected, as are mixed separators and non-hex digits.
pub fn parse_mac(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let separator = if trimmed.contains(':') {
        ':'
    } else if trimmed.contains('-') {
        '-'
    } else {
        return None;
    };
    let other = if separator == ':' { '-' } else { ':' };
    if trimmed.contains(other) {
        return None;
    }
    let parts: Vec<&str> = trimmed.split(separator).collect();
    if parts.len() != 6 {
        return None;
    }
    let mut bytes = [0u8; 6];
    for (index, part) in parts.iter().enumerate() {
        if part.len() != 2 || !part.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return None;
        }
        bytes[index] = u8::from_str_radix(part, 16).ok()?;
    }
    if bytes == [0u8; 6] || bytes[0] & 1 != 0 {
        return None;
    }
    Some(format!(
        "{:02x}:{:02x}:{:02x}:{:02x}:{:02x}:{:02x}",
        bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5]
    ))
}

/// Compute the IPv4 broadcast address for a unicast address and netmask.
/// Rejects loopback, unspecified, multicast, broadcast, non-contiguous masks,
/// point-to-point /32 masks, and unusable results.
pub fn broadcast_from(ip: Ipv4Addr, netmask: Ipv4Addr) -> Option<Ipv4Addr> {
    if ip.is_loopback() || ip.is_unspecified() || ip.is_multicast() || ip.is_broadcast() {
        return None;
    }
    let mask = u32::from(netmask);
    let host_bits = !mask;
    if host_bits == 0 || mask == 0 {
        return None;
    }
    if host_bits & host_bits.wrapping_add(1) != 0 {
        return None;
    }
    let broadcast = Ipv4Addr::from(u32::from(ip) | host_bits);
    if broadcast == ip
        || broadcast.is_unspecified()
        || broadcast.is_loopback()
        || broadcast.is_multicast()
        || broadcast.is_broadcast()
    {
        return None;
    }
    Some(broadcast)
}

/// Parse and validate an IPv4 broadcast address from text.
pub fn parse_broadcast(raw: &str) -> Option<String> {
    let ip: Ipv4Addr = raw.trim().parse().ok()?;
    if ip.is_unspecified() || ip.is_loopback() || ip.is_multicast() || ip.is_broadcast() {
        return None;
    }
    Some(ip.to_string())
}

fn dedupe_sorted(mut targets: Vec<WakeTarget>) -> Vec<WakeTarget> {
    targets.sort_by(|left, right| {
        left.mac
            .cmp(&right.mac)
            .then_with(|| left.broadcast.cmp(&right.broadcast))
    });
    targets.dedup_by(|left, right| left.mac == right.mac && left.broadcast == right.broadcast);
    targets
}

#[cfg(target_os = "linux")]
pub fn collect_linux_wake_targets(net_root: &std::path::Path) -> Vec<WakeTarget> {
    if !net_root.is_dir() {
        return Vec::new();
    }
    let Ok(interfaces) = if_addrs::get_if_addrs() else {
        return Vec::new();
    };
    collect_linux_wake_targets_from(net_root, &interfaces)
}

#[cfg(target_os = "linux")]
fn collect_linux_wake_targets_from(
    net_root: &std::path::Path,
    interfaces: &[if_addrs::Interface],
) -> Vec<WakeTarget> {
    let mut targets = Vec::new();
    for interface in interfaces {
        let if_addrs::IfAddr::V4(v4) = &interface.addr else {
            continue;
        };
        if interface.is_loopback()
            || !interface.is_oper_up()
            || interface.is_p2p()
            || v4.ip.is_loopback()
        {
            continue;
        }
        let Ok(raw_mac) = std::fs::read_to_string(net_root.join(&interface.name).join("address"))
        else {
            continue;
        };
        let Some(mac) = parse_mac(&raw_mac) else {
            continue;
        };
        let Some(broadcast) = v4
            .broadcast
            .and_then(|broadcast| parse_broadcast(&broadcast.to_string()))
        else {
            continue;
        };
        targets.push(WakeTarget { mac, broadcast });
    }
    dedupe_sorted(targets)
}

#[cfg(windows)]
fn collect_windows_wake_targets() -> Vec<WakeTarget> {
    use windows::Win32::Foundation::{ERROR_BUFFER_OVERFLOW, ERROR_SUCCESS};
    use windows::Win32::NetworkManagement::IpHelper::{
        GAA_FLAG_SKIP_ANYCAST, GAA_FLAG_SKIP_DNS_SERVER, GAA_FLAG_SKIP_MULTICAST,
        GetAdaptersAddresses, IF_TYPE_SOFTWARE_LOOPBACK, IP_ADAPTER_ADDRESSES_LH,
    };
    use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
    use windows::Win32::Networking::WinSock::{AF_INET, SOCKADDR_IN};

    let flags = GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_DNS_SERVER;
    let mut size: u32 = 0;
    let first = unsafe { GetAdaptersAddresses(AF_INET.0 as u32, flags, None, None, &mut size) };
    if first != ERROR_BUFFER_OVERFLOW.0 || size == 0 {
        return Vec::new();
    }

    let mut buffer: Vec<u64> = Vec::new();
    let mut result;
    let mut attempts = 0;
    loop {
        buffer.clear();
        buffer.resize((size as usize).div_ceil(std::mem::size_of::<u64>()), 0);
        let ptr = buffer.as_mut_ptr().cast::<IP_ADAPTER_ADDRESSES_LH>();
        result =
            unsafe { GetAdaptersAddresses(AF_INET.0 as u32, flags, None, Some(ptr), &mut size) };
        if result != ERROR_BUFFER_OVERFLOW.0 {
            break;
        }
        attempts += 1;
        if attempts >= 3 || size == 0 {
            return Vec::new();
        }
    }
    if result != ERROR_SUCCESS.0 {
        return Vec::new();
    }

    let mut targets = Vec::new();
    let mut current = buffer.as_ptr().cast::<IP_ADAPTER_ADDRESSES_LH>();
    let mut adapter_guard = 0;
    while !current.is_null() && adapter_guard < 512 {
        adapter_guard += 1;
        let adapter = unsafe { &*current };
        current = adapter.Next;
        if adapter.IfType == IF_TYPE_SOFTWARE_LOOPBACK || adapter.OperStatus != IfOperStatusUp {
            continue;
        }
        if adapter.PhysicalAddressLength != 6 {
            continue;
        }
        let Some(mac) = mac_from_bytes([
            adapter.PhysicalAddress[0],
            adapter.PhysicalAddress[1],
            adapter.PhysicalAddress[2],
            adapter.PhysicalAddress[3],
            adapter.PhysicalAddress[4],
            adapter.PhysicalAddress[5],
        ]) else {
            continue;
        };

        let mut unicast = adapter.FirstUnicastAddress;
        let mut unicast_guard = 0;
        while !unicast.is_null() && unicast_guard < 64 {
            unicast_guard += 1;
            let entry = unsafe { &*unicast };
            unicast = entry.Next;
            let sockaddr = entry.Address.lpSockaddr;
            if sockaddr.is_null()
                || entry.Address.iSockaddrLength < std::mem::size_of::<SOCKADDR_IN>() as i32
            {
                continue;
            }
            let family = unsafe { (*sockaddr).sa_family };
            if family != AF_INET {
                continue;
            }
            let sin = unsafe { &*(sockaddr as *const SOCKADDR_IN) };
            let octets = unsafe { sin.sin_addr.S_un.S_un_b };
            let ip = Ipv4Addr::new(octets.s_b1, octets.s_b2, octets.s_b3, octets.s_b4);
            let Some(netmask) = netmask_from_prefix(entry.OnLinkPrefixLength) else {
                continue;
            };
            let Some(broadcast) = broadcast_from(ip, netmask) else {
                continue;
            };
            targets.push(WakeTarget {
                mac: mac.clone(),
                broadcast: broadcast.to_string(),
            });
        }
    }
    dedupe_sorted(targets)
}

#[cfg(windows)]
fn mac_from_bytes(bytes: [u8; 6]) -> Option<String> {
    parse_mac(&format!(
        "{:02x}:{:02x}:{:02x}:{:02x}:{:02x}:{:02x}",
        bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5]
    ))
}

#[cfg(windows)]
fn netmask_from_prefix(prefix: u8) -> Option<Ipv4Addr> {
    if prefix == 0 || prefix > 32 {
        return None;
    }
    Some(Ipv4Addr::from(u32::MAX << (32 - prefix)))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(target_os = "linux")]
    use std::fs;
    use std::net::Ipv4Addr;
    #[cfg(target_os = "linux")]
    use std::path::Path;

    #[test]
    fn parse_mac_normalizes_and_rejects_invalid() {
        assert_eq!(
            parse_mac("AA:BB:CC:DD:EE:FF"),
            Some("aa:bb:cc:dd:ee:ff".to_string())
        );
        assert_eq!(
            parse_mac(" 02-11-22-33-44-55\n"),
            Some("02:11:22:33:44:55".to_string())
        );
        for bad in [
            "",
            "aa:bb:cc:dd:ee",
            "aa:bb:cc:dd:ee:ff:00",
            "gg:bb:cc:dd:ee:ff",
            "aa:bb:cc:dd:ee:fg",
            "00:00:00:00:00:00",
            "01:00:5e:00:00:01",
            "ff:ff:ff:ff:ff:ff",
            "aabbccddeeff",
            "aa:bb-cc:dd:ee:ff",
        ] {
            assert_eq!(parse_mac(bad), None, "expected None for {bad:?}");
        }
    }

    #[test]
    fn broadcast_from_masks_and_rejects_unusable() {
        assert_eq!(
            broadcast_from(
                Ipv4Addr::new(192, 168, 1, 42),
                Ipv4Addr::new(255, 255, 255, 0)
            ),
            Some(Ipv4Addr::new(192, 168, 1, 255))
        );
        assert_eq!(
            broadcast_from(Ipv4Addr::new(10, 0, 5, 7), Ipv4Addr::new(255, 255, 0, 0)),
            Some(Ipv4Addr::new(10, 0, 255, 255))
        );
        assert_eq!(
            broadcast_from(
                Ipv4Addr::new(172, 16, 0, 1),
                Ipv4Addr::new(255, 255, 255, 252)
            ),
            Some(Ipv4Addr::new(172, 16, 0, 3))
        );
        assert_eq!(
            broadcast_from(
                Ipv4Addr::new(192, 168, 1, 42),
                Ipv4Addr::new(255, 255, 255, 255)
            ),
            None
        );
        assert_eq!(
            broadcast_from(Ipv4Addr::new(192, 168, 1, 42), Ipv4Addr::new(0, 0, 0, 0)),
            None
        );
        assert_eq!(
            broadcast_from(Ipv4Addr::new(127, 0, 0, 1), Ipv4Addr::new(255, 0, 0, 0)),
            None
        );
    }

    #[test]
    fn parse_broadcast_accepts_only_usable_ipv4() {
        assert_eq!(
            parse_broadcast(" 192.168.1.255\n"),
            Some("192.168.1.255".to_string())
        );
        for bad in [
            "",
            "not-an-ip",
            "192.168.1",
            "192.168.1.256",
            "0.0.0.0",
            "127.0.0.1",
            "224.0.0.1",
            "255.255.255.255",
            "::1",
        ] {
            assert_eq!(parse_broadcast(bad), None, "expected None for {bad:?}");
        }
    }

    #[cfg(target_os = "linux")]
    fn write_file(path: &Path, contents: &str) {
        fs::create_dir_all(path.parent().expect("parent")).expect("create parent");
        fs::write(path, contents).expect("write fixture file");
    }

    #[cfg(target_os = "linux")]
    #[allow(clippy::too_many_arguments)]
    fn interface(
        name: &str,
        ip: [u8; 4],
        netmask: [u8; 4],
        broadcast: Option<[u8; 4]>,
        up: bool,
        _loopback: bool,
        p2p: bool,
    ) -> if_addrs::Interface {
        if_addrs::Interface {
            name: name.to_string(),
            addr: if_addrs::IfAddr::V4(if_addrs::Ifv4Addr {
                ip: Ipv4Addr::from(ip),
                netmask: Ipv4Addr::from(netmask),
                prefixlen: 24,
                broadcast: broadcast.map(Ipv4Addr::from),
            }),
            index: None,
            oper_status: if up {
                if_addrs::IfOperStatus::Up
            } else {
                if_addrs::IfOperStatus::Down
            },
            is_p2p: p2p,
            mac_addr: None,
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn linux_collects_active_targets_and_skips_unusable_interfaces() {
        let dir = tempfile::tempdir().expect("temp dir");
        let net = dir.path();
        write_file(&net.join("eth0/address"), "AA:BB:CC:DD:EE:01\n");
        write_file(&net.join("wlan0/address"), "02:11:22:33:44:55\n");
        write_file(&net.join("down0/address"), "02:11:22:33:44:66\n");
        write_file(&net.join("badmac/address"), "not-a-mac\n");
        write_file(&net.join("lo/address"), "00:00:00:00:00:00\n");

        let interfaces = vec![
            interface(
                "lo",
                [127, 0, 0, 1],
                [255, 0, 0, 0],
                Some([127, 255, 255, 255]),
                true,
                true,
                false,
            ),
            interface(
                "eth0",
                [192, 168, 1, 42],
                [255, 255, 255, 0],
                Some([192, 168, 1, 255]),
                true,
                false,
                false,
            ),
            // A second IPv4 address on the same interface must not duplicate the target.
            interface(
                "eth0",
                [192, 168, 1, 43],
                [255, 255, 255, 0],
                Some([192, 168, 1, 255]),
                true,
                false,
                false,
            ),
            interface(
                "wlan0",
                [10, 0, 5, 7],
                [255, 255, 0, 0],
                Some([10, 0, 255, 255]),
                true,
                false,
                false,
            ),
            interface(
                "down0",
                [192, 168, 2, 10],
                [255, 255, 255, 0],
                Some([192, 168, 2, 255]),
                false,
                false,
                false,
            ),
            interface(
                "badmac",
                [192, 168, 3, 10],
                [255, 255, 255, 0],
                Some([192, 168, 3, 255]),
                true,
                false,
                false,
            ),
            interface(
                "missing",
                [192, 168, 4, 10],
                [255, 255, 255, 0],
                Some([192, 168, 4, 255]),
                true,
                false,
                false,
            ),
            interface(
                "nobroadcast",
                [192, 168, 5, 10],
                [255, 255, 255, 0],
                None,
                true,
                false,
                false,
            ),
            interface(
                "p2p0",
                [192, 168, 6, 10],
                [255, 255, 255, 255],
                Some([192, 168, 6, 10]),
                true,
                false,
                true,
            ),
            if_addrs::Interface {
                name: "eth0".to_string(),
                addr: if_addrs::IfAddr::V6(if_addrs::Ifv6Addr {
                    ip: "fe80::1".parse().expect("ipv6"),
                    netmask: "ffff:ffff:ffff:ffff::".parse().expect("ipv6 mask"),
                    prefixlen: 64,
                    broadcast: None,
                }),
                index: None,
                oper_status: if_addrs::IfOperStatus::Up,
                is_p2p: false,
                mac_addr: None,
            },
        ];

        let targets = collect_linux_wake_targets_from(net, &interfaces);
        assert_eq!(
            targets,
            vec![
                WakeTarget {
                    mac: "02:11:22:33:44:55".to_string(),
                    broadcast: "10.0.255.255".to_string(),
                },
                WakeTarget {
                    mac: "aa:bb:cc:dd:ee:01".to_string(),
                    broadcast: "192.168.1.255".to_string(),
                },
            ]
        );

        let missing =
            collect_linux_wake_targets_from(Path::new("/nonexistent/deck-net"), &interfaces);
        assert!(missing.is_empty());
    }
}
