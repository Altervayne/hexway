//! `AppState`: owns the enumerated monitors, the configuration, and the bars. It
//! builds bars through the N-monitor code paths — M0 enables only the primary
//! monitor's bottom bar, but nothing here assumes one monitor or a fixed edge.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use super::workers::{Worker, WorkerSupervisor};
use crate::config::{DockEdge, DockingConfiguration, MonitorDockingPreference};
use crate::error::Error;
use crate::platform::{
    AppbarReservation, CpuLoadSampler, Monitor, MouseButton, MouseEvent, NetworkThroughputSampler,
    PhysicalSize, ScreenRectangle, TimerId, WakeupPostError, Window, WindowEventHandler,
    WindowHandle, WorkerMessage, WorkerPoster, create_bar_window, launch_application,
    reserve_appbar_space, sample_system_memory_load,
};
use crate::render::{DpiScale, RenderDevice, TextCore, WindowSurface};
use crate::ui::{Bar, PointerEvent, WidgetAction};

/// The bar's cross-axis thickness in logical pixels (DIPs). Converted to physical
/// pixels per monitor via the DPI scale, so it holds its apparent size at any
/// display scale.
const BAR_THICKNESS_LOGICAL_PIXELS: f32 = 48.0;

/// The clock's repeating timer and its one-second period.
const CLOCK_TIMER: TimerId = TimerId(1);
const CLOCK_TICK: Duration = Duration::from_secs(1);

/// How often the system-metrics worker samples and posts — about once a second,
/// in time with the clock so every readout refreshes at the same visible cadence.
const SYSTEM_METRICS_SAMPLE_INTERVAL: Duration = Duration::from_secs(1);

// ###############
// # Metric kind #
// ###############

/// The kind of metric a worker message carries. On the wire `WorkerMessage.code`
/// is a raw `u32`; naming the kinds here keeps the routing match reading in
/// intent rather than magic numbers, and pins one code per kind for both the
/// posting worker and the receiving handler.
#[derive(Clone, Copy)]
enum MetricKind {
    Cpu,
    MemoryLoad,
    Network,
}

impl MetricKind {
    // Wire codes are assigned explicitly (never derived from enum order) so a
    // value stays stable as kinds are added or reordered — the posting worker and
    // the receiving handler must agree on them regardless of declaration order.
    const MEMORY_LOAD_CODE: u32 = 1;
    const CPU_CODE: u32 = 2;
    const NETWORK_CODE: u32 = 3;

    /// The wire code a worker stamps on a message of this kind.
    fn code(self) -> u32 {
        match self {
            MetricKind::Cpu => Self::CPU_CODE,
            MetricKind::MemoryLoad => Self::MEMORY_LOAD_CODE,
            MetricKind::Network => Self::NETWORK_CODE,
        }
    }

    /// Resolve a raw wire code back to a metric kind, or `None` for an
    /// unrecognized code the handler should ignore.
    fn from_code(code: u32) -> Option<MetricKind> {
        match code {
            Self::CPU_CODE => Some(MetricKind::Cpu),
            Self::MEMORY_LOAD_CODE => Some(MetricKind::MemoryLoad),
            Self::NETWORK_CODE => Some(MetricKind::Network),
            _ => None,
        }
    }

