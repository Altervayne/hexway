//! `AppState`: owns the enumerated monitors, the configuration, and the bars. It
//! builds bars through the N-monitor code paths — M0 enables only the primary
//! monitor's bottom bar, but nothing here assumes one monitor or a fixed edge.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use super::workers::{Worker, WorkerSupervisor};
use crate::config::{AppConfig, DockEdge};
use crate::error::Error;
use crate::platform::{
    AppbarReservation, CpuLoadSampler, Key, KeyEvent, Monitor, MouseButton, MouseEvent,
    NetworkThroughputSampler, PhysicalSize, ScreenRectangle, TimerId, WakeupPostError, Window,
    WindowEventHandler, WindowHandle, WorkerMessage, WorkerPoster, create_bar_window,
    create_popup_window, launch_application, lock_workstation, reserve_appbar_space,
    sample_system_memory_load,
};
use crate::render::{DpiScale, LogicalRect, RenderDevice, TextCore, WindowSurface};
use crate::ui::{
    Bar, Hub, HubItem, HubKey, HubKeyEvent, HubPointerEvent, PointerEvent, QuickAction, WidgetAction,
};

// ===================
//  The command hub's fixed size in logical pixels (DIPs), converted to physical
//  pixels per monitor at open time. A comfortable palette: wide enough for
//  labels, tall enough for a useful run of rows before scrolling.
// ===================
const HUB_WIDTH_LOGICAL: f32 = 360.0;
const HUB_HEIGHT_LOGICAL: f32 = 420.0;

