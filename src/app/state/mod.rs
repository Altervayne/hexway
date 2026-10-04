//! `AppState`: owns the configuration, render device, workers, bars, and hub. It
//! builds bars through the N-monitor code paths — M0 enables only the primary
//! monitor's bottom bar, but nothing here assumes one monitor or a fixed edge.

// -- Std Imports --
use std::time::Duration;

// Submodules.
mod actions;
mod bar_instance;
mod event_handler;
mod hub_instance;
mod hub_lifecycle;
mod metrics;
mod placement;
mod pointer_input;

// -- Crate Imports --
use super::workers::WorkerSupervisor;
use crate::config::AppConfig;
use crate::error::Error;
use crate::platform::{Monitor, TimerId, WindowHandle};
use crate::render::RenderDevice;
use bar_instance::BarInstance;
use hub_instance::HubInstance;

/// The clock's repeating timer and its one-second period.
const CLOCK_TIMER: TimerId = TimerId(1);
const CLOCK_TICK: Duration = Duration::from_secs(1);

// #############
// # App state #
// #############

/// Owns the application's configuration, render device, workers, bars, and hub,
/// and is the single `WindowEventHandler` that routes events to the right bar or
/// the hub by window handle.
pub struct AppState {
    /// The loaded configuration, retained past construction because a background
    /// worker is spawned after the windows exist and needs the sample interval
    /// then, and the hub refills its item list from the launcher entries on each
    /// open.
    config: AppConfig,
    render_device: RenderDevice,
    /// The command hub: a single create-once popup, hidden until the Start button
    /// opens it. It shares the one `RenderDevice`, so it is one more surface, not a
    /// second device.
    hub: HubInstance,
    /// The background workers, declared before `bars` on purpose: fields drop in
    /// declaration order, so every worker is stopped and joined before any bar
    /// window is destroyed. A worker never touches a bar, but this makes the
    /// otherwise-harmless shutdown race — a final sample posted to an
    /// already-destroyed window — impossible rather than merely survivable.
    workers: WorkerSupervisor,
    bars: Vec<BarInstance>,
}

impl AppState {
    /// Build the application state and its bars from the loaded config. For each
    /// monitor, the config's docking preference is merged against the derived
    /// default (a monitor the file does not mention gets a bottom-edge bar,
    /// enabled iff it is primary — the pre-config behaviour), and a bar is built
    /// for every preference left enabled.
    pub fn new(monitors: Vec<Monitor>, config: AppConfig) -> Result<AppState, Error> {
        if monitors.is_empty() {
            return Err(crate::platform::Error::NoMonitorsAvailable.into());
        }

        let render_device = RenderDevice::new()?;

        let mut bars = Vec::new();
        for monitor in &monitors {
            let preference = config
                .docking
                .preference_or_default(&monitor.device_name, monitor.is_primary);
            if !preference.enabled {
                continue;
            }
            bars.push(BarInstance::new(
                &render_device,
                monitor,
                preference.edge,
                config.bar.thickness_logical_pixels,
            )?);
        }

        let hub = HubInstance::new(&render_device, &monitors, &config)?;

        Ok(AppState {
            config,
            render_device,
            hub,
            workers: WorkerSupervisor::new(),
            bars,
        })
    }

    /// Show every bar and start its clock timer. Call before the message loop.
    pub fn start(&self) -> Result<(), Error> {
        for bar_instance in &self.bars {
            bar_instance.window.show();
            bar_instance
                .handle
                .start_interval_timer(CLOCK_TIMER, CLOCK_TICK)?;
        }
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
