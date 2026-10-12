//! Windows' network list manager with two sinks of ours on it: the
//! machine's connectivity changing, and a network arriving, leaving, changing
//! its connectivity or its name, each nudges the network worker. The sinks
//! only nudge; every read runs on the worker. The name is the network's
//! profile name (the Wi-Fi network's, or "Network" for a cable), read only
//! when asked for, which needs no location access. Unadvised when it drops,
//! on the worker that opened it.

// -- Std Imports --
use std::marker::PhantomData;

// -- Windows Imports --
use windows::Win32::Networking::NetworkListManager::{
    INetwork, INetworkEvents, INetworkEvents_Impl, INetworkListManager, INetworkListManagerEvents,
    INetworkListManagerEvents_Impl, NLM_CONNECTIVITY, NLM_ENUM_NETWORK_CONNECTED, NLM_NETWORK_PROPERTY_CHANGE,
    NetworkListManager,
};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, IConnectionPoint, IConnectionPointContainer};
use windows::core::{GUID, Interface, implement};

// -- Crate Imports --
use super::super::sound::Nudge;
use super::link_kind::link_kind_of;
use super::{Connectivity, NetworkReading, connectivity_of};

/// The most connected networks looked at for the one to name.
const MOST_NETWORKS: usize = 16;

/// The network list manager and the sinks advised on it.
pub struct NetworkList {
    manager: INetworkListManager,
    advised: Vec<(IConnectionPoint, u32)>,
    _not_send: PhantomData<*const ()>,
}

impl NetworkList {
    /// Open the network list and listen to it, its changes calling `nudge`.
    /// `None` when the service is not there.
    pub fn open(nudge: Nudge) -> Option<NetworkList> {
        // SAFETY: creates the manager in this thread's apartment and advises
        // sinks of ours, unadvised in `drop` on this thread.
        unsafe {
            let manager: INetworkListManager = CoCreateInstance(&NetworkListManager, None, CLSCTX_ALL).ok()?;
            let container: IConnectionPointContainer = manager.cast().ok()?;
            let mut list = NetworkList {
                manager,
                advised: Vec::new(),
                _not_send: PhantomData,
            };
            let connectivity: INetworkListManagerEvents = ConnectivityChanges { nudge: nudge.clone() }.into();
            let networks: INetworkEvents = NetworkChanges { nudge }.into();
            for (interface, sink) in [
                (INetworkListManagerEvents::IID, connectivity.cast::<windows::core::IUnknown>().ok()?),
                (INetworkEvents::IID, networks.cast::<windows::core::IUnknown>().ok()?),
            ] {
                let point = container.FindConnectionPoint(&interface).ok()?;
                let cookie = point.Advise(&sink).ok()?;
                list.advised.push((point, cookie));
            }
            Some(list)
        }
    }

    /// The machine's connectivity and the network it uses, named when
    /// `with_name` asks; `None` when the manager did not answer (its service
    /// restarted, say), so the caller opens it again.
    pub fn read(&self, with_name: bool) -> Option<NetworkReading> {
        // SAFETY: reads this thread's manager.
        let bits = unsafe { self.manager.GetConnectivity() }.ok()?;
        let connectivity = connectivity_of(bits);
        let network = (connectivity != Connectivity::None).then(|| self.main_network()).flatten();
        let Some(network) = network else {
            return Some(NetworkReading {
                connectivity,
                kind: None,
                name: None,
            });
        };
        // SAFETY: reads a network this thread's manager handed out.
        let name = with_name
            .then(|| unsafe { network.GetName() }.ok())
            .flatten()
            .map(|name| name.to_string());
        Some(NetworkReading {
            connectivity,
            kind: adapter_of(&network).and_then(link_kind_of),
            name,
        })
    }

    /// The connected network that reaches the internet, else the first one.
    fn main_network(&self) -> Option<INetwork> {
        // SAFETY: enumerates this thread's manager's connected networks, one
        // at a time into a slot of ours.
        unsafe {
            let enumerator = self.manager.GetNetworks(NLM_ENUM_NETWORK_CONNECTED).ok()?;
            let mut first = None;
            for _ in 0..MOST_NETWORKS {
                let mut slot = [None];
                let mut fetched = 0;
                if enumerator.Next(&mut slot, Some(&mut fetched)).is_err() || fetched == 0 {
                    break;
                }
                let Some(network) = slot[0].take() else {
                    break;
                };
                let bits = network.GetConnectivity().unwrap_or(NLM_CONNECTIVITY(0));
                if connectivity_of(bits) == Connectivity::Internet {
                    return Some(network);
                }
                first.get_or_insert(network);
            }
            first
        }
    }
}

/// The adapter carrying `network`'s first connection.
fn adapter_of(network: &INetwork) -> Option<GUID> {
    // SAFETY: reads a network on this thread; one connection into a slot of
    // ours.
    unsafe {
        let connections = network.GetNetworkConnections().ok()?;
        let mut slot = [None];
        let mut fetched = 0;
        connections.Next(&mut slot, Some(&mut fetched)).ok()?;
        slot[0].take().filter(|_| fetched > 0)?.GetAdapterId().ok()
    }
}

impl Drop for NetworkList {
    fn drop(&mut self) {
        for (point, cookie) in &self.advised {
            // SAFETY: unadvises a sink advised in `open`, on this thread.
            unsafe {
                let _ = point.Unadvise(*cookie);
            }
        }
    }
}

/// The machine's connectivity sink: every change is a nudge.
#[implement(INetworkListManagerEvents)]
struct ConnectivityChanges {
    nudge: Nudge,
}

impl INetworkListManagerEvents_Impl for ConnectivityChanges_Impl {
    fn ConnectivityChanged(&self, _connectivity: NLM_CONNECTIVITY) -> windows::core::Result<()> {
        (self.nudge)();
        Ok(())
    }
}

/// The networks' sink: a network coming, going, or changing is a nudge.
#[implement(INetworkEvents)]
struct NetworkChanges {
    nudge: Nudge,
}

impl INetworkEvents_Impl for NetworkChanges_Impl {
    fn NetworkAdded(&self, _network: &GUID) -> windows::core::Result<()> {
        (self.nudge)();
        Ok(())
    }

    fn NetworkDeleted(&self, _network: &GUID) -> windows::core::Result<()> {
        (self.nudge)();
        Ok(())
    }

    fn NetworkConnectivityChanged(&self, _network: &GUID, _connectivity: NLM_CONNECTIVITY) -> windows::core::Result<()> {
        (self.nudge)();
        Ok(())
    }

    fn NetworkPropertyChanged(&self, _network: &GUID, _flags: NLM_NETWORK_PROPERTY_CHANGE) -> windows::core::Result<()> {
        (self.nudge)();
        Ok(())
    }
}
