//! The PC's LAN addresses, as phones reach them: IPv4 of the network cards, without the cards that only exist
//! inside this PC (Docker, virtual machines), VPN cards last, and the card with the default route first. Every
//! caller reads them through here, so the pairing code, the announcement and the CLI agree.

use std::net::Ipv4Addr;

/// Cards made by this PC for its own containers and machines. A phone cannot reach them.
// Names are compared in lower case: "vEthernet (WSL)" is "veth" too.
const VIRTUAL_PREFIXES: [&str; 10] = [
    "docker",
    "br-",
    "veth",
    "virbr",
    "vmnet",
    "vboxnet",
    "lxc",
    "podman",
    "virtualbox",
    "vmware",
];
/// Cards of VPNs. They stay in the list, behind the others.
const VPN_PREFIXES: [&str; 8] = [
    "tun",
    "tap",
    "wg",
    "utun",
    "ppp",
    "tailscale",
    "zt",
    "nordlynx",
];

/// One IPv4 address of one network card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LanCard {
    pub name: String,
    pub ip: Ipv4Addr,
    /// True for the card the default route leaves by.
    pub default_route: bool,
}

fn has_prefix(name: &str, prefixes: &[&str]) -> bool {
    let lower = name.to_ascii_lowercase();
    prefixes.iter().any(|prefix| lower.starts_with(prefix))
}

fn is_virtual(name: &str) -> bool {
    has_prefix(name, &VIRTUAL_PREFIXES)
}

fn is_vpn(name: &str) -> bool {
    has_prefix(name, &VPN_PREFIXES)
}

/// The addresses in the order they are offered: the default route's card first, then the others, VPN cards last.
/// Loopback and unspecified addresses and duplicates are dropped. Cards made for this PC are dropped too, unless
/// nothing else is left: then all of them are kept.
pub fn ordered_lan_ipv4(cards: &[LanCard]) -> Vec<Ipv4Addr> {
    let usable: Vec<&LanCard> = cards
        .iter()
        .filter(|card| !card.ip.is_loopback() && !card.ip.is_unspecified())
        .collect();
    let physical: Vec<&LanCard> = usable
        .iter()
        .copied()
        .filter(|card| !is_virtual(&card.name))
        .collect();
    let mut chosen = if physical.is_empty() {
        usable
    } else {
        physical
    };
    // stable sort: the order the system gave the cards is kept within each group
    chosen.sort_by_key(|card| (is_vpn(&card.name), !card.default_route));
    let mut addresses: Vec<Ipv4Addr> = Vec::new();
    for card in chosen {
        if !addresses.contains(&card.ip) {
            addresses.push(card.ip);
        }
    }
    addresses
}

/// The interface the default IPv4 route leaves by, from the text of `/proc/net/route`. `None` when there is no
/// default route in it.
pub fn default_route_interface(route_table: &str) -> Option<String> {
    route_table.lines().skip(1).find_map(|line| {
        let fields: Vec<&str> = line.split_whitespace().collect();
        match fields.as_slice() {
            [
                iface,
                destination,
                _gateway,
                _flags,
                _refs,
                _use,
                _metric,
                mask,
                ..,
            ] if *destination == "00000000" && *mask == "00000000" => Some((*iface).to_string()),
            _ => None,
        }
    })
}

/// The PC's current LAN IPv4 addresses, read from the network cards now. Empty when no card has one.
pub fn lan_ipv4_addresses() -> Vec<Ipv4Addr> {
    let Ok(interfaces) = if_addrs::get_if_addrs() else {
        return Vec::new();
    };
    let default = default_route_name();
    let cards: Vec<LanCard> = interfaces
        .into_iter()
        .filter_map(|interface| match interface.addr {
            if_addrs::IfAddr::V4(v4) => Some(LanCard {
                default_route: default.as_deref() == Some(interface.name.as_str()),
                name: interface.name,
                ip: v4.ip,
            }),
            _ => None,
        })
        .collect();
    ordered_lan_ipv4(&cards)
}

/// The same addresses as `ip:port` strings, for the pairing code and the CLI.
pub fn lan_socket_addresses(port: u16) -> Vec<String> {
    lan_ipv4_addresses()
        .into_iter()
        .map(|ip| format!("{ip}:{port}"))
        .collect()
}

#[cfg(target_os = "linux")]
fn default_route_name() -> Option<String> {
    let table = std::fs::read_to_string("/proc/net/route").ok()?;
    default_route_interface(&table)
}

