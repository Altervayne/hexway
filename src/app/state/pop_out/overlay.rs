//! The strip that shows a hidden bar's line: a click-through window along
//! the screen edge, made when the bar first hides and kept, hidden, while the
//! bar shows. It never takes a click or the focus, so the bar's own trigger
//! rows under it still hear the pointer.

// -- Crate Imports --
use crate::config::DockEdge;
use crate::error::Error;
use crate::platform::{PhysicalSize, ScreenRectangle, Window, create_outline_window};
use crate::render::theme::InstrumentPalette;
use crate::render::{
    Color, DpiScale, Error as RenderError, MotionScale, Presence, RenderContext, RenderDevice, SurfaceOpacity, WindowSurface,
};
use crate::ui::{EDGE_LINE_BAND, EdgeLine, draw_edge_line};

/// The strip's window. Field order is drop order: the surface releases before
/// its window is destroyed.
pub(in crate::app::state) struct EdgeOverlay {
    surface: WindowSurface,
    window: Window,
    shown: bool,
}

impl EdgeOverlay {
    /// A hidden strip, sized at its first showing.
    pub(super) fn new(render_device: &RenderDevice, bar: ScreenRectangle, dpi: u32) -> Result<EdgeOverlay, Error> {
        let window = create_outline_window(bar)?;
        let mut surface = render_device.create_window_surface(
            window.handle(),
            PhysicalSize {
                width: 1,
                height: 1,
            },
            dpi,
            SurfaceOpacity::Translucent,
        )?;
        surface.set_presence(Presence::Hidden, MotionScale::Off)?;
        Ok(EdgeOverlay {
            surface,
            window,
            shown: false,
        })
    }

    /// Show `line` along the screen edge of a bar whose band is `bar`.
    pub(super) fn show(
        &mut self,
        render_device: &RenderDevice,
        palette: &InstrumentPalette,
        place: (ScreenRectangle, u32),
        line: &EdgeLine,
    ) -> Result<(), Error> {
        self.show_drawn(render_device, place, (line.edge, EDGE_LINE_BAND), |context| draw_edge_line(context, palette, line))
    }

    /// Show what `paint` draws in a strip `thick` DIPs deep along `edge` of a
    /// bar whose band is `bar`.
    pub(super) fn show_drawn(
        &mut self,
        render_device: &RenderDevice,
        (bar, dpi): (ScreenRectangle, u32),
        (edge, thick): (DockEdge, f32),
        paint: impl FnOnce(&mut RenderContext<'_>) -> Result<(), RenderError>,
    ) -> Result<(), Error> {
        let band = DpiScale::from_dots_per_inch(dpi).logical_to_physical(thick);
        let strip = strip_of(bar, edge, band);
        self.window.handle().move_to(strip);
        self.surface.resize(
            PhysicalSize {
                width: strip.width().max(1) as u32,
                height: strip.height().max(1) as u32,
            },
            dpi,
        )?;
        self.surface
            .set_presence(Presence::Rest(1.0), MotionScale::Off)?;
        self.surface
            .draw(render_device, Color::TRANSPARENT, paint)?;
        if !self.shown {
            self.window.show();
            self.shown = true;
        }
        Ok(())
    }

    /// Take the line away.
    pub(super) fn hide(&mut self) {
        if std::mem::take(&mut self.shown) {
            self.window.hide();
        }
    }
}

/// The strip `band` pixels thick along `edge` of `bar`, flush with the
/// screen edge.
fn strip_of(bar: ScreenRectangle, edge: DockEdge, band: i32) -> ScreenRectangle {
    match edge {
        DockEdge::Bottom => ScreenRectangle {
            top: bar.bottom - band,
            ..bar
        },
        DockEdge::Top => ScreenRectangle {
            bottom: bar.top + band,
            ..bar
        },
        DockEdge::Left => ScreenRectangle {
            right: bar.left + band,
            ..bar
        },
        DockEdge::Right => ScreenRectangle {
            left: bar.right - band,
            ..bar
        },
    }
}
