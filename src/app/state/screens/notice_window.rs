//! A notice chip's window: made when a notice shows, placed by its bar's
//! Start button 8 DIP off the bar on every edge (beside the bar on the left
//! and right), or above its screen's dock, coming in from the bar, drawn when
//! what it says changes, and destroyed when it goes, once it has faded out in
//! place. It takes clicks and never activation, as the run chip does.

// -- Std Imports --
use std::cell::Cell;

// -- Crate Imports --
use super::super::bar_instance::BarInstance;
use super::super::bar_parts::dock_part;
use super::super::chip_dock_place::chip_above_dock;
use super::super::chip_place::chip_placement;
use super::super::start_lifecycle::toward_bar;
use crate::config::BarPart;
use crate::error::Error;
use crate::platform::{PhysicalSize, ScreenRectangle, Window, WindowHandle, create_chip_window};
use crate::render::theme::Palette;
use crate::render::{
    Color, DpiScale, MotionScale, Presence, RenderDevice, SurfaceOpacity, WindowSurface,
};
use crate::ui::NoticeChip;
use crate::ui::START_SIZE;
use crate::ui::motion::CHIP;

/// A chip's window by a bar. Field order is drop order: the surface releases
/// before its window is destroyed.
pub(in crate::app::state) struct NoticeWindow {
    pub(in crate::app::state) handle: WindowHandle,
    pub(in crate::app::state) surface: WindowSurface,
    pub(in crate::app::state) chip: NoticeChip,
    /// The bar it floats by.
    pub(in crate::app::state) bar: WindowHandle,
    /// How it comes in with its first frame, until it has.
    entry: Option<MotionScale>,
    /// Hidden for a screen tool: a draw leaves it so.
    hidden: Cell<bool>,
    window: Window,
}

impl NoticeWindow {
    /// A hidden chip by `bar`, coming in with its first frame under `motion`.
    pub(in crate::app::state) fn new(
        render_device: &RenderDevice,
        chip: NoticeChip,
        bar: &BarInstance,
        motion: MotionScale,
    ) -> Result<NoticeWindow, Error> {
        let bounds = bar.band();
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
            entry: Some(motion),
            hidden: Cell::new(false),
            window,
        })
    }

    /// Hide the chip's window, or show it again, keeping what it says.
    pub(in crate::app::state) fn set_shown(&self, shown: bool) {
        self.hidden.set(!shown);
        if shown { self.window.show() } else { self.window.hide() }
    }

    /// Place the chip by its bar's Start button, or the bar's middle, and
    /// draw it; it shows with this frame. With `over`, an open Start and the
    /// chips under this one, it goes above its screen's dock when there is
    /// one. Returns where it went, `None` when its bar is gone.
    pub(in crate::app::state) fn place_and_draw(
        &mut self,
        render_device: &RenderDevice,
        palette: &Palette,
        bars: &[BarInstance],
        over: Option<(Option<ScreenRectangle>, &[ScreenRectangle])>,
    ) -> Result<Option<ScreenRectangle>, Error> {
        let Some(index) = bars.iter().position(|bar| bar.handle == self.bar) else {
            return Ok(None);
        };
        let dock = over.and_then(|over| dock_part(bars, index).map(|dock| (&bars[dock], over)));
        let bar = dock.map_or(&bars[index], |(dock, _)| dock);
        let (dpi, edge, bar_bounds) = (bar.dpi, bar.spec.edge, bar.handle.screen_bounds());
        let stand = bar.stand();
        let work_area = stand.work_area;
        let scale = DpiScale::from_dots_per_inch(dpi);
        let measure = render_device.text_core().measure_context();
        let screen_width = scale.physical_to_logical(work_area.width());
        let (width, height) = self.chip.window_size(&measure, screen_width);
        let size = (scale.logical_to_physical(width), scale.logical_to_physical(height));
        let band = bar.band();
        let placement = match dock {
            Some((_, (start, below))) => chip_above_dock((band, scale), work_area, size, start, below),
            None => {
                let middle = ((band.left + band.right) / 2, (band.top + band.bottom) / 2);
                // A dock's top bar holds notices at its middle, a Start in its corner or not.
                let start = if bar.spec.part == BarPart::TopBar { None } else { bar.bar.panel_anchor_for(START_SIZE.width) };
                let center = start.map_or(middle, |anchor| {
                    let rect = anchor.rect;
                    (
                        bar_bounds.left + scale.logical_to_physical((rect.left + rect.right) / 2.0),
                        bar_bounds.top + scale.logical_to_physical((rect.top + rect.bottom) / 2.0),
                    )
                });
                chip_placement(edge, stand.bounds, center, work_area, size)
            }
        };
        self.handle.move_to(placement);
        self.surface.resize(
            PhysicalSize {
                width: size.0.max(1) as u32,
                height: size.1.max(1) as u32,
            },
            dpi,
        )?;
        // It comes in from the bar with its first frame; later frames keep
        // where it is.
        if let Some(motion) = self.entry.take() {
            let entry = Presence::ShowFrom { offset: toward_bar(Some(edge), CHIP.enter_distance()), timing: CHIP.enter };
            self.surface.set_presence(entry, motion)?;
        }
        let chip = &mut self.chip;
        self.surface
            .draw(render_device, Color::TRANSPARENT, |context| {
                chip.draw(context, palette)
            })?;
        if !self.hidden.get() {
            self.window.show();
        }
        Ok(Some(placement))
    }
}
