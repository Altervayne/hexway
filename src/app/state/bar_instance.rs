//! One monitor's docked bar: its window, appbar reservation, surface, and ui
//! state, built against the monitor's bounds and DPI from the bar's spec, and
//! drawn on each paint. A new spec re-docks, re-styles, or swaps the surface's
//! alpha on the same window and registration; nothing is rebuilt. The bar
//! takes drags from other apps, accepting none.

// -- Crate Imports --
use super::AppState;
use super::bar_spec::{BarChange, BarSpec, classify_bar_change};
use super::placement::docked_placement;
use super::pop_out::{PopOut, pop_band};
use super::screens::KnownScreen;
use super::calendar::clock_reading;
use crate::config::ConnectedScreen;
use crate::error::Error;
use crate::locale::Catalog;
use crate::platform::{
    AppbarReservation, DropTargetRegistration, PhysicalSize, PopOutRefusal, ScreenRectangle,
    Window,
    WindowHandle, create_bar_window, reserve_appbar_space, trace_start,
};
use crate::render::theme::Palette;
use crate::render::{DpiScale, MotionScale, RenderDevice, WindowSurface};
use crate::ui::{Bar, BarPainter};

// ################
// # Bar instance #
// ################

/// One monitor's bar and everything that backs it. Field order is its drop
/// order: the appbar reservation and surface release before the window is
/// destroyed. `spec`/`monitor_bounds`/`dpi` are retained so a DPI change can
/// re-derive the placement and detect the scale change, and
/// `monitor_device_name` keys the bar to its monitor: the screen is the bar's
/// identity, so an edge change keeps it.
pub(super) struct BarInstance {
    pub(super) handle: WindowHandle,
    /// The bar as a drop target that accepts nothing, revoked while the
    /// window still exists.
    _drop_target: Option<DropTargetRegistration>,
    pub(super) appbar_reservation: AppbarReservation,
    pub(super) surface: WindowSurface,
    pub(super) bar: Bar,
    pub(super) window: Window,
    pub(super) spec: BarSpec,
    pub(super) monitor_device_name: String,
    /// The clues of the screen the bar was built on: it never moves to
    /// another.
    pub(super) screen_clues: ConnectedScreen,
    pub(super) monitor_bounds: ScreenRectangle,
    pub(super) dpi: u32,
    /// Whether the window is on screen. A bar shows with its first frame that
    /// draws, never before.
    pub(super) shown: bool,
    /// The last frame failed, so the screen holds an older one until the next
    /// draw succeeds; or the bar hid, and draws again when it shows.
    pub(super) repaint_owed: bool,
    /// How it pops out, while it does.
    pub(super) pop: Option<PopOut>,
}

impl BarInstance {
    /// Build the bar hidden; it shows with its first frame that draws.
    pub(super) fn new(
        render_device: &RenderDevice,
        screen: &KnownScreen,
        spec: BarSpec,
        catalog: &'static Catalog,
    ) -> Result<BarInstance, Error> {
        let monitor = &screen.monitor;
        let dpi = monitor.dpi;
        let scale = DpiScale::from_dots_per_inch(dpi);
        let thickness = scale.logical_to_physical(spec.band_thickness_logical);
        let placement = docked_placement(monitor.bounds, spec.edge, thickness);

        let window = create_bar_window(placement)?;
        let appbar_reservation = reserve_appbar_space(&window, spec.edge, placement)?;
        // The monitor's device name stands for the bar's index, which is not
        // known here.
        trace_start(&format!("bar {} appbar", monitor.device_name), String::new);
        let physical_size = PhysicalSize {
            width: placement.width() as u32,
            height: placement.height() as u32,
        };
        let surface = render_device.create_window_surface(
            window.handle(),
            physical_size,
            dpi,
            spec.opacity(),
        )?;
        trace_start(&format!("bar {} surface", monitor.device_name), String::new);
        let handle = window.handle();
        let bar = Bar::new(spec.ui_spec(), catalog);
        bar.on_clock_tick(clock_reading());

        Ok(BarInstance {
            _drop_target: DropTargetRegistration::register(handle),
            handle,
            appbar_reservation,
            surface,
            bar,
            window,
            spec,
            monitor_device_name: monitor.device_name.clone(),
            screen_clues: screen.clues.clone(),
            monitor_bounds: monitor.bounds,
            dpi,
            shown: false,
            repaint_owed: false,
            pop: None,
        })
    }

