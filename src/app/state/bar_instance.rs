//! One monitor's docked bar: its window, appbar reservation, surface, and ui
//! state, built against the monitor's bounds and DPI from the bar's spec, and
//! drawn on each paint. A new spec re-docks, re-styles, or swaps the surface's
//! alpha on the same window and registration; nothing is rebuilt. The bar
//! takes drags from other apps, accepting none.

// -- Crate Imports --
use super::AppState;
use super::bar_spec::{BarChange, BarSpec, classify_bar_change};
use super::bar_reservation::band_on;
use super::pop_out::PopOut;
use super::screens::KnownScreen;
use super::calendar::clock_reading;
use crate::config::ConnectedScreen;
use crate::error::Error;
use crate::locale::Catalog;
use crate::platform::{
    AppbarReservation, DropTargetRegistration, PhysicalSize, ScreenRectangle, Window, WindowHandle,
    create_bar_window, reserve_appbar_space, trace_start, window_over,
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
    /// What its window is cut to while it stays visible, in window pixels;
    /// `None` is the whole window.
    pub(super) rest_region: Option<Vec<ScreenRectangle>>,
}

impl BarInstance {
    /// Build the bar hidden; it shows with its first frame that draws. A dock
    /// about to hide (`hides`) reserves nothing from the start.
    pub(super) fn new(
        render_device: &RenderDevice,
        screen: &KnownScreen,
        (spec, hides): (BarSpec, bool),
        catalog: &'static Catalog,
    ) -> Result<BarInstance, Error> {
        let monitor = &screen.monitor;
        let dpi = monitor.dpi;
        let (placement, overhang) = band_on(&spec, monitor.bounds, dpi);
        let bounds = window_over(spec.edge, placement, overhang);

        let window = create_bar_window(bounds)?;
        let appbar_reservation = reserve_appbar_space(&window, spec.edge, (placement, overhang), hides)?;
        // The monitor's device name stands for the bar's index, which is not
        // known here.
        trace_start(&format!("bar {} appbar", monitor.device_name), String::new);
        let physical_size = PhysicalSize {
            width: bounds.width() as u32,
            height: bounds.height() as u32,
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
            rest_region: None,
        })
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

    pub(super) fn draw(
        &mut self,
        render_device: &RenderDevice,
        palette: &Palette,
        motion_scale: MotionScale,
    ) -> Result<(), Error> {
        let begun = std::time::Instant::now();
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
        self.bar.magnify_framed(begun, std::time::Instant::now());
        self.repaint_owed = drawn.is_err();
        drawn?;
        self.arm_breath_end();
        self.arm_group_timer();
        self.arm_magnify_timer();
        self.follow_rest_region();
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
