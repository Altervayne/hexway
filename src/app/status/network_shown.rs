//! The network and the radios as shown, from what the network worker read:
//! Windows' own verdict (no network, a network with no internet, the
//! internet), what carries it, and its name only when the person asked for
//! it, cleaned before it reaches layout, and written on a Wide bar only. A
//! network list that is not there reads as not known, never as offline. The
//! machine looks like airplane mode when it lists a Wi-Fi radio, has no
//! network and no radio on.

// -- Crate Imports --
use super::snapshot::NetworkState;
use crate::config::{BarWidth, DockEdge};
use crate::platform::{Connectivity, LinkKind, NetworkReading, RadioKind, RadioReading, RadioState};
use crate::ui::copy::ShownText;
use crate::ui::{LinkShown, NetworkShown, RadioName, RadioStateShown};

/// The network as shown, from `reading`, `None` when nothing was read.
pub(in crate::app) fn network_shown(reading: Option<&NetworkReading>) -> NetworkShown {
    let Some(reading) = reading else {
        return NetworkShown::Unknown;
    };
    let internet = match reading.connectivity {
        Connectivity::None => return NetworkShown::NotConnected,
        Connectivity::Local => false,
        Connectivity::Internet => true,
    };
    NetworkShown::Connected {
        link: match reading.kind {
            Some(LinkKind::Wireless) => LinkShown::Wireless,
            Some(LinkKind::Wired) | None => LinkShown::Wired,
        },
        internet,
        name: reading.name.as_deref().map(ShownText::clean).filter(|name| !name.is_empty()),
    }
}

/// A radio as shown.
pub(in crate::app) fn radio_shown(reading: RadioReading) -> (RadioName, RadioStateShown) {
    let name = match reading.kind {
        RadioKind::WiFi => RadioName::WiFi,
        RadioKind::Bluetooth => RadioName::Bluetooth,
    };
    let state = match reading.state {
        RadioState::On => RadioStateShown::On,
        RadioState::Off => RadioStateShown::Off,
        RadioState::Disabled => RadioStateShown::Unavailable,
    };
    (name, state)
}

/// The radio of `name` as the platform knows it.
pub(in crate::app) fn radio_kind(name: RadioName) -> RadioKind {
    match name {
        RadioName::WiFi => RadioKind::WiFi,
        RadioName::Bluetooth => RadioKind::Bluetooth,
    }
}

/// The network as a bar on `edge` at `width` shows it: named only on a
/// Wide bar, the only one that writes it.
pub(in crate::app) fn network_on_bar(network: &NetworkShown, edge: DockEdge, width: BarWidth) -> NetworkShown {
    let writes = !edge.is_horizontal() && width == BarWidth::Wide;
    match network {
        NetworkShown::Connected { link, internet, .. } if !writes => NetworkShown::Connected {
            link: *link,
            internet: *internet,
            name: None,
        },
        other => other.clone(),
    }
}

