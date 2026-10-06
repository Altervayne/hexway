//! The command hub's backing: one create-once popup window, its surface, and the
//! hub's ui state, shown and hidden rather than rebuilt on each open.

// -- Crate Imports --
use super::hub_lifecycle::build_hub_items;
use super::placement::{HUB_HEIGHT_LOGICAL, HUB_WIDTH_LOGICAL};
use crate::config::EffectiveSettings;
use crate::error::Error;
use crate::platform::{
    Monitor, PhysicalSize, ScreenRectangle, Window, WindowHandle, create_popup_window,
};
use crate::render::theme::Palette;
use crate::render::{DpiScale, RenderDevice, SurfaceOpacity, WindowSurface};
use crate::ui::Hub;

// ################
// # Hub instance #
// ################

/// The command hub and everything that backs it. Field order is its drop order:
/// the surface releases before the window is destroyed, exactly as `BarInstance`
/// orders its fields. `visible` tracks whether the popup is currently shown,
/// `opened_from` the bar whose Start button opened it, and `dpi` the scale of
/// the monitor it was last placed on.
pub(super) struct HubInstance {
    pub(super) handle: WindowHandle,
    pub(super) surface: WindowSurface,
    pub(super) hub: Hub,
    pub(super) visible: bool,
    pub(super) opened_from: Option<WindowHandle>,
    pub(super) dpi: u32,
    pub(super) window: Window,
}

impl HubInstance {
    /// Build the hub once, hidden. It is created at the primary monitor's scale so
    /// its first surface is sensibly sized; `open_hub` repositions and resizes it
    /// per open, so the seed placement is provisional.
    pub(super) fn new(
        render_device: &RenderDevice,
        monitors: &[Monitor],
        settings: &EffectiveSettings,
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
        let surface = render_device.create_window_surface(
            window.handle(),
            physical_size,
            dpi,
            SurfaceOpacity::Opaque,
        )?;
        let handle = window.handle();

        Ok(HubInstance {
            handle,
            surface,
            hub: Hub::new(build_hub_items(settings, None)),
            visible: false,
            opened_from: None,
            dpi,
            window,
        })
    }

    pub(super) fn draw(
        &mut self,
        render_device: &RenderDevice,
        palette: &Palette,
    ) -> Result<(), Error> {
        let hub = &mut self.hub;
        self.surface
            .draw(render_device, palette.surface_base, |context| {
                hub.draw(context, palette)
            })?;
        Ok(())
    }
}
