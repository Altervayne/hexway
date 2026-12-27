//! The network and the radios, for the network worker: whether Windows
//! reaches the internet, the connected network's kind and name, and the Wi-Fi
//! and Bluetooth radios. Every object lives on the worker that made it, in
//! the multithreaded apartment, and is not `Send`. Every OS callback only
//! calls the worker's nudge; the worker reads again on its own thread.

// Submodules.
mod connection_now;
mod link_kind;
mod network_list;
mod radios;

pub use connection_now::ConnectionNow;
pub use network_list::NetworkList;
pub use radios::{RadioAnswer, Radios};

// -- Windows Imports --
use windows::Win32::Networking::NetworkListManager::{
    NLM_CONNECTIVITY, NLM_CONNECTIVITY_IPV4_INTERNET, NLM_CONNECTIVITY_IPV4_LOCALNETWORK,
    NLM_CONNECTIVITY_IPV4_NOTRAFFIC, NLM_CONNECTIVITY_IPV4_SUBNET, NLM_CONNECTIVITY_IPV6_INTERNET,
    NLM_CONNECTIVITY_IPV6_LOCALNETWORK, NLM_CONNECTIVITY_IPV6_NOTRAFFIC, NLM_CONNECTIVITY_IPV6_SUBNET,
};

/// How far Windows says the machine reaches, its own verdict.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Connectivity {
    /// No network.
    None,
    /// A network, but no internet.
    Local,
    Internet,
}

/// What carries the connection, for its glyph.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkKind {
    Wireless,
    Wired,
}

/// The network as last read. The name is read only when asked for, and its
/// debug form gives only its length, so it never reaches a log.
#[derive(Clone, PartialEq, Eq)]
pub struct NetworkReading {
    pub connectivity: Connectivity,
    /// `None` when no adapter of the connection was matched.
    pub kind: Option<LinkKind>,
    pub name: Option<String>,
}

impl std::fmt::Debug for NetworkReading {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("NetworkReading")
            .field("connectivity", &self.connectivity)
            .field("kind", &self.kind)
            .field("name_length", &self.name.as_ref().map(|name| name.chars().count()))
            .finish()
    }
}

/// A radio Hexway shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RadioKind {
    WiFi,
    Bluetooth,
}

/// A radio's state, as Windows reports it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RadioState {
    On,
    Off,
    /// A hardware switch, the firmware or a missing driver keeps it off.
    Disabled,
}

/// One radio as read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RadioReading {
    pub kind: RadioKind,
    pub state: RadioState,
}

/// The verdict of the network list's connectivity bits: the internet over
/// either protocol, else a network of any kind, traffic or not, else none.
pub(super) fn connectivity_of(bits: NLM_CONNECTIVITY) -> Connectivity {
    let any = |flags: &[NLM_CONNECTIVITY]| flags.iter().any(|flag| bits.0 & flag.0 != 0);
    if any(&[NLM_CONNECTIVITY_IPV4_INTERNET, NLM_CONNECTIVITY_IPV6_INTERNET]) {
        Connectivity::Internet
    } else if any(&[
        NLM_CONNECTIVITY_IPV4_LOCALNETWORK,
        NLM_CONNECTIVITY_IPV6_LOCALNETWORK,
        NLM_CONNECTIVITY_IPV4_SUBNET,
        NLM_CONNECTIVITY_IPV6_SUBNET,
        NLM_CONNECTIVITY_IPV4_NOTRAFFIC,
        NLM_CONNECTIVITY_IPV6_NOTRAFFIC,
    ]) {
        Connectivity::Local
    } else {
        Connectivity::None
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Connectivity, LinkKind, NetworkReading, connectivity_of};
    use windows::Win32::Networking::NetworkListManager::NLM_CONNECTIVITY;

    #[test]
    fn the_internet_over_either_protocol_wins_then_any_network_then_none() {
        let verdict = |bits: i32| connectivity_of(NLM_CONNECTIVITY(bits));
        assert_eq!(verdict(0x42), Connectivity::Internet, "IPv4 internet beside IPv6 with no traffic");
        assert_eq!(verdict(0x400), Connectivity::Internet);
        assert_eq!(verdict(0x20), Connectivity::Local);
        assert_eq!(verdict(0x10 | 0x200), Connectivity::Local);
        assert_eq!(verdict(0x1 | 0x2), Connectivity::Local, "connected with no traffic is not the internet");
        assert_eq!(verdict(0), Connectivity::None);
        assert_eq!(verdict(0x8000), Connectivity::None, "an unknown bit is no connection");
    }

    #[test]
    fn a_reading_never_prints_the_networks_name() {
        let reading = NetworkReading {
            connectivity: Connectivity::Internet,
            kind: Some(LinkKind::Wireless),
            name: Some("Corridor-5G".to_owned()),
        };
        let printed = format!("{reading:?}");
        assert!(!printed.contains("Corridor"), "{printed}");
        assert!(printed.contains("name_length: Some(11)"), "{printed}");
    }
}
