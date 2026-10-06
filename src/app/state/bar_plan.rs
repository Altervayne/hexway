//! Which bars the connected monitors should have: a pure plan from the bars that
//! exist, the monitors connected now, and the docking preferences. Startup plans
//! from no bars, so startup and a display change share one path.

// -- Crate Imports --
use crate::config::{DockEdge, DockingConfiguration};
use crate::platform::Monitor;

// ############
// # Bar plan #
// ############

/// An existing bar, as the plan sees it.
pub(super) struct ExistingBar<'bar> {
    pub(super) monitor_device_name: &'bar str,
    pub(super) edge: DockEdge,
}

/// What becomes of one existing bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum BarFate {
    /// The bar stays, re-asserted against the monitor at this index.
    Keep { monitor_index: usize },
    /// The bar goes: its monitor is gone, its bar is disabled, or its edge
    /// changed (it comes back as a planned bar).
    Remove,
}

/// The plan: one fate per existing bar, in the same order, then the bars to
/// build, each as a monitor index and the edge it docks to. A fate per position,
/// rather than a list of indices to remove, means applying it never shifts the
/// index of a bar not yet visited.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct BarPlan {
    pub(super) existing: Vec<BarFate>,
    pub(super) add: Vec<(usize, DockEdge)>,
}

/// Plan the bars for `monitors`. Bars and monitors match by device name, the key
/// the config uses. A monitor the config does not name gets a bar only when it is
/// `default_bar_monitor`, the monitor that was primary at startup, so the default
/// bar does not follow a primary change made while Hexway runs.
pub(super) fn plan_bars(
    existing: &[ExistingBar],
    monitors: &[Monitor],
    docking: &DockingConfiguration,
    default_bar_monitor: Option<&str>,
) -> BarPlan {
    let wanted_edge = |monitor: &Monitor| -> Option<DockEdge> {
        let is_default_monitor =
            default_bar_monitor.is_some_and(|name| name.eq_ignore_ascii_case(&monitor.device_name));
        let preference = docking.preference_or_default(&monitor.device_name, is_default_monitor);
        preference.enabled.then_some(preference.edge)
    };

    let mut plan = BarPlan::default();
    let mut monitor_has_bar = vec![false; monitors.len()];
    for bar in existing {
        let matched = monitors.iter().position(|monitor| {
            monitor
                .device_name
                .eq_ignore_ascii_case(bar.monitor_device_name)
        });
        let fate = match matched {
            Some(monitor_index)
                if !monitor_has_bar[monitor_index]
                    && wanted_edge(&monitors[monitor_index]) == Some(bar.edge) =>
            {
                monitor_has_bar[monitor_index] = true;
                BarFate::Keep { monitor_index }
            }
            _ => BarFate::Remove,
        };
        plan.existing.push(fate);
    }

    for (monitor_index, monitor) in monitors.iter().enumerate() {
        if monitor_has_bar[monitor_index] {
            continue;
        }
        if let Some(edge) = wanted_edge(monitor) {
            plan.add.push((monitor_index, edge));
        }
    }
    plan
}
