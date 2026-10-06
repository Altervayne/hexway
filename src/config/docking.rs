//! `DockEdge` (top/bottom/left/right) and the per-monitor docking preference.
//! Pure data: each monitor can carry its own edge and enabled state, keyed by
//! device name so it correlates with an enumerated monitor without depending on
//! the platform layer.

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
    /// edge.
    pub const DEFAULT: DockEdge = DockEdge::Bottom;
}

// ##########################
// # Per-monitor preference #
// ##########################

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
/// monitor, keyed by device name. Device names compare ignoring ASCII case, so
/// `\\.\display1` is the monitor the platform reports as `\\.\DISPLAY1`. Both
/// lookups go through `names_match`, so one monitor never holds two entries.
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
        if let Some(existing) = self.preferences.iter_mut().find(|candidate| {
            names_match(
                &candidate.monitor_device_name,
                &preference.monitor_device_name,
            )
        }) {
            *existing = preference;
        } else {
            self.preferences.push(preference);
        }
    }

    /// The preference for a given monitor, if one has been set.
    pub fn preference_for(&self, monitor_device_name: &str) -> Option<&MonitorDockingPreference> {
        self.preferences
            .iter()
            .find(|candidate| names_match(&candidate.monitor_device_name, monitor_device_name))
    }

    /// The device names the file holds a preference for, as written there.
    pub fn device_names(&self) -> impl Iterator<Item = &str> {
        self.preferences
            .iter()
            .map(|preference| preference.monitor_device_name.as_str())
    }

    /// The preference for a monitor, falling back to the derived default when the
    /// file names no preference for it. The fallback is the bottom edge, with a
    /// bar enabled only on the primary monitor, so a monitor absent from the file
    /// behaves exactly as with no config at all (it gets the default preference,
    /// it is not skipped). This keeps the fallback policy here, so the app never
    /// re-derives it, and a stale entry for a disconnected monitor simply never
    /// matches.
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

/// Whether two monitor device names name the same monitor.
fn names_match(first: &str, second: &str) -> bool {
    first.eq_ignore_ascii_case(second)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{DockEdge, DockingConfiguration, MonitorDockingPreference};

    #[test]
    fn device_name_lookups_ignore_case() {
        let mut docking = DockingConfiguration::new();
        docking.set_preference(MonitorDockingPreference::new(
            "\\\\.\\display1".to_owned(),
            DockEdge::Top,
            true,
        ));
        docking.set_preference(MonitorDockingPreference::new(
            "\\\\.\\DISPLAY1".to_owned(),
            DockEdge::Left,
            false,
        ));
        let preference = docking
            .preference_for("\\\\.\\Display1")
            .expect("the lookup ignores case");
        assert_eq!(preference.edge, DockEdge::Left);
        assert_eq!(docking.preferences.len(), 1);
    }
}
