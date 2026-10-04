//! One monitor's docked bar: its window, appbar reservation, surface, and ui
//! state, built against the monitor's bounds and DPI and drawn on each paint.

// -- Crate Imports --
use super::placement::docked_placement;
use crate::config::DockEdge;
use crate::error::Error;
use crate::platform::{
    AppbarReservation, Monitor, PhysicalSize, ScreenRectangle, Window, WindowHandle,
    create_bar_window, reserve_appbar_space,
};
use crate::render::{DpiScale, RenderDevice, TextCore, WindowSurface};
use crate::ui::Bar;

// ################
// # Bar instance #
// ################

/// One monitor's bar and everything that backs it. Field order is its drop
/// order: the appbar reservation and surface release before the window is
/// destroyed. `edge`/`monitor_bounds`/`dpi`/`thickness_logical` are retained so a
/// DPI change can re-derive the placement and detect the scale change.
pub(super) struct BarInstance {
    pub(super) handle: WindowHandle,
    pub(super) appbar_reservation: AppbarReservation,
    pub(super) surface: WindowSurface,
    pub(super) bar: Bar,
    pub(super) window: Window,
    pub(super) edge: DockEdge,
    pub(super) monitor_bounds: ScreenRectangle,
    /// The bar's monitor work area, retained so opening the hub against this bar
    /// can clamp the popup into the usable screen without re-enumerating monitors.
    pub(super) work_area: ScreenRectangle,
    pub(super) dpi: u32,
    /// The bar's configured cross-axis thickness in logical pixels (DIPs), scaled
    /// to physical pixels per monitor. Held so a DPI change re-derives the
    /// placement from the same configured value the bar was built with.
    pub(super) thickness_logical: f32,
}

impl BarInstance {
    pub(super) fn new(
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

    pub(super) fn draw(&mut self, text_core: &TextCore) -> Result<(), Error> {
        let measure_context = text_core.measure_context();
        let bar = &mut self.bar;
        self.surface
            .draw(text_core, |context| bar.draw(context, &measure_context))?;
        Ok(())
    }
}
