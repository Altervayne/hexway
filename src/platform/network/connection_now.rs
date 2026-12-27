//! One look at the connection, with nothing listening: whether the internet
//! is reached, and whether the connection counts what it carries.

// -- Windows Imports --
use windows::Win32::Networking::NetworkListManager::{
    INetworkCostManager, INetworkListManager, NLM_CONNECTION_COST_FIXED, NLM_CONNECTION_COST_OVERDATALIMIT,
    NLM_CONNECTION_COST_ROAMING, NLM_CONNECTION_COST_VARIABLE, NetworkListManager,
};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};
use windows::core::Interface;

// -- Crate Imports --
use super::{Connectivity, connectivity_of};

/// The connection at one moment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ConnectionNow {
    pub internet: bool,
    /// It is paid by what it carries, or has a limit.
    pub metered: bool,
}

impl ConnectionNow {
    /// Read it, on a worker inside its apartment. `None` when Windows does not
    /// say whether the internet is reached; a cost it does not say is none.
    pub fn read() -> Option<ConnectionNow> {
        // SAFETY: the manager is made, read and released on this thread; the
        // cost is written into a local, for no particular destination.
        unsafe {
            let manager: INetworkListManager = CoCreateInstance(&NetworkListManager, None, CLSCTX_ALL).ok()?;
            let internet = connectivity_of(manager.GetConnectivity().ok()?) == Connectivity::Internet;
            let mut cost = 0;
            let read = manager
                .cast::<INetworkCostManager>()
                .and_then(|costs| costs.GetCost(&mut cost, std::ptr::null()));
            Some(ConnectionNow { internet, metered: read.is_ok() && counts(cost) })
        }
    }
}

/// Whether the cost `bits` make a download the person's to allow.
fn counts(bits: u32) -> bool {
    let costly = [
        NLM_CONNECTION_COST_FIXED,
        NLM_CONNECTION_COST_VARIABLE,
        NLM_CONNECTION_COST_OVERDATALIMIT,
        NLM_CONNECTION_COST_ROAMING,
    ];
    costly.iter().any(|cost| bits & cost.0 as u32 != 0)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::counts;

    #[test]
    fn a_plan_with_a_limit_or_a_price_counts_and_a_free_or_unknown_one_does_not() {
        for (bits, metered) in [(0, false), (1, false), (0x20001, false), (2, true), (4, true), (0x40001, true), (0x10002, true)] {
            assert_eq!(counts(bits), metered, "{bits:#x}");
        }
    }
}
