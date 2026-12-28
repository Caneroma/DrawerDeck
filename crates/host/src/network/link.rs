//! The kind of the connection that leaves the PC for the internet: the interface of the default
//! route. Linux reads `/proc/net/route` and `/sys/class/net`; Windows reads the adapters with a
//! gateway. Anything that cannot be told is "other".

use std::path::Path;

use deck_protocol::LinkKind;

/// The link of this PC now.
pub fn this_pc() -> LinkKind {
    #[cfg(target_os = "linux")]
    {
        linux_link(Path::new("/proc/net/route"), Path::new("/sys/class/net"))
    }
    #[cfg(windows)]
    {
        windows_link()
    }
    #[cfg(not(any(target_os = "linux", windows)))]
    {
        LinkKind::Other
    }
}

/// The interface of the default route in the text of `/proc/net/route`: the first line whose
/// destination is 00000000. None when there is no such line.
pub fn default_interface(route: &str) -> Option<String> {
    route.lines().skip(1).find_map(|line| {
        let mut fields = line.split_whitespace();
        let interface = fields.next()?;
        let destination = fields.next()?;
        (destination == "00000000").then(|| interface.to_string())
    })
}

/// The kind of an interface under `net_root` (`/sys/class/net`): Wi-Fi when it has a wireless
/// entry, cable when its link type is Ethernet, else other.
pub fn kind_of(interface: &str, net_root: &Path) -> LinkKind {
    let dir = net_root.join(interface);
    if dir.join("wireless").exists() || dir.join("phy80211").exists() {
        return LinkKind::Wifi;
    }
    let link_type = std::fs::read_to_string(dir.join("type"))
        .ok()
        .and_then(|text| text.trim().parse::<u32>().ok());
    match link_type {
        Some(ARPHRD_ETHER) => LinkKind::Cable,
        _ => LinkKind::Other,
    }
}

/// The link kind read from a route table file and a net directory.
pub fn linux_link(proc_route: &Path, net_root: &Path) -> LinkKind {
    match std::fs::read_to_string(proc_route)
        .ok()
        .and_then(|route| default_interface(&route))
    {
        Some(interface) => kind_of(&interface, net_root),
        None => LinkKind::Other,
    }
}

/// The Linux link type of Ethernet (ARPHRD_ETHER).
const ARPHRD_ETHER: u32 = 1;
/// The Windows interface types of an Ethernet card and of a Wi-Fi adapter.
#[cfg(windows)]
const IF_TYPE_ETHERNET_CSMACD: u32 = 6;
#[cfg(windows)]
const IF_TYPE_IEEE80211: u32 = 71;

/// The link kind of the first adapter that is up and has a gateway: Wi-Fi or cable by its type.
#[cfg(windows)]
pub fn windows_link() -> LinkKind {
    use windows::Win32::Foundation::{ERROR_BUFFER_OVERFLOW, ERROR_SUCCESS};
    use windows::Win32::NetworkManagement::IpHelper::{
        GAA_FLAG_SKIP_ANYCAST, GAA_FLAG_SKIP_DNS_SERVER, GAA_FLAG_SKIP_MULTICAST,
        GetAdaptersAddresses, IF_TYPE_SOFTWARE_LOOPBACK, IP_ADAPTER_ADDRESSES_LH,
    };
    use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
    use windows::Win32::Networking::WinSock::AF_UNSPEC;

    let flags = GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_DNS_SERVER;
    let mut size: u32 = 0;
    let first = unsafe { GetAdaptersAddresses(AF_UNSPEC.0 as u32, flags, None, None, &mut size) };
    if first != ERROR_BUFFER_OVERFLOW.0 || size == 0 {
        return LinkKind::Other;
    }
    let mut buffer: Vec<u64> = vec![0; (size as usize).div_ceil(std::mem::size_of::<u64>())];
    let ptr = buffer.as_mut_ptr().cast::<IP_ADAPTER_ADDRESSES_LH>();
    let result =
        unsafe { GetAdaptersAddresses(AF_UNSPEC.0 as u32, flags, None, Some(ptr), &mut size) };
    if result != ERROR_SUCCESS.0 {
        return LinkKind::Other;
    }
    let mut current = buffer.as_ptr().cast::<IP_ADAPTER_ADDRESSES_LH>();
    let mut guard = 0;
    while !current.is_null() && guard < 512 {
        guard += 1;
        let adapter = unsafe { &*current };
        current = adapter.Next;
        if adapter.IfType == IF_TYPE_SOFTWARE_LOOPBACK
            || adapter.OperStatus != IfOperStatusUp
            || adapter.FirstGatewayAddress.is_null()
        {
            continue;
        }
        return match adapter.IfType {
            IF_TYPE_IEEE80211 => LinkKind::Wifi,
            IF_TYPE_ETHERNET_CSMACD => LinkKind::Cable,
            _ => LinkKind::Other,
        };
    }
    LinkKind::Other
}
