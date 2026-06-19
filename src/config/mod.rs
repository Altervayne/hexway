//! The configuration model. Persistence arrives in M5; M0 defines the docking
//! preference data only.

// -- Crate Imports --
mod docking;

// `DockEdge` is shared: the platform appbar maps it to an `ABE_*` edge. The
// preference types are consumed by `AppState` when it builds bars per monitor.
pub use docking::{DockEdge, DockingConfiguration, MonitorDockingPreference};