    /// A short human name for diagnostics, so a lost post names its metric.
    fn name(self) -> &'static str {
        match self {
            MetricKind::Cpu => "cpu",
            MetricKind::MemoryLoad => "memory-load",
            MetricKind::Network => "network",
        }
    }
}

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
    render_device: RenderDevice,
    /// The background workers, declared before `bars` on purpose: fields drop in
    /// declaration order, so every worker is stopped and joined before any bar
    /// window is destroyed. A worker never touches a bar, but this makes the
    /// otherwise-harmless shutdown race — a final sample posted to an
    /// already-destroyed window — impossible rather than merely survivable.
    workers: WorkerSupervisor,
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

    /// Spawn the background workers and hand each to the supervisor. Call after
    /// the windows exist and are shown, so the worker has a live target to wake.
    pub fn spawn_workers(&mut self) -> Result<(), Error> {
        // The system metrics are machine-global, so any live UI-thread window
        // serves as the wakeup target: each message fans out to every bar in
        // `on_worker_message`, not only the one posted to. Post to the first bar
        // (the primary, and the only one today); with no bar there is nothing to
        // update.
        let Some(bar_instance) = self.bars.first() else {
            return Ok(());
        };
        let poster: WorkerPoster = bar_instance.handle.worker_poster();

        // Baseline the stateful samplers here on the UI thread, before they move
        // into the worker. CPU and network are deltas between successive readings,
        // so the first sample the worker takes is measured against this baseline;
        // memory is stateless and needs none. Each holds only integers/an
        // `Instant`, so it crosses to the worker thread cleanly.
        let mut cpu_sampler = CpuLoadSampler::new();
        let mut network_sampler = NetworkThroughputSampler::new();

        let sample_and_post = move || {
            // The worker body stays windows-rs-free: it samples through the safe
            // platform accessors and wakes the UI thread through the poster only.
            // One tick posts all three metrics, each as its own message under its
            // code; a lost post is logged and the others still go out.
            post_metric(
                &poster,
                MetricKind::MemoryLoad,
                sample_system_memory_load() as usize,
            );
            post_metric(&poster, MetricKind::Cpu, cpu_sampler.sample() as usize);
            // The network rate is a `u64`; the message payload is a `usize`, so
            // this narrows on a 32-bit target. Hexway builds 64-bit only, where
            // `usize` is 64 bits and the value passes through intact — the receiver
            // widens it back with `payload as u64`.
            post_metric(
                &poster,
                MetricKind::Network,
                network_sampler.sample() as usize,
            );
        };

        let worker = Worker::spawn(
            "system-metrics",
            SYSTEM_METRICS_SAMPLE_INTERVAL,
            sample_and_post,
        )
        .map_err(super::Error::from)?;
        self.workers.add(worker);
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
        // Take the text-core borrow first, then locate the bar by direct field
        // access. These are disjoint field borrows of `self`; routing both
        // through a single `&mut self` accessor would not compile.
        let text_core = self.render_device.text_core();
        let Some(bar_instance) = self.bars.iter_mut().find(|bar| bar.handle == window) else {
            return;
        };
        if let Err(error) = bar_instance.draw(text_core) {
            // Minimal diagnostics until a logging path exists (see OVERVIEW).
            eprintln!("hexway: frame draw failed: {error}");
        }
    }

    fn on_timer(&mut self, window: WindowHandle, _timer: TimerId) {
        // The clock tick: invalidate so the bar repaints with the new time.
        window.invalidate_all();
    }

    fn on_worker_message(&mut self, _window: WindowHandle, message: WorkerMessage) {
        // Route by the metric kind the code names; an unrecognized code is a
        // message for a metric this build does not handle, and is dropped. The
        // posting window is advisory — a system-global metric fans out to every
        // bar, so it is not the logical consumer.
        let Some(metric_kind) = MetricKind::from_code(message.code) else {
            return;
        };
        // Fan out to every bar that shows the metric (one today, written for N):
        // decode the payload into the metric's typed setter, then repaint each bar
        // so the new value appears next frame. The setters take raw scalars, so
        // `ui`'s metric-sample type stays out of `app`.
        for bar_instance in &self.bars {
            match metric_kind {
                MetricKind::Cpu => bar_instance.bar.set_cpu_load(message.payload as u8),
                MetricKind::MemoryLoad => bar_instance.bar.set_memory_load(message.payload as u8),
                MetricKind::Network => {
                    bar_instance.bar.set_network_rate(message.payload as u64)
                }
            }
            bar_instance.handle.invalidate_all();
        }
    }

    fn on_mouse_input(&mut self, window: WindowHandle, event: MouseEvent) {
        let Some(bar_instance) = self.bar_for(window) else {
            return;
        };

        // Convert the physical client point to bar-local DIPs with the surface's
        // stored DPI (not a fresh query), so the hit-test space matches the drawn
        // frame across any brief DPI-change/repaint gap. `Exited` carries no point.
        let pointer_event = match event {
            MouseEvent::Moved { position } => PointerEvent::Moved {
                position: bar_instance.surface.to_bar_local(position),
            },
            MouseEvent::Exited => PointerEvent::Exited,
            MouseEvent::Pressed {
                button: MouseButton::Left,
                position,
            } => PointerEvent::Pressed {
                position: bar_instance.surface.to_bar_local(position),
            },
            MouseEvent::Released {
                button: MouseButton::Left,
                position,
            } => PointerEvent::Released {
                position: bar_instance.surface.to_bar_local(position),
            },
        };

        let outcome = bar_instance.bar.on_mouse(pointer_event);

        // Repaint only on a visual transition, keeping idle input churn-free.
        if outcome.needs_redraw {
            window.invalidate_all();
        }

        // A completed click hands its intent to the platform launch. A failure is
        // logged and the bar keeps running — never a panic.
        if let WidgetAction::LaunchApplication { target } = outcome.action {
            if let Err(error) = launch_application(target) {
                eprintln!("hexway: application launch failed: {error}");
            }
        }
    }

    fn on_resize(&mut self, window: WindowHandle, physical_size: PhysicalSize, dpi: u32) {
        let Some(bar_instance) = self.bar_for(window) else {
            return;
        };

        let resized = if bar_instance.dpi != dpi {
            // DPI changed: rescale the thickness from the logical constant and
            // re-assert the reserved appbar space, then recreate the surface to
            // the granted size. `reassert`'s `SetWindowPos` fires a nested
            // `WM_SIZE` that the re-entrancy guard drops, so we size the surface
            // from the rectangle it returns instead.
            let scale = DpiScale::from_dots_per_inch(dpi);
            let thickness = scale.logical_to_physical(BAR_THICKNESS_LOGICAL_PIXELS);
            let placement = docked_placement(bar_instance.monitor_bounds, bar_instance.edge, thickness);
            let reserved = bar_instance
                .appbar_reservation
                .reassert(bar_instance.edge, placement);
            bar_instance.dpi = dpi;
            let reserved_size = PhysicalSize {
                width: reserved.width() as u32,
                height: reserved.height() as u32,
            };
            bar_instance.surface.resize(reserved_size, dpi)
        } else {
            bar_instance.surface.resize(physical_size, dpi)
        };

        if let Err(error) = resized {
            eprintln!("hexway: surface resize failed: {error}");
        }
        // Repaint the freshly sized surface (posts WM_PAINT; no nested dispatch).
        window.invalidate_all();
    }
}