/// The clock's repeating timer and its one-second period.
const CLOCK_TIMER: TimerId = TimerId(1);
const CLOCK_TICK: Duration = Duration::from_secs(1);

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
            monitors,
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

        // Read the sampling cadence from the config before the samplers move into
        // the worker closure below; a `Duration` is `Copy`, so this leaves no
        // borrow of `self` outstanding across the spawn.
        let sample_interval = self.config.monitoring.sample_interval;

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

        let worker = Worker::spawn("system-metrics", sample_interval, sample_and_post)
            .map_err(super::Error::from)?;
        self.workers.add(worker);
        Ok(())
    }

    fn bar_for(&mut self, window: WindowHandle) -> Option<&mut BarInstance> {
        self.bars
            .iter_mut()
            .find(|bar_instance| bar_instance.handle == window)
    }

    /// Perform one widget/hub action. The single side-effect site: the bar's
    /// clicks (minus the hub toggle, handled at its click site) and the hub's key
    /// and click outcomes all route here. Every arm swallows and logs its failure
    /// so a bad launch never panics the UI. `OpenCommandHub` is not run here — it
    /// needs the click's anchor and owning bar, so the bar's click site opens it.
    fn dispatch_action(&self, action: WidgetAction) {
        match action {
            WidgetAction::None => {}
            WidgetAction::LaunchApplication { target } => {
                if let Err(error) = launch_application(&target) {
                    eprintln!("hexway: application launch failed: {error}");
                }
            }
            WidgetAction::RunQuickAction(QuickAction::Lock) => {
                if let Err(error) = lock_workstation() {
                    eprintln!("hexway: workstation lock failed: {error}");
                }
            }
            WidgetAction::RunQuickAction(QuickAction::OpenSettings) => {
                // The Settings app opens through the shell like any other target,
                // via its `ms-settings:` protocol — no dedicated platform call.
                if let Err(error) = launch_application("ms-settings:") {
                    eprintln!("hexway: settings launch failed: {error}");
                }
            }
            WidgetAction::RunQuickAction(QuickAction::OpenHexwayConfig) => {
                // Open Hexway's own config file in whatever the shell associates
                // with it. With no resolvable path (APPDATA unset) there is nothing
                // to open, so log and move on.
                match crate::config::default_config_path() {
                    Some(path) => {
                        if let Err(error) = launch_application(&path.to_string_lossy()) {
                            eprintln!("hexway: config open failed: {error}");
                        }
                    }
                    None => eprintln!("hexway: no config path to open (APPDATA unset)"),
                }
            }
            WidgetAction::OpenCommandHub => {
                // Reaching here would mean an OpenCommandHub arrived without the
                // click context needed to place the popup; ignore it rather than
                // open a hub anchored to nothing.
            }
        }
    }

    /// Open the hub anchored to the Start button of the bar it was clicked on. The
    /// `anchor` is that button's bar-local rectangle; without it there is nothing
    /// to place against. The popup is repositioned, resized, filled from the
    /// current config, shown activated, and given keyboard focus.
    fn open_hub(&mut self, bar_window: WindowHandle, anchor: Option<LogicalRect>) {
        let Some(anchor) = anchor else {
            return;
        };
        // Read the owning bar's geometry as plain values, so its borrow ends before
        // the hub is mutated below.
        let Some((dpi, edge, work_area)) = self
            .bars
            .iter()
            .find(|bar_instance| bar_instance.handle == bar_window)
            .map(|bar_instance| (bar_instance.dpi, bar_instance.edge, bar_instance.work_area))
        else {
            return;
        };

        let bar_screen_bounds = bar_window.screen_bounds();
        let placement = hub_placement(anchor, bar_screen_bounds, dpi, edge, work_area);
        let physical_size = PhysicalSize {
            width: placement.width() as u32,
            height: placement.height() as u32,
        };

        // Refill from the current config so an edit to the launcher list shows on
        // the next open without a restart.
        self.hub.hub.set_items(build_hub_items(&self.config));
        self.hub.handle.move_to(placement);
        if let Err(error) = self.hub.surface.resize(physical_size, dpi) {
            eprintln!("hexway: hub surface resize failed: {error}");
        }
        self.hub.dpi = dpi;
        self.hub.window.show_activated();
        self.hub.handle.take_keyboard_focus();
        self.hub.visible = true;
        // Post a paint so the freshly sized, freshly filled hub draws its content.
        self.hub.handle.invalidate_all();
    }

    /// Hide the hub without destroying it — the single dismissal path, reached from
    /// Escape, an activation loss, and a re-click's toggle.
    fn hide_hub(&mut self) {
        self.hub.window.hide();
        self.hub.visible = false;
    }

    /// Route a pointer event delivered to a bar. The Start button's hub-toggle is
    /// opened here, where the click's anchor and owning bar are in hand; every
    /// other action goes through `dispatch_action`.
    fn on_bar_mouse_input(&mut self, window: WindowHandle, event: MouseEvent) {
        // Fold the event into the bar in a tight scope, so the bar's borrow ends
        // before the hub or an action needs `self`.
        let outcome = {
            let Some(bar_instance) = self.bar_for(window) else {
                return;
            };
            // Convert the physical client point to bar-local DIPs with the surface's
            // stored DPI (not a fresh query), so the hit-test space matches the
            // drawn frame across any brief DPI-change/repaint gap. `Exited` carries
            // no point; a bar has nothing to scroll, so a wheel notch is ignored.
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
                MouseEvent::Wheel { .. } => return,
            };
            bar_instance.bar.on_mouse(pointer_event)
        };

        // Repaint only on a visual transition, keeping idle input churn-free.
        if outcome.needs_redraw {
            window.invalidate_all();
        }

        // The Start button opens the hub against its own rect; every other click
        // hands its intent to the single dispatch site.
        let anchor = outcome.anchor;
        match outcome.action {
            WidgetAction::OpenCommandHub => self.open_hub(window, anchor),
            action => self.dispatch_action(action),
        }
    }

    /// Route a pointer event delivered to the hub: hover/click select and activate
    /// rows, the wheel scrolls the list. A completed activation hides the hub
    /// before it runs, so the panel is gone before a launch pumps messages.
    fn on_hub_mouse_input(&mut self, event: MouseEvent) {
        let outcome = {
            // Convert the physical client point to hub-local DIPs the same way the
            // bar does; the wheel carries only its delta (its position is
            // screen-space and the hub scrolls the whole list).
            let pointer_event = match event {
                MouseEvent::Moved { position } => HubPointerEvent::Moved {
                    position: self.hub.surface.to_bar_local(position),
                },
                MouseEvent::Exited => HubPointerEvent::Exited,
                MouseEvent::Pressed {
                    button: MouseButton::Left,
                    position,
                } => HubPointerEvent::Pressed {
                    position: self.hub.surface.to_bar_local(position),
                },
                MouseEvent::Released {
                    button: MouseButton::Left,
                    position,
                } => HubPointerEvent::Released {
                    position: self.hub.surface.to_bar_local(position),
                },
                MouseEvent::Wheel { delta, .. } => HubPointerEvent::Wheel { delta },
            };
            self.hub.hub.on_pointer(pointer_event)
        };

        if outcome.needs_redraw {
            self.hub.handle.invalidate_all();
        }
        if outcome.action != WidgetAction::None {
            self.hide_hub();
            self.dispatch_action(outcome.action);
        }
    }
}