    /// Re-derive the placement from `monitor_bounds` at `dpi`, re-assert the
    /// reservation, and size the surface from the rectangle it returns. The
    /// re-assert's `SetWindowPos` fires a nested `WM_SIZE` that the re-entrancy
    /// guard drops, so the returned rectangle is the only size that arrives.
    /// `dpi` is the window's own: the stored `dpi` is the scale the reservation
    /// was negotiated at. The edge goes with every re-assert, so a new edge
    /// moves the bar on the same registration.
    pub(super) fn reassert_at(
        &mut self,
        monitor_bounds: ScreenRectangle,
        dpi: u32,
    ) -> Result<(), Error> {
        let placement = self.placement_at(monitor_bounds, dpi);
        let popped = self.pop_placement(placement, monitor_bounds);
        self.monitor_bounds = monitor_bounds;
        self.dpi = dpi;
        if self.appbar_reservation.is_popped_out()
            && self
                .appbar_reservation
                .pop_out(self.spec.edge, popped, monitor_bounds)
                .is_ok()
        {
            return self.resize_surface_to(popped);
        }
        let reserved = self.appbar_reservation.reassert(self.spec.edge, placement);
        self.resize_surface_to(reserved)
    }

    /// Hide on the edge of the screen `monitor_bounds` at `dpi`, reserving
    /// nothing, or say why the bar stays visible.
    pub(super) fn pop_out_at(
        &mut self,
        monitor_bounds: ScreenRectangle,
        dpi: u32,
    ) -> Result<Result<(), PopOutRefusal>, Error> {
        let placement = self.pop_placement(self.placement_at(monitor_bounds, dpi), monitor_bounds);
        self.monitor_bounds = monitor_bounds;
        self.dpi = dpi;
        if let Err(refusal) = self
            .appbar_reservation
            .pop_out(self.spec.edge, placement, monitor_bounds)
        {
            return Ok(Err(refusal));
        }
        self.resize_surface_to(placement)?;
        Ok(Ok(()))
    }

    /// Reserve the band again on the screen `monitor_bounds` at `dpi`.
    pub(super) fn stay_out_at(&mut self, monitor_bounds: ScreenRectangle, dpi: u32) -> Result<(), Error> {
        let placement = self.placement_at(monitor_bounds, dpi);
        let reserved = self.appbar_reservation.stay_out(self.spec.edge, placement);
        self.monitor_bounds = monitor_bounds;
        self.dpi = dpi;
        self.resize_surface_to(reserved)
    }

    /// The band `placement` as a popped-out bar spans it, clear of the other
    /// appbars along its edge.
    fn pop_placement(&self, placement: ScreenRectangle, monitor_bounds: ScreenRectangle) -> ScreenRectangle {
        pop_band(placement, self.spec.edge, monitor_bounds, self.handle.monitor_work_area())
    }

    /// The band on `monitor_bounds` at `dpi`, before any other bar moves it.
    fn placement_at(&self, monitor_bounds: ScreenRectangle, dpi: u32) -> ScreenRectangle {
        let scale = DpiScale::from_dots_per_inch(dpi);
        let thickness = scale.logical_to_physical(self.spec.band_thickness_logical);
        docked_placement(monitor_bounds, self.spec.edge, thickness)
    }

    /// Take a new spec without moving the reservation: the surface's alpha and
    /// the content's layout follow it. Returns what the change takes, so the
    /// caller re-docks when it says so. A surface that fails to switch leaves the
    /// bar on its old spec, so a later reconcile finds the change again.
    pub(super) fn restyle(&mut self, spec: BarSpec) -> Result<BarChange, Error> {
        let change = classify_bar_change(self.spec, spec);
        if let Some(opacity) = change.opacity {
            self.surface.set_opacity(opacity)?;
        }
        self.spec = spec;
        if change.restyle {
            self.bar.apply(spec.ui_spec());
        }
        Ok(change)
    }

    /// Register the bar again with a restarted shell and size the surface from
    /// the rectangle the re-assert returns, for the same reason as `reassert_at`.
    pub(super) fn renew(&mut self) -> Result<(), Error> {
        let reserved = self.appbar_reservation.renew()?;
        self.resize_surface_to(reserved)
    }

    fn resize_surface_to(&mut self, reserved: ScreenRectangle) -> Result<(), Error> {
        let physical_size = PhysicalSize {
            width: reserved.width() as u32,
            height: reserved.height() as u32,
        };
        self.surface.resize(physical_size, self.dpi)?;
        Ok(())
    }

    pub(super) fn draw(
        &mut self,
        render_device: &RenderDevice,
        palette: &Palette,
        motion_scale: MotionScale,
    ) -> Result<(), Error> {
        self.bar.follow_motion(motion_scale);
        let mut painter = BarPainter {
            bar: &mut self.bar,
            palette,
            scale: DpiScale::from_dots_per_inch(self.dpi),
        };
        let drawn = self.surface.draw_with_layers(
            render_device,
            palette.surface_base,
            motion_scale,
            &mut painter,
        );
        self.repaint_owed = drawn.is_err();
        drawn?;
        self.arm_breath_end();
        self.arm_group_timer();
        Ok(())
    }
}

impl AppState {
    /// The bar whose window is `window`.
    pub(super) fn bar_for(&mut self, window: WindowHandle) -> Option<&mut BarInstance> {
        self.bars
            .iter_mut()
            .find(|bar_instance| bar_instance.handle == window)
    }
}