// ################
// # Bar instance #
// ################

/// One monitor's bar and everything that backs it. Field order is its drop
/// order: the appbar reservation and surface release before the window is
/// destroyed. `edge`/`monitor_bounds`/`dpi` are retained so a DPI change can
/// re-derive the placement and detect the scale change.
struct BarInstance {
    handle: WindowHandle,
    appbar_reservation: AppbarReservation,
    surface: WindowSurface,
    bar: Bar,
    window: Window,
    edge: DockEdge,
    monitor_bounds: ScreenRectangle,
    dpi: u32,
}

impl BarInstance {
    fn new(
        render_device: &RenderDevice,
        monitor: &Monitor,
        edge: DockEdge,
    ) -> Result<BarInstance, Error> {
        let dpi = monitor.dpi;
        let scale = DpiScale::from_dots_per_inch(dpi);
        let thickness = scale.logical_to_physical(BAR_THICKNESS_LOGICAL_PIXELS);
        let placement = docked_placement(monitor.bounds, edge, thickness);

        let window = create_bar_window(placement)?;
        let appbar_reservation = reserve_appbar_space(&window, edge, placement)?;
        let physical_size = PhysicalSize {
            width: placement.width() as u32,
            height: placement.height() as u32,
        };
        let surface = render_device.create_window_surface(window.handle(), physical_size, dpi)?;
        let handle = window.handle();

        Ok(BarInstance {
            handle,
            appbar_reservation,
            surface,
            bar: Bar::new(edge),
            window,
            edge,
            monitor_bounds: monitor.bounds,
            dpi,
        })
    }

    fn draw(&mut self, text_core: &TextCore) -> Result<(), Error> {
        let measure_context = text_core.measure_context();
        let bar = &mut self.bar;
        self.surface
            .draw(text_core, |context| bar.draw(context, &measure_context))?;
        Ok(())
    }
}

// ###########
// # Helpers #
// ###########

/// Post one metric sample to the UI thread under its wire code, logging a lost
/// post rather than failing. A dropped sample is harmless — the window is gone at
/// shutdown, or its queue is momentarily full — and never fatal, so the worker
/// logs it and carries on to the next metric and the next tick.
fn post_metric(poster: &WorkerPoster, kind: MetricKind, payload: usize) {
    let message = WorkerMessage {
        code: kind.code(),
        payload,
    };
    let post_result: Result<(), WakeupPostError> = poster.post(message);
    if let Err(post_error) = post_result {
        eprintln!("hexway: {} sample post failed: {post_error}", kind.name());
    }
}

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
/// physical thickness.
fn docked_placement(bounds: ScreenRectangle, edge: DockEdge, thickness: i32) -> ScreenRectangle {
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
