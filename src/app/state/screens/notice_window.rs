//! A notice chip's window: made when a notice shows, placed by its bar's
//! Start button 8 DIP off the bar on every edge (beside the bar on the left
//! and right), drawn when what it says changes, and destroyed when it goes.
//! It takes clicks and never activation, as the run chip does.

// -- Crate Imports --
use super::super::bar_instance::BarInstance;
use super::super::chip_place::chip_placement;
use crate::error::Error;
use crate::platform::{PhysicalSize, ScreenRectangle, Window, WindowHandle, create_chip_window};
use crate::render::theme::Palette;
use crate::render::{
    Color, DpiScale, MotionScale, Presence, RenderDevice, SurfaceOpacity, WindowSurface,
};
use crate::ui::NoticeChip;

/// A chip's window by a bar. Field order is drop order: the surface releases
/// before its window is destroyed.
pub(in crate::app::state) struct NoticeWindow {
    pub(in crate::app::state) handle: WindowHandle,
    pub(in crate::app::state) surface: WindowSurface,
    pub(in crate::app::state) chip: NoticeChip,
    /// The bar it floats by.
    pub(in crate::app::state) bar: WindowHandle,
    window: Window,
}

impl NoticeWindow {
    /// A hidden chip by `bar`, showing with its first frame.
    pub(in crate::app::state) fn new(
        render_device: &RenderDevice,
        chip: NoticeChip,
        bar: &BarInstance,
    ) -> Result<NoticeWindow, Error> {
        let bounds = bar.handle.screen_bounds();
        let placement = ScreenRectangle {
            right: bounds.left + 64,
            bottom: bounds.top + 64,
            ..bounds
        };
        let window = create_chip_window(placement)?;
        let mut surface = render_device.create_window_surface(
            window.handle(),
            PhysicalSize {
                width: 64,
                height: 64,
            },
            bar.dpi,
            SurfaceOpacity::Translucent,
        )?;
        surface.set_presence(Presence::Hidden, MotionScale::Off)?;
        Ok(NoticeWindow {
            handle: window.handle(),
            surface,
            chip,
            bar: bar.handle,
            window,
        })
    }

    /// Place the chip by `bar`'s Start button, or the bar's middle, and draw
    /// it; it shows with this frame.
    pub(in crate::app::state) fn place_and_draw(
        &mut self,
        render_device: &RenderDevice,
        palette: &Palette,
        bar: &BarInstance,
    ) -> Result<(), Error> {
        let (dpi, edge, bar_bounds) = (bar.dpi, bar.spec.edge, bar.handle.screen_bounds());
        let work_area = bar.handle.monitor_work_area().unwrap_or(bar.monitor_bounds);
        let scale = DpiScale::from_dots_per_inch(dpi);
        let measure = render_device.text_core().measure_context();
        let screen_width = scale.physical_to_logical(work_area.width());
        let (width, height) = self.chip.window_size(&measure, screen_width);
        let (width, height) = (
            scale.logical_to_physical(width),
            scale.logical_to_physical(height),
        );
        let middle = (
            (bar_bounds.left + bar_bounds.right) / 2,
            (bar_bounds.top + bar_bounds.bottom) / 2,
        );
        let center = bar.bar.start_button_anchor().map_or(middle, |anchor| {
            let rect = anchor.rect;
            (
                bar_bounds.left + scale.logical_to_physical((rect.left + rect.right) / 2.0),
                bar_bounds.top + scale.logical_to_physical((rect.top + rect.bottom) / 2.0),
            )
        });
        let placement = chip_placement(edge, bar_bounds, center, work_area, (width, height));
        self.handle.move_to(placement);
        self.surface.resize(
            PhysicalSize {
                width: width.max(1) as u32,
                height: height.max(1) as u32,
            },
            dpi,
        )?;
        self.surface
            .set_presence(Presence::Rest(1.0), MotionScale::Off)?;
        let chip = &mut self.chip;
        self.surface
            .draw(render_device, Color::TRANSPARENT, |context| {
                chip.draw(context, palette)
            })?;
        self.window.show();
        Ok(())
    }
}