/// Whether the machine looks like airplane mode: a Wi-Fi radio listed,
/// nothing connected, and no radio on. A desktop with only a Bluetooth
/// dongle never does.
pub(in crate::app) fn airplane_like(network: &NetworkState) -> bool {
    network.network == NetworkShown::NotConnected
        && network.radio(RadioName::WiFi).is_some()
        && network.radios.iter().flatten().all(|(_, state)| *state != RadioStateShown::On)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{airplane_like, network_on_bar, network_shown, radio_kind, radio_shown};
    use crate::app::status::NetworkState;
    use crate::config::{BarWidth, DockEdge};
    use crate::platform::{Connectivity, LinkKind, NetworkReading, RadioKind, RadioReading, RadioState};
    use crate::ui::copy::ShownText;
    use crate::ui::{LinkShown, NetworkShown, RadioName, RadioStateShown};

    fn reading(connectivity: Connectivity, kind: Option<LinkKind>, name: Option<&str>) -> NetworkReading {
        NetworkReading {
            connectivity,
            kind,
            name: name.map(str::to_owned),
        }
    }

    #[test]
    fn none_local_internet_and_unknown_each_map_to_their_own_state() {
        assert_eq!(network_shown(None), NetworkShown::Unknown);
        assert_eq!(network_shown(Some(&reading(Connectivity::None, None, None))), NetworkShown::NotConnected);
        let local = network_shown(Some(&reading(Connectivity::Local, Some(LinkKind::Wireless), None)));
        assert_eq!(local, NetworkShown::Connected { link: LinkShown::Wireless, internet: false, name: None });
        assert!(local.offline());
        let internet = network_shown(Some(&reading(Connectivity::Internet, Some(LinkKind::Wired), None)));
        assert_eq!(internet, NetworkShown::Connected { link: LinkShown::Wired, internet: true, name: None });
        assert!(!internet.offline() && !network_shown(None).offline());
        let unmatched = network_shown(Some(&reading(Connectivity::Internet, None, None)));
        assert!(matches!(unmatched, NetworkShown::Connected { link: LinkShown::Wired, .. }));
    }

    #[test]
    fn a_name_is_cleaned_and_an_empty_one_is_no_name() {
        let named = network_shown(Some(&reading(Connectivity::Internet, Some(LinkKind::Wireless), Some("Home\u{202E}5G\n"))));
        let NetworkShown::Connected { name: Some(name), .. } = named else {
            panic!("a named network");
        };
        assert_eq!(name, ShownText::clean("Home\u{202E}5G\n"));
        assert!(!name.as_str().contains('\u{202E}') && !name.as_str().contains('\n'));
        let blank = network_shown(Some(&reading(Connectivity::Local, Some(LinkKind::Wireless), Some(""))));
        assert!(matches!(blank, NetworkShown::Connected { name: None, .. }));
    }

    #[test]
    fn radios_map_both_ways_and_a_disabled_one_is_unavailable() {
        let shown = |kind, state| radio_shown(RadioReading { kind, state });
        assert_eq!(shown(RadioKind::WiFi, RadioState::On), (RadioName::WiFi, RadioStateShown::On));
        assert_eq!(shown(RadioKind::Bluetooth, RadioState::Off), (RadioName::Bluetooth, RadioStateShown::Off));
        assert_eq!(shown(RadioKind::WiFi, RadioState::Disabled), (RadioName::WiFi, RadioStateShown::Unavailable));
        for name in RadioName::ALL {
            let (back, _) = shown(radio_kind(name), RadioState::On);
            assert_eq!(back, name);
        }
    }

    fn listed(network: NetworkShown, radios: &[(RadioName, RadioStateShown)]) -> NetworkState {
        NetworkState {
            network,
            radios: Some(radios.to_vec()),
            ..NetworkState::default()
        }
    }

    #[test]
    fn only_a_wide_bar_writes_the_networks_name() {
        let named = NetworkShown::Connected {
            link: LinkShown::Wireless,
            internet: true,
            name: Some(ShownText::clean("Corridor")),
        };
        assert_eq!(network_on_bar(&named, DockEdge::Right, BarWidth::Wide), named);
        for (edge, width) in [(DockEdge::Right, BarWidth::Slim), (DockEdge::Bottom, BarWidth::Wide), (DockEdge::Top, BarWidth::Slim)] {
            let shown = network_on_bar(&named, edge, width);
            assert!(matches!(shown, NetworkShown::Connected { name: None, internet: true, .. }), "{edge:?} {width:?}");
        }
        assert_eq!(network_on_bar(&NetworkShown::NotConnected, DockEdge::Bottom, BarWidth::Slim), NetworkShown::NotConnected);
    }

    #[test]
    fn airplane_mode_needs_a_wifi_radio_and_nothing_on_or_connected() {
        use RadioName::{Bluetooth, WiFi};
        use RadioStateShown::{Off, On};
        let off = NetworkShown::NotConnected;
        assert!(airplane_like(&listed(off.clone(), &[(WiFi, Off), (Bluetooth, Off)])));
        assert!(!airplane_like(&listed(off.clone(), &[(Bluetooth, Off)])), "a Bluetooth dongle alone is a desktop");
        assert!(!airplane_like(&listed(off.clone(), &[])), "no radio listed");
        assert!(!airplane_like(&NetworkState::default()), "nothing read");
        assert!(!airplane_like(&listed(off.clone(), &[(WiFi, Off), (Bluetooth, On)])));
        let wired = NetworkShown::Connected { link: LinkShown::Wired, internet: true, name: None };
        assert!(!airplane_like(&listed(wired, &[(WiFi, Off), (Bluetooth, Off)])));
    }
}
