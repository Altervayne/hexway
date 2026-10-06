//! `AppState`: owns the live settings, render device, workers, bars, hub, and the
//! hidden host window. It builds a bar on every screen the settings give one;
//! nothing here assumes one monitor or a fixed edge.

// Submodules.
mod actions;
mod bar_instance;
mod bar_plan;
#[cfg(test)]
mod bar_plan_tests;
mod bar_spec;
mod close_routing;
mod event_handler;
mod hub_instance;
#[cfg(test)]
mod hub_items_tests;
mod hub_lifecycle;
mod live_settings;
mod metrics;
mod placement;
mod pointer_input;
mod reconcile;
mod render_recovery;
mod settings_sources;
mod shell_restart;
mod timers;
mod topology;
mod unmatched_monitors;
mod watch_restart;

// -- Crate Imports --
use super::workers::WorkerSupervisor;
use crate::error::Error;
use crate::platform::{Monitor, Window, WindowHandle, create_host_window};
use crate::render::RenderDevice;
use bar_instance::BarInstance;
use bar_plan::plan_bars;
use bar_spec::BarSpec;
use hub_instance::HubInstance;
use live_settings::LiveSettings;
use timers::{CLOCK_TICK, CLOCK_TIMER};
use unmatched_monitors::unmatched_monitor_report;

// Re-exported for `main` to load the settings into.
pub use live_settings::StartupSettings;

// #############
// # App state #
// #############

/// Owns the application's live settings, render device, workers, bars, hub, and
/// host window, and is the single `WindowEventHandler` that routes events to the
/// right bar, the hub, or the host by window handle. Field order is drop order.
pub struct AppState {
    /// Both settings files, what they resolve to, and the palette drawn from
    /// it. Kept for the run: a change on disk or in the app re-resolves it, the
    /// workers read the sample interval from it, and the hub refills its items
    /// from it on each open.
    settings: LiveSettings,
    /// The device name of the monitor that was primary at startup: the one a
    /// screen with no monitor section gets its bar on. Fixed for the run, so the
    /// default bar does not follow a primary change.
    default_bar_monitor: Option<String>,
    /// True from a display change until the displays have been still for the
    /// settle delay. Bars do not re-assert from their stored bounds meanwhile.
    topology_settling: bool,
    /// True when a reconcile could not build a bar because the render device was
    /// lost. The reconcile that follows a recovery builds it.
    reconcile_owed: bool,
    /// True from a failure that found the render device lost until a rebuilt
    /// device replaces it. Nothing draws meanwhile.
    render_device_lost: bool,
    render_device: RenderDevice,
    /// The command hub: a single create-once popup, hidden until the Start button
    /// opens it. It shares the one `RenderDevice`, so it is one more surface, not a
    /// second device.
    hub: HubInstance,
    /// The background workers, declared before `bars` and `host` on purpose:
    /// fields drop in declaration order, so every worker is stopped and joined
    /// before a bar or the host is destroyed. A worker posts only to the host, and
    /// this makes the otherwise-harmless shutdown race (a final sample posted to
    /// an already-destroyed window) impossible rather than merely survivable.
    workers: WorkerSupervisor,
    bars: Vec<BarInstance>,
    /// The never-shown host window: the workers' wakeup target and the owner of
    /// the app-wide timers. Created first and declared last, so it outlives every
    /// worker's final post and every bar's appbar release.
    host: Window,
}

impl AppState {
    /// Build the application state and its bars from the loaded settings, each
    /// bar hidden until `start` draws it. A monitor section naming no connected
    /// monitor is reported with the connected device names.
    pub fn new(monitors: Vec<Monitor>, startup: StartupSettings) -> Result<AppState, Error> {
        if monitors.is_empty() {
            return Err(crate::platform::Error::NoMonitorsAvailable.into());
        }

        let host = create_host_window()?;
        let render_device = RenderDevice::new()?;

        if let Some(report) = unmatched_monitor_report(&startup.config_file, &monitors) {
            eprintln!("{report}");
        }
        let default_bar_monitor = monitors
            .iter()
            .find(|monitor| monitor.is_primary)
            .map(|monitor| monitor.device_name.clone());
        let settings = LiveSettings::new(startup, &monitors, default_bar_monitor.as_deref());
        let plan = plan_bars(&[], &monitors, &settings.effective.bars);
        let mut bars = Vec::with_capacity(plan.add.len());
        for bar in &plan.add {
            bars.push(BarInstance::new(
                &render_device,
                &monitors[bar.screen_index],
                BarSpec::from_effective(bar, &settings.effective.look),
            )?);
        }

        let hub = HubInstance::new(&render_device, &monitors, &settings.effective)?;

        Ok(AppState {
            settings,
            default_bar_monitor,
            topology_settling: false,
            reconcile_owed: false,
            render_device_lost: false,
            render_device,
            hub,
            workers: WorkerSupervisor::new(),
            bars,
            host,
        })
    }

    /// Draw every bar, each showing with its first frame, and start the clock on
    /// the host. Call before the message loop.
    pub fn start(&mut self) -> Result<(), Error> {
        for index in 0..self.bars.len() {
            self.draw_bar_now(index);
        }
        self.host
            .handle()
            .start_interval_timer(CLOCK_TIMER, CLOCK_TICK)?;
        Ok(())
    }

    fn bar_for(&mut self, window: WindowHandle) -> Option<&mut BarInstance> {
        self.bars
            .iter_mut()
            .find(|bar_instance| bar_instance.handle == window)
    }
}

// ##############
// # Line guard #
// ##############

#[cfg(test)]
mod tests {
    // Each file holds one concern of `AppState`; the cap applies to every `.rs` file in this
    // directory, so a new one is covered without being listed.
    const MAXIMUM_LINES_PER_FILE: usize = 250;

    #[test]
    fn every_state_file_stays_within_the_line_cap() {
        let state_directory = concat!(env!("CARGO_MANIFEST_DIR"), "/src/app/state");
        let entries = std::fs::read_dir(state_directory).expect("state directory is readable");
        let mut checked_file_count = 0;
        for entry in entries {
            let path = entry.expect("state directory entry is readable").path();
            if path.extension().is_none_or(|extension| extension != "rs") {
                continue;
            }
            let contents = std::fs::read_to_string(&path).expect("state file is readable");
            let file_name = path.file_name().unwrap_or_default().to_string_lossy();
            let line_count = contents.lines().count();
            assert!(
                line_count <= MAXIMUM_LINES_PER_FILE,
                "src/app/state/{file_name} has {line_count} lines, over the cap of \
                 {MAXIMUM_LINES_PER_FILE}"
            );
            checked_file_count += 1;
        }
        assert!(
            checked_file_count > 0,
            "no .rs file found in {state_directory}, so the line cap checked nothing"
        );
    }
}
