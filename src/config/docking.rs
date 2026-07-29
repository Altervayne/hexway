//! `DockEdge` (top/bottom/left/right) and the per-monitor docking preference.
//! Pure data: each monitor can carry its own edge and enabled state, keyed by
//! device name so it correlates with an enumerated monitor without depending on
//! the platform layer.
#![expect(
    dead_code,
    reason = "the docking model is laid down here in M0 Task 2; it is first \
              consumed by AppState in M0 Task 5"
)]

// #############
// # Dock edge #
// #############

/// The screen edge a bar docks against.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DockEdge {
    Top,
    Bottom,
    Left,
    Right,
}

impl DockEdge {
    /// The edge a monitor docks to unless its preference says otherwise. Named
    /// rather than hardcoded at the use site so no code assumes a constant
    /// edge; M0 docks the primary monitor's bar here.
    pub const DEFAULT: DockEdge = DockEdge::Bottom;
}

// #######################
// # Per-monitor preference #
// #######################

/// A single monitor's docking preference: which edge its bar docks to and
/// whether a bar is enabled on that monitor at all.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MonitorDockingPreference {
    /// The device name of the monitor this preference applies to.
    pub monitor_device_name: String,
    pub edge: DockEdge,
    pub enabled: bool,
}

impl MonitorDockingPreference {
    pub fn new(monitor_device_name: String, edge: DockEdge, enabled: bool) -> Self {
        Self {
            monitor_device_name,
            edge,
            enabled,
        }
    }
}

// #########################
// # Docking configuration #
// #########################

/// The docking configuration across all monitors: at most one preference per
/// monitor, keyed by device name. Built for N monitors from the start; M0
/// populates it for the primary monitor only.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DockingConfiguration {
    preferences: Vec<MonitorDockingPreference>,
}

impl DockingConfiguration {
    pub fn new() -> Self {
        Self {
            preferences: Vec::new(),
        }
    }

    /// Insert a preference, replacing any existing one for the same monitor.
    pub fn set_preference(&mut self, preference: MonitorDockingPreference) {
        if let Some(existing) = self
            .preferences
            .iter_mut()
            .find(|candidate| candidate.monitor_device_name == preference.monitor_device_name)
        {
            *existing = preference;
        } else {
            self.preferences.push(preference);
        }
    }

    /// The preference for a given monitor, if one has been set.
    pub fn preference_for(&self, monitor_device_name: &str) -> Option<&MonitorDockingPreference> {
        self.preferences
            .iter()
            .find(|candidate| candidate.monitor_device_name == monitor_device_name)
    }

    /// All configured preferences, in insertion order.
    pub fn preferences(&self) -> &[MonitorDockingPreference] {
        &self.preferences
    }

    /// The preference for a monitor, falling back to the derived default when the
    /// file names no preference for it. The fallback is the same rule the bar used
    /// before docking was persisted — bottom edge, a bar enabled only on the
    /// primary monitor — so a monitor absent from the file behaves exactly as it
    /// did with no config at all (it gets the default preference, it is not
    /// skipped). This keeps the fallback policy here, so the app never re-derives
    /// it, and a stale entry for a disconnected monitor simply never matches.
    pub fn preference_or_default(
        &self,
        monitor_device_name: &str,
        is_primary: bool,
    ) -> MonitorDockingPreference {
        match self.preference_for(monitor_device_name) {
            Some(preference) => preference.clone(),
            None => MonitorDockingPreference::new(
                monitor_device_name.to_owned(),
                DockEdge::DEFAULT,
                is_primary,
            ),
        }
    }
}
