//! Which bars the connected monitors should have: a pure plan from the bars that
//! exist, the monitors connected now, and the bars the settings resolve to. A
//! bar is its screen, so a bar whose screen still wants one is kept with its new
//! keys, whatever its edge was; only a screen that lost its bar or its monitor
//! drops one. Startup plans from no bars, so startup, a display change, and a
//! settings change share one path.

// -- Crate Imports --
use crate::config::EffectiveBar;
use crate::platform::Monitor;

// ############
// # Bar plan #
// ############

/// An existing bar, as the plan sees it.
pub(super) struct ExistingBar<'bar> {
    pub(super) monitor_device_name: &'bar str,
}

/// What becomes of one existing bar.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum BarFate {
    /// The bar stays on the monitor at this index, taking these keys: re-docked
    /// when its edge or band changed, re-styled when its form did.
    Keep {
        monitor_index: usize,
        bar: EffectiveBar,
    },
    /// The bar goes: its monitor is gone, or its screen no longer has a bar.
    Remove,
}

/// The plan: one fate per existing bar, in the same order, then the bars to
/// build. A fate per position, rather than a list of indices to remove, means
/// applying it never shifts the index of a bar not yet visited.
#[derive(Debug, Default, PartialEq)]
pub(super) struct BarPlan {
    pub(super) existing: Vec<BarFate>,
    pub(super) add: Vec<EffectiveBar>,
}

/// Plan the bars for `monitors`, given `bars` resolved against those same
/// monitors. Existing bars match their monitor by device name, ignoring case;
/// a second bar for one screen is removed.
pub(super) fn plan_bars(
    existing: &[ExistingBar],
    monitors: &[Monitor],
    bars: &[EffectiveBar],
) -> BarPlan {
    let mut plan = BarPlan::default();
    let mut screen_has_bar = vec![false; monitors.len()];
    for existing_bar in existing {
        let matched = monitors.iter().position(|monitor| {
            monitor
                .device_name
                .eq_ignore_ascii_case(existing_bar.monitor_device_name)
        });
        let wanted = matched
            .filter(|monitor_index| !screen_has_bar[*monitor_index])
            .and_then(|monitor_index| bars.iter().find(|bar| bar.screen_index == monitor_index));
        let fate = match wanted {
            Some(bar) => {
                screen_has_bar[bar.screen_index] = true;
                BarFate::Keep {
                    monitor_index: bar.screen_index,
                    bar: *bar,
                }
            }
            None => BarFate::Remove,
        };
        plan.existing.push(fate);
    }

    plan.add = bars
        .iter()
        .filter(|bar| !screen_has_bar.get(bar.screen_index).copied().unwrap_or(true))
        .copied()
        .collect();
    plan
}
