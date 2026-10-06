//! Display topology changes: a resolution change, a rotation, or a monitor
//! arriving or leaving. A change arms a settle timer on the host and each further
//! change pushes it back, so a burst of changes reconciles once, against a fresh
//! enumeration, after the displays have been still for the settle delay.

// -- Crate Imports --
use super::AppState;
use super::bar_instance::BarInstance;
use super::bar_plan::{BarFate, ExistingBar, plan_bars};
use super::timers::{TOPOLOGY_SETTLE_DELAY, TOPOLOGY_SETTLE_TIMER};
use crate::config::DockEdge;
use crate::error::Error;
use crate::platform::{Monitor, enumerate_monitors, hold_appbar_reasserts};

// ##############
// # Settlement #
// ##############

impl AppState {
    /// A display change arrived: hold the bars' posted re-asserts and (re)arm the
    /// settle timer. Starting it again under the same id pushes the deadline
    /// back.
    pub(super) fn begin_topology_settle(&mut self) {
        self.topology_settling = true;
        hold_appbar_reasserts(true);
        let armed = self
            .host
            .handle()
            .start_interval_timer(TOPOLOGY_SETTLE_TIMER, TOPOLOGY_SETTLE_DELAY);
        if let Err(error) = armed {
            eprintln!("hexway: display settle timer failed: {error}; reconciling now");
            self.finish_topology_settle();
        }
    }

    /// The settle timer's tick: stop the one-shot timer, release the re-asserts,
    /// and reconcile.
    pub(super) fn finish_topology_settle(&mut self) {
        self.host.handle().stop_timer(TOPOLOGY_SETTLE_TIMER);
        self.topology_settling = false;
        hold_appbar_reasserts(false);
        self.reconcile_topology();
    }
}

// #############
// # Reconcile #
// #############

impl AppState {
    /// Put every bar right against a fresh enumeration: drop the bars whose
    /// monitor is gone, re-assert the survivors, then build the bars a monitor
    /// gained. Dropping first frees the space the survivors' query then sees.
    /// The hub hides first: its anchor bar may be one that goes. An enumeration
    /// that fails or reports no monitor keeps every bar: sleeping displays and a
    /// Remote Desktop switch can report nothing for a moment.
    fn reconcile_topology(&mut self) {
        self.reconcile_owed = false;
        self.hide_hub();
        let monitors = match enumerate_monitors() {
            Ok(monitors) if !monitors.is_empty() => monitors,
            Ok(_) => {
                eprintln!("hexway: no monitor reported after a display change; keeping every bar");
                return;
            }
            Err(error) => {
                eprintln!(
                    "hexway: monitor enumeration after a display change failed: {error}; \
                     keeping every bar"
                );
                return;
            }
        };

        let plan = {
            let existing: Vec<ExistingBar> = self
                .bars
                .iter()
                .map(|bar_instance| ExistingBar {
                    monitor_device_name: &bar_instance.monitor_device_name,
                    edge: bar_instance.edge,
                })
                .collect();
            plan_bars(
                &existing,
                &monitors,
                &self.config.docking,
                self.default_bar_monitor.as_deref(),
            )
        };

        let mut survivors = Vec::with_capacity(self.bars.len());
        for (bar_instance, fate) in std::mem::take(&mut self.bars)
            .into_iter()
            .zip(plan.existing)
        {
            match fate {
                BarFate::Keep { monitor_index } => survivors.push((bar_instance, monitor_index)),
                // Dropping releases the reservation, then destroys the window.
                BarFate::Remove => drop(bar_instance),
            }
        }
        for (bar_instance, monitor_index) in &mut survivors {
            // The window's own DPI, not the monitor's: when the window's
            // `WM_DPICHANGED` arrives later, its resize must still see a DPI
            // change, or it only resizes the surface and leaves the bar off its
            // reservation.
            let dpi = bar_instance.handle.dpi();
            if let Err(error) = bar_instance.reassert_at(monitors[*monitor_index].bounds, dpi) {
                self.note_render_failure("surface resize after a display change failed", &error);
            }
        }
        self.bars = survivors
            .into_iter()
            .map(|(bar_instance, _)| bar_instance)
            .collect();

        for (monitor_index, edge) in plan.add {
            // A lost device cannot back a new bar: the reconcile the recovery
            // runs builds it once the device is back.
            if self.render_device_lost {
                self.reconcile_owed = true;
                continue;
            }
            self.add_bar(&monitors[monitor_index], edge);
        }
        for bar_instance in &self.bars {
            bar_instance.handle.invalidate_all();
        }
    }

    /// Run the reconcile a lost device put off, once the device is back. A
    /// display change still settling pays it with its own reconcile instead.
    pub(super) fn pay_owed_reconcile(&mut self) {
        if owed_reconcile_due(self.reconcile_owed, self.topology_settling) {
            self.reconcile_topology();
        }
    }

    /// Build and show a bar a monitor gained. A failure is reported and skipped:
    /// the other bars stay up. A render failure goes to the device-lost check,
    /// and the bar is owed to the reconcile that follows a recovery.
    fn add_bar(&mut self, monitor: &Monitor, edge: DockEdge) {
        let built = BarInstance::new(
            &self.render_device,
            monitor,
            edge,
            self.config.bar.thickness_logical_pixels,
        );
        match built {
            Ok(bar_instance) => {
                bar_instance.window.show();
                self.bars.push(bar_instance);
            }
            Err(error) if is_render_failure(&error) => {
                self.reconcile_owed = true;
                self.note_render_failure("bar surface creation failed", &error);
            }
            Err(error) => eprintln!(
                "hexway: bar for {} could not be built: {error}",
                monitor.device_name
            ),
        }
    }
}

// ##################
// # Owed reconcile #
// ##################

/// Whether a failed bar build failed in rendering, which a device recovery can
/// put right.
fn is_render_failure(error: &Error) -> bool {
    matches!(error, Error::Render(_))
}

/// Whether a recovered device should run the reconcile it owes now: one is owed,
/// and no display change is settling toward its own.
fn owed_reconcile_due(reconcile_owed: bool, topology_settling: bool) -> bool {
    reconcile_owed && !topology_settling
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{is_render_failure, owed_reconcile_due};
    use crate::error::Error;

    #[test]
    fn a_render_error_is_a_render_failure_and_a_platform_error_is_not() {
        let render = Error::Render(crate::render::Error::SurfaceCreationFailed(0));
        let platform = Error::Platform(crate::platform::Error::AppbarRegistrationFailed);
        assert!(is_render_failure(&render));
        assert!(!is_render_failure(&platform));
    }

    #[test]
    fn an_owed_reconcile_runs_unless_the_displays_are_settling() {
        assert!(owed_reconcile_due(true, false));
        assert!(!owed_reconcile_due(true, true));
        assert!(!owed_reconcile_due(false, false));
    }
}
