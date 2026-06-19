//! `AppState`: owns the enumerated monitors, the configuration, and the bars. It
//! builds bars through the N-monitor code paths — M0 enables only the primary
//! monitor's bottom bar, but nothing here assumes one monitor or a fixed edge.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use crate::config::{DockEdge, DockingConfiguration, MonitorDockingPreference};
use crate::error::Error;
use crate::platform::{
    AppbarReservation, Monitor, ScreenRectangle, TimerId, Window, WindowEventHandler, WindowHandle,
    WorkerMessage, create_bar_window, reserve_appbar_space,
};
use crate::render::{RenderDevice, WindowSurface};
use crate::ui::Bar;

/// The bar's fixed thickness, in physical pixels. A placeholder constant for M0;
/// DPI-aware sizing and per-monitor configuration arrive in later phases.
const BAR_THICKNESS_PHYSICAL_PIXELS: i32 = 48;

/// The clock's repeating timer and its one-second period.
const CLOCK_TIMER: TimerId = TimerId(1);
const CLOCK_TICK: Duration = Duration::from_secs(1);

// #############
// # App state #
// #############

/// Owns the application's monitors, configuration, and bars, and is the single
/// `WindowEventHandler` that routes events to the right bar by window handle.
pub struct AppState {
    #[expect(
        dead_code,
        reason = "AppState owns the monitor model per the M0 design; read by \
                  reconfiguration and per-monitor lookup in later phases"
    )]
    monitors: Vec<Monitor>,
    #[expect(
        dead_code,
        reason = "AppState owns the docking config per the M0 design; it becomes \
                  user-editable and re-applied in M5"
    )]
    docking_configuration: DockingConfiguration,
    #[expect(
        dead_code,
        reason = "owns the shared GPU device; kept alive for the surfaces and \
                  for bars added in later phases"
    )]
    render_device: RenderDevice,
    bars: Vec<BarInstance>,
}

impl AppState {
    /// Build the application state and its bars. Constructs one bar per monitor
    /// whose docking preference is enabled — M0 enables only the primary.
    pub fn new(monitors: Vec<Monitor>) -> Result<AppState, Error> {
        if monitors.is_empty() {
            return Err(crate::platform::Error::NoMonitorsAvailable.into());
        }

        let docking_configuration = default_docking_configuration(&monitors);
        let render_device = RenderDevice::new()?;

        let mut bars = Vec::new();
        for monitor in &monitors {
            let Some(preference) = docking_configuration.preference_for(&monitor.device_name) else {
                continue;
            };
            if !preference.enabled {
                continue;
            }
            bars.push(BarInstance::new(&render_device, monitor, preference.edge)?);
        }

        Ok(AppState {
            monitors,
            docking_configuration,
            render_device,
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

impl WindowEventHandler for AppState {
    fn on_redraw(&mut self, window: WindowHandle) {
        if let Some(bar_instance) = self.bar_for(window) {
            if let Err(error) = bar_instance.draw() {
                // Minimal diagnostics until a logging path exists (see OVERVIEW).
                eprintln!("hexway: frame draw failed: {error}");
            }
        }
    }

    fn on_timer(&mut self, window: WindowHandle, _timer: TimerId) {
        // The clock tick: invalidate so the bar repaints with the new time.
        window.invalidate_all();
    }

    fn on_worker_message(&mut self, _window: WindowHandle, _message: WorkerMessage) {}
}

// ################
// # Bar instance #
// ################

/// One monitor's bar and everything that backs it. Field order is its drop
/// order: the appbar reservation and surface release before the window is
/// destroyed.
struct BarInstance {
    handle: WindowHandle,
    #[expect(
        dead_code,
        reason = "held to release the reserved appbar space on drop (RAII)"
    )]
    appbar_reservation: AppbarReservation,
    surface: WindowSurface,
    bar: Bar,
    window: Window,
}

impl BarInstance {
    fn new(
        render_device: &RenderDevice,
        monitor: &Monitor,
        edge: DockEdge,
    ) -> Result<BarInstance, Error> {
        let placement = docked_placement(monitor, edge, BAR_THICKNESS_PHYSICAL_PIXELS);
        let window = create_bar_window(placement)?;
        let appbar_reservation = reserve_appbar_space(&window, edge, placement)?;
        let surface = render_device.create_window_surface(
            window.handle(),
            (placement.right - placement.left) as u32,
            (placement.bottom - placement.top) as u32,
        )?;
        let handle = window.handle();

        Ok(BarInstance {
            handle,
            appbar_reservation,
            surface,
            bar: Bar::new(),
            window,
        })
    }

    fn draw(&self) -> Result<(), Error> {
        self.surface.draw(|context| self.bar.draw(context))?;
        Ok(())
    }
}

// ###########
// # Helpers #
// ###########

/// The default docking configuration: a bottom bar enabled on the primary
/// monitor only. Built for every monitor so the model stays N-monitor-ready.
fn default_docking_configuration(monitors: &[Monitor]) -> DockingConfiguration {
    let mut configuration = DockingConfiguration::new();
    for monitor in monitors {
        configuration.set_preference(MonitorDockingPreference::new(
            monitor.device_name.clone(),
            DockEdge::DEFAULT,
            monitor.is_primary,
        ));
    }
    configuration
}

/// Compute the docked bar rectangle from a monitor's bounds, the edge, and the
/// thickness.
fn docked_placement(monitor: &Monitor, edge: DockEdge, thickness: i32) -> ScreenRectangle {
    let bounds = monitor.bounds;
    match edge {
        DockEdge::Top => ScreenRectangle {
            left: bounds.left,
            top: bounds.top,
            right: bounds.right,
            bottom: bounds.top + thickness,
        },
        DockEdge::Bottom => ScreenRectangle {
            left: bounds.left,
            top: bounds.bottom - thickness,
            right: bounds.right,
            bottom: bounds.bottom,
        },
        DockEdge::Left => ScreenRectangle {
            left: bounds.left,
            top: bounds.top,
            right: bounds.left + thickness,
            bottom: bounds.bottom,
        },
        DockEdge::Right => ScreenRectangle {
            left: bounds.right - thickness,
            top: bounds.top,
            right: bounds.right,
            bottom: bounds.bottom,
        },
    }
}