impl WindowEventHandler for AppState {
    fn on_redraw(&mut self, window: WindowHandle) {
        // Take the text-core borrow first, then locate the target by direct field
        // access. These are disjoint field borrows of `self`; routing both
        // through a single `&mut self` accessor would not compile.
        let text_core = self.render_device.text_core();
        if let Some(bar_instance) = self.bars.iter_mut().find(|bar| bar.handle == window) {
            if let Err(error) = bar_instance.draw(text_core) {
                // Minimal diagnostics until a logging path exists (see OVERVIEW).
                eprintln!("hexway: frame draw failed: {error}");
            }
            return;
        }
        // The hub is checked after the bars — a paint for its window draws its list.
        if window == self.hub.handle {
            if let Err(error) = self.hub.draw(text_core) {
                eprintln!("hexway: hub draw failed: {error}");
            }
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
        // A click on a bar routes to that bar; otherwise, if it is the hub, to the
        // hub. Splitting the two keeps each `self` borrow disjoint and short.
        if self.bars.iter().any(|bar_instance| bar_instance.handle == window) {
            self.on_bar_mouse_input(window, event);
        } else if window == self.hub.handle {
            self.on_hub_mouse_input(event);
        }
    }

    fn on_key_input(&mut self, window: WindowHandle, event: KeyEvent) {
        // Only the focused hub receives keys; a stray key for any other window has
        // no text target and is ignored.
        if window != self.hub.handle {
            return;
        }
        // Translate the platform key event into the hub's own ui-level vocabulary,
        // so `ui` never learns a windows-rs type. `app` is the translation seam.
        let hub_event = match event {
            KeyEvent::Character(character) => HubKeyEvent::Character(character),
            KeyEvent::Pressed(key) => HubKeyEvent::Pressed(hub_key_from(key)),
        };
        let outcome = self.hub.hub.on_key(hub_event);
        if outcome.needs_redraw {
            self.hub.handle.invalidate_all();
        }
        if outcome.dismiss {
            self.hide_hub();
            return;
        }
        if outcome.action != WidgetAction::None {
            // Hide before running the action, so the panel is gone before a
            // launch's `ShellExecuteExW` pumps messages behind it.
            self.hide_hub();
            self.dispatch_action(outcome.action);
        }
    }

    fn on_activation_changed(
        &mut self,
        window: WindowHandle,
        becoming_active: bool,
        other: Option<WindowHandle>,
    ) {
        // Only the hub auto-hides, and only when it loses activation.
        if window != self.hub.handle || becoming_active {
            return;
        }
        // The toggle race: activation-on-mouse-down reaches here before the Start
        // button's click completes on mouse-up. When the activation went to one of
        // our own bars, that pending click will toggle the hub, so hiding now would
        // fight it — suppress the auto-hide and let the click decide.
        if let Some(other_window) = other {
            if self.bars.iter().any(|bar_instance| bar_instance.handle == other_window) {
                return;
            }
        }
        self.hide_hub();
    }

    fn on_resize(&mut self, window: WindowHandle, physical_size: PhysicalSize, dpi: u32) {
        // The hub is checked after the bars: its surface simply resizes to the new
        // client size and repaints. It carries no appbar reservation, so none of
        // the bar's DPI/reserve dance applies.
        if window == self.hub.handle {
            if let Err(error) = self.hub.surface.resize(physical_size, dpi) {
                eprintln!("hexway: hub surface resize failed: {error}");
            }
            self.hub.dpi = dpi;
            window.invalidate_all();
            return;
        }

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
            let thickness = scale.logical_to_physical(bar_instance.thickness_logical);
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
/// destroyed. `edge`/`monitor_bounds`/`dpi`/`thickness_logical` are retained so a
/// DPI change can re-derive the placement and detect the scale change.
struct BarInstance {
    handle: WindowHandle,
    appbar_reservation: AppbarReservation,
    surface: WindowSurface,
    bar: Bar,
    window: Window,
    edge: DockEdge,
    monitor_bounds: ScreenRectangle,
    /// The bar's monitor work area, retained so opening the hub against this bar
    /// can clamp the popup into the usable screen without re-enumerating monitors.
    work_area: ScreenRectangle,
    dpi: u32,
    /// The bar's configured cross-axis thickness in logical pixels (DIPs), scaled
    /// to physical pixels per monitor. Held so a DPI change re-derives the
    /// placement from the same configured value the bar was built with.
    thickness_logical: f32,
}

impl BarInstance {
    fn new(
        render_device: &RenderDevice,
        monitor: &Monitor,
        edge: DockEdge,
        thickness_logical: f32,
    ) -> Result<BarInstance, Error> {
        let dpi = monitor.dpi;
        let scale = DpiScale::from_dots_per_inch(dpi);
        let thickness = scale.logical_to_physical(thickness_logical);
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
            work_area: monitor.work_area,
            dpi,
            thickness_logical,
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

// ################
// # Hub instance #
// ################

/// The command hub and everything that backs it. Field order is its drop order:
/// the surface releases before the window is destroyed, exactly as `BarInstance`
/// orders its fields. `visible` tracks whether the popup is currently shown, and
/// `dpi` is the scale of the monitor it was last placed on.
struct HubInstance {
    handle: WindowHandle,
    surface: WindowSurface,
    hub: Hub,
    visible: bool,
    dpi: u32,
    window: Window,
}

impl HubInstance {
    /// Build the hub once, hidden. It is created at the primary monitor's scale so
    /// its first surface is sensibly sized; `open_hub` repositions and resizes it
    /// per open, so the seed placement is provisional.
    fn new(
        render_device: &RenderDevice,
        monitors: &[Monitor],
        config: &AppConfig,
    ) -> Result<HubInstance, Error> {
        // Seed against the primary monitor (or the first, if none is flagged
        // primary), whichever the hub is most likely to first open on.
        let seed_monitor = monitors
            .iter()
            .find(|monitor| monitor.is_primary)
            .unwrap_or(&monitors[0]);
        let dpi = seed_monitor.dpi;
        let scale = DpiScale::from_dots_per_inch(dpi);
        let physical_size = PhysicalSize {
            width: scale.logical_to_physical(HUB_WIDTH_LOGICAL) as u32,
            height: scale.logical_to_physical(HUB_HEIGHT_LOGICAL) as u32,
        };
        let placement = ScreenRectangle {
            left: seed_monitor.work_area.left,
            top: seed_monitor.work_area.top,
            right: seed_monitor.work_area.left + physical_size.width as i32,
            bottom: seed_monitor.work_area.top + physical_size.height as i32,
        };

        let window = create_popup_window(placement)?;
        let surface = render_device.create_window_surface(window.handle(), physical_size, dpi)?;
        let handle = window.handle();

        Ok(HubInstance {
            handle,
            surface,
            hub: Hub::new(build_hub_items(config)),
            visible: false,
            dpi,
            window,
        })
    }

    fn draw(&mut self, text_core: &TextCore) -> Result<(), Error> {
        let hub = &mut self.hub;
        self.surface.draw(text_core, |context| hub.draw(context))?;
        Ok(())
    }
}

// ###########
// # Helpers #
// ###########

/// Build the hub's item list from config: one item per configured launcher entry
/// (each opening its target), then the built-in quick actions. One flat list, so
/// the hub filters and activates them uniformly.
fn build_hub_items(config: &AppConfig) -> Vec<HubItem> {
    let mut items: Vec<HubItem> = config
        .launcher
        .entries
        .iter()
        .map(|entry| HubItem {
            label: entry.label.clone(),
            activation: WidgetAction::LaunchApplication {
                target: entry.target.clone(),
            },
        })
        .collect();

    // The built-in quick actions follow the configured launchers. Labels are
    // interim copy pending a voice pass.
    items.push(HubItem {
        label: "Lock".to_owned(),
        activation: WidgetAction::RunQuickAction(QuickAction::Lock),
    });
    items.push(HubItem {
        label: "Settings".to_owned(),
        activation: WidgetAction::RunQuickAction(QuickAction::OpenSettings),
    });
    items.push(HubItem {
        label: "Hexway Config".to_owned(),
        activation: WidgetAction::RunQuickAction(QuickAction::OpenHexwayConfig),
    });
    items
}

/// Translate a platform command key into the hub's own ui-level key, keeping the
/// windows-rs vocabulary out of `ui`.
fn hub_key_from(key: Key) -> HubKey {
    match key {
        Key::Escape => HubKey::Escape,
        Key::Enter => HubKey::Enter,
        Key::ArrowUp => HubKey::ArrowUp,
        Key::ArrowDown => HubKey::ArrowDown,
        Key::Backspace => HubKey::Backspace,
    }
}

/// Compute the hub's screen placement from the Start button's bar-local anchor.
/// The anchor (DIPs) is scaled to physical pixels and offset by the bar's client
/// screen origin — a borderless popup's window origin is its client origin — then
/// the hub is placed against the button on the side away from the docked edge, and
/// clamped into the monitor's work area so it never opens off-screen.
fn hub_placement(
    anchor: LogicalRect,
    bar_screen_bounds: ScreenRectangle,
    dpi: u32,
    edge: DockEdge,
    work_area: ScreenRectangle,
) -> ScreenRectangle {
    let scale = DpiScale::from_dots_per_inch(dpi);
    let button_left = bar_screen_bounds.left + scale.logical_to_physical(anchor.left);
    let button_top = bar_screen_bounds.top + scale.logical_to_physical(anchor.top);
    let button_right = bar_screen_bounds.left + scale.logical_to_physical(anchor.right);
    let button_bottom = bar_screen_bounds.top + scale.logical_to_physical(anchor.bottom);

    let hub_width = scale.logical_to_physical(HUB_WIDTH_LOGICAL);
    let hub_height = scale.logical_to_physical(HUB_HEIGHT_LOGICAL);

    // Open into the screen, away from the edge the bar is docked to.
    let unclamped = match edge {
        DockEdge::Bottom => ScreenRectangle {
            left: button_left,
            top: button_top - hub_height,
            right: button_left + hub_width,
            bottom: button_top,
        },
        DockEdge::Top => ScreenRectangle {
            left: button_left,
            top: button_bottom,
            right: button_left + hub_width,
            bottom: button_bottom + hub_height,
        },
        DockEdge::Left => ScreenRectangle {
            left: button_right,
            top: button_top,
            right: button_right + hub_width,
            bottom: button_top + hub_height,
        },
        DockEdge::Right => ScreenRectangle {
            left: button_left - hub_width,
            top: button_top,
            right: button_left,
            bottom: button_top + hub_height,
        },
    };
    clamp_rectangle_into(unclamped, work_area)
}

/// Shift `rectangle` so it sits within `bounds`, preserving its size. If it is
/// larger than `bounds` on an axis, its start edge pins to the bounds' start.
fn clamp_rectangle_into(rectangle: ScreenRectangle, bounds: ScreenRectangle) -> ScreenRectangle {
    let width = rectangle.width();
    let height = rectangle.height();

    let mut left = rectangle.left;
    if left + width > bounds.right {
        left = bounds.right - width;
    }
    if left < bounds.left {
        left = bounds.left;
    }

    let mut top = rectangle.top;
    if top + height > bounds.bottom {
        top = bounds.bottom - height;
    }
    if top < bounds.top {
        top = bounds.top;
    }

    ScreenRectangle {
        left,
        top,
        right: left + width,
        bottom: top + height,
    }
}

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
