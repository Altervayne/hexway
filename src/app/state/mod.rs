//! `AppState`: owns the live settings, render device, Start, workers, bars, and
//! the hidden host window. It builds a bar on every screen the settings give one;
//! nothing here assumes one monitor or a fixed edge.

// Submodules.
mod actions;
mod apps_list;
mod bar_instance;
mod bar_plan;
#[cfg(test)]
mod bar_plan_tests;
mod bar_spec;
mod chip_place;
mod close_routing;
mod command_content;
mod drag_window;
mod event_handler;
mod imagery;
mod imagery_work;
mod launch_serve;
mod launches;
#[cfg(test)]
mod line_guard;
mod live_settings;
mod metrics;
mod pictures;
mod placement;
mod pointer_input;
mod reconcile;
mod render_recovery;
mod routine_plan;
mod routine_run;
mod run_asks;
#[cfg(test)]
mod run_asks_tests;
mod run_chip;
mod runs;
mod settings_outcomes;
mod settings_sources;
mod shell_restart;
mod start_actions;
#[cfg(test)]
mod start_actions_tests;
mod start_close;
mod start_edits;
mod start_frame;
mod start_hotkey;
mod start_input;
mod start_instance;
mod start_lifecycle;
mod start_runs;
mod timers;
mod topology;
mod unmatched_monitors;
mod watch_restart;

// -- Std Imports --
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

// -- Crate Imports --
use super::workers::WorkerSupervisor;
use crate::config::{History, SystemIdSource};
use crate::error::Error;
use crate::platform::{
    HotkeyRegistration, Monitor, ShellChangeRegistration, Window, WindowHandle, create_host_window,
};
use crate::render::{MotionScale, RenderDevice};
use apps_list::InstalledApps;
use bar_instance::BarInstance;
use bar_plan::plan_bars;
use bar_spec::BarSpec;
use drag_window::DragWindow;
use imagery::IconState;
use live_settings::LiveSettings;
use runs::Runs;
use start_instance::StartInstance;
use timers::{CLOCK_TICK, CLOCK_TIMER};
use unmatched_monitors::unmatched_monitor_report;

// Re-exported for `main` to load the settings into.
pub(super) use apps_list::AppsWorker;
pub(super) use imagery::ImageryWorker;
pub(super) use launch_serve::Launcher;
pub use live_settings::StartupSettings;

// #############
// # App state #
// #############

/// Owns the application's live settings, render device, Start, workers, bars,
/// and host window, and is the single `WindowEventHandler` that routes events to the
/// right bar, Start, or the host by window handle. Field order is drop order.
pub struct AppState {
    /// Both settings files, what they resolve to, and the palette drawn from
    /// it. Kept for the run: a change on disk or in the app re-resolves it, the
    /// workers read the sample interval from it, and Start refills its content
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
    /// Whether Windows animates, and the caret's blink: read at startup and
    /// when Windows says they changed.
    motion_scale: MotionScale,
    caret_blink: Option<Duration>,
    /// Text read from the clipboard outside a handler, waiting for Start.
    pasted_text: Rc<RefCell<Option<String>>>,
    /// The last hotkey failure said, so it is said once.
    hotkey_failure: Option<String>,
    /// Start's own undo history, apart from the settings history, and where
    /// new record ids come from.
    start_history: History,
    record_ids: SystemIdSource,
    /// The installed apps, and the icons asked for and kept.
    apps: InstalledApps,
    icons: IconState,
    icons_prefetched: bool,
    render_device: RenderDevice,
    /// Start: a create-once popup and its shadow window, hidden until the Start
    /// button or the hotkey opens it. Its surfaces share the one `RenderDevice`.
    start: StartInstance,
    /// The click-through window a dragged tile rides in, above Start.
    drag_window: DragWindow,
    /// Quick commands and routines: the runner and its chip, trust, history.
    runs: Runs,
    /// The background workers, declared before `bars` and `host` on purpose:
    /// fields drop in declaration order, so every worker is stopped and joined
    /// before a bar or the host is destroyed. A worker posts only to the host, and
    /// this makes the otherwise-harmless shutdown race (a final sample posted to
    /// an already-destroyed window) impossible rather than merely survivable.
    workers: WorkerSupervisor,
    /// The Start hotkey, registered on the host: released before the host goes.
    hotkey: Option<HotkeyRegistration>,
    /// The shell's change reports for the app shortcuts, on the host.
    shell_change: Option<ShellChangeRegistration>,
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

        let user_name = std::env::var("USERNAME").unwrap_or_default();
        let start = StartInstance::new(&render_device, &monitors, user_name)?;
        let drag_window = DragWindow::new(&render_device, &monitors)?;
        let runs = Runs::new(&render_device, &monitors)?;

        Ok(AppState {
            settings,
            default_bar_monitor,
            topology_settling: false,
            reconcile_owed: false,
            render_device_lost: false,
            motion_scale: MotionScale::Full,
            caret_blink: None,
            pasted_text: Rc::new(RefCell::new(None)),
            hotkey_failure: None,
            start_history: History::new(),
            record_ids: SystemIdSource::new(),
            apps: InstalledApps::default(),
            icons: IconState::default(),
            icons_prefetched: false,
            render_device,
            start,
            drag_window,
            runs,
            workers: WorkerSupervisor::new(),
            hotkey: None,
            shell_change: None,
            bars,
            host,
        })
    }

    /// Draw every bar, each showing with its first frame, start the clock on the
    /// host, read the motion settings, and register the Start hotkey. Call
    /// before the message loop.
    pub fn start(&mut self) -> Result<(), Error> {
        for index in 0..self.bars.len() {
            self.draw_bar_now(index);
        }
        self.host
            .handle()
            .start_interval_timer(CLOCK_TIMER, CLOCK_TICK)?;
        self.read_motion_settings();
        self.sync_start_hotkey();
        self.shell_change = ShellChangeRegistration::register(self.host.handle());
        if self.shell_change.is_none() {
            eprintln!("hexway: installs and removals reach All apps when Start next opens");
        }
        Ok(())
    }

    fn bar_for(&mut self, window: WindowHandle) -> Option<&mut BarInstance> {
        self.bars
            .iter_mut()
            .find(|bar_instance| bar_instance.handle == window)
    }
}