#[cfg(not(target_os = "linux"))]
fn default_route_name() -> Option<String> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(name: &str, ip: [u8; 4], default_route: bool) -> LanCard {
        LanCard {
            name: name.to_string(),
            ip: Ipv4Addr::from(ip),
            default_route,
        }
    }

    #[test]
    fn cards_made_for_this_pc_are_left_out() {
        let cards = [
            card("docker0", [172, 17, 0, 1], false),
            card("br-3f1a", [172, 18, 0, 1], false),
            card("veth9c", [172, 19, 0, 1], false),
            card("virbr0", [192, 168, 122, 1], false),
            card("vmnet8", [192, 168, 40, 1], false),
            card("vboxnet0", [192, 168, 56, 1], false),
            card("lxcbr0", [10, 0, 3, 1], false),
            card("podman0", [10, 88, 0, 1], false),
            card("wlan0", [192, 168, 1, 20], true),
            card("eth0", [192, 168, 1, 21], false),
        ];
        assert_eq!(
            ordered_lan_ipv4(&cards),
            vec![
                Ipv4Addr::new(192, 168, 1, 20),
                Ipv4Addr::new(192, 168, 1, 21)
            ]
        );
    }

    #[test]
    fn windows_names_of_the_same_cards_are_left_out_too() {
        let cards = [
            card("vEthernet (WSL)", [172, 25, 0, 1], false),
            card("vEthernet (Default Switch)", [172, 30, 0, 1], false),
            card("VirtualBox Host-Only Network", [192, 168, 56, 1], false),
            card("VMware Network Adapter VMnet1", [192, 168, 80, 1], false),
            card("Wi-Fi", [192, 168, 1, 20], false),
        ];
        assert_eq!(
            ordered_lan_ipv4(&cards),
            vec![Ipv4Addr::new(192, 168, 1, 20)]
        );
    }

    #[test]
    fn when_only_cards_made_for_this_pc_are_left_all_of_them_are_kept() {
        let cards = [
            card("docker0", [172, 17, 0, 1], false),
            card("veth1", [172, 18, 0, 1], false),
        ];
        assert_eq!(
            ordered_lan_ipv4(&cards),
            vec![Ipv4Addr::new(172, 17, 0, 1), Ipv4Addr::new(172, 18, 0, 1)]
        );
    }

    #[test]
    fn vpn_cards_stay_behind_the_others_and_the_default_route_comes_first() {
        let cards = [
            card("tun0", [10, 8, 0, 2], true),
            card("eth0", [192, 168, 1, 21], false),
            card("tailscale0", [100, 64, 0, 3], false),
            card("wlan0", [192, 168, 1, 20], true),
        ];
        assert_eq!(
            ordered_lan_ipv4(&cards),
            vec![
                Ipv4Addr::new(192, 168, 1, 20),
                Ipv4Addr::new(192, 168, 1, 21),
                Ipv4Addr::new(10, 8, 0, 2),
                Ipv4Addr::new(100, 64, 0, 3),
            ]
        );
    }

    #[test]
    fn loopback_and_duplicates_are_dropped() {
        let cards = [
            card("lo", [127, 0, 0, 1], false),
            card("wlan0", [192, 168, 1, 20], false),
            card("wlan0", [192, 168, 1, 20], false),
            card("eth0", [0, 0, 0, 0], false),
        ];
        assert_eq!(
            ordered_lan_ipv4(&cards),
            vec![Ipv4Addr::new(192, 168, 1, 20)]
        );
        assert!(ordered_lan_ipv4(&[card("lo", [127, 0, 0, 1], false)]).is_empty());
    }

    #[test]
    fn the_default_route_card_is_read_from_the_route_table() {
        let table = "Iface\tDestination\tGateway \tFlags\tRefCnt\tUse\tMetric\tMask\t\tMTU\tWindow\tIRTT\n\
                     wlan0\t00000000\t0101A8C0\t0003\t0\t0\t600\t00000000\t0\t0\t0\n\
                     wlan0\t0001A8C0\t00000000\t0001\t0\t0\t600\t00FFFFFF\t0\t0\t0\n\
                     docker0\t000011AC\t00000000\t0001\t0\t0\t0\t0000FFFF\t0\t0\t0\n";
        assert_eq!(default_route_interface(table).as_deref(), Some("wlan0"));
        let no_default = "Iface\tDestination\tGateway\tFlags\tRefCnt\tUse\tMetric\tMask\tMTU\tWindow\tIRTT\n\
                          eth0\t0001A8C0\t00000000\t0001\t0\t0\t100\t00FFFFFF\t0\t0\t0\n";
        assert_eq!(default_route_interface(no_default), None);
        assert_eq!(default_route_interface(""), None);
    }

    #[test]
    fn socket_addresses_carry_the_port() {
        let addresses: Vec<String> = [Ipv4Addr::new(192, 168, 1, 20)]
            .iter()
            .map(|ip| format!("{ip}:47653"))
            .collect();
        assert_eq!(addresses, vec!["192.168.1.20:47653".to_string()]);
    }
}
