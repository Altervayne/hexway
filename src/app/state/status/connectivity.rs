//! The network list and the radios as the network worker sees them, opened
//! on the worker the first time they are wanted and tried again at the next
//! batch while they are not there. A network list that stops answering (its
//! service restarted) reads as not known and is opened again, a bounded
//! number of times in a row. Every handler only nudges the worker.

// -- Crate Imports --
use super::network_worker::NetworkSystem;
use crate::platform::{NetworkList, NetworkReading, Nudge, RadioAnswer, RadioKind, RadioReading, Radios};

/// How many times in a row the network list is opened again after it
/// stopped answering.
const MOST_REOPENS: u32 = 3;

/// Windows' network list and radios, opened on the worker. Field order is
/// drop order: the radios' handlers go before the list's sinks.
pub(super) struct WindowsNetwork {
    radios: Option<Radios>,
    list: Option<NetworkList>,
    nudge: Nudge,
    /// Times in a row the list stopped answering.
    lost: u32,
}

impl WindowsNetwork {
    /// Nothing open yet; changes call `nudge`.
    pub(super) fn new(nudge: Nudge) -> WindowsNetwork {
        WindowsNetwork {
            radios: None,
            list: None,
            nudge,
            lost: 0,
        }
    }
}

impl NetworkSystem for WindowsNetwork {
    fn open(&mut self) {
        if self.list.is_none() && self.lost <= MOST_REOPENS {
            self.list = NetworkList::open(self.nudge.clone());
        }
        if self.radios.is_none() {
            self.radios = Some(Radios::open(self.nudge.clone()));
        }
    }

    fn read_network(&mut self, with_name: bool) -> Option<NetworkReading> {
        let reading = self.list.as_ref()?.read(with_name);
        match reading {
            Some(_) => self.lost = 0,
            None => {
                self.list = None;
                self.lost += 1;
            }
        }
        reading
    }

    fn read_radios(&self) -> Option<Vec<RadioReading>> {
        self.radios.as_ref().map(Radios::read)
    }

    fn radios_settable(&self) -> bool {
        self.radios.as_ref().is_some_and(Radios::allowed)
    }

    fn refresh_radios(&mut self) {
        // A refresh comes on a panel's open and on a wake: a network list
        // that stopped answering gets its tries back.
        self.lost = 0;
        if let Some(radios) = self.radios.as_mut() {
            radios.refresh();
        }
    }

    fn set_radio(&mut self, kind: RadioKind, on: bool, answer: RadioAnswer) -> bool {
        self.radios
            .as_ref()
            .filter(|radios| radios.allowed())
            .is_some_and(|radios| radios.set(kind, on, answer))
    }
}
