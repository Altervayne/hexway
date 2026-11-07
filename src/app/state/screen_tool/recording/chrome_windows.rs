//! One window of a recording's chrome and its surface: a border strip or the
//! countdown's face, which every click passes through, or the control bar,
//! which takes clicks; none ever takes the activation, and each is left out
//! of captures where Windows allows. Made hidden at its place, drawn, then
//! shown without the focus moving; it is on screen while it is shown and its
//! last draw took. Field order is drop order: the surface goes before the
//! window.

// -- Crate Imports --
use crate::error::Error;
use crate::platform::{
    PhysicalSize, ScreenRectangle, Window, WindowHandle, create_record_bar_window, create_recording_mark_window,
};
use crate::render::{Color, Error as RenderError, RenderContext, RenderDevice, SurfaceOpacity, WindowSurface};

/// What a chrome window is for, and so how it is made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ChromeRole {
    /// A border strip or the countdown's face: click-through.
    Mark,
    /// The control bar: it takes clicks.
    Bar,
}

/// One window of the chrome.
pub(super) struct ChromeWindow {
    pub(super) handle: WindowHandle,
    pub(super) surface: WindowSurface,
    pub(super) placement: ScreenRectangle,
    /// Its window's DPI when it was made.
    pub(super) made_at: u32,
    shown: bool,
    /// Its last draw took.
    drawn: bool,
    window: Window,
}

impl ChromeWindow {
    /// A hidden window of `role` at `placement`, with whether captures leave
    /// it out.
    pub(super) fn new(device: &RenderDevice, role: ChromeRole, placement: ScreenRectangle) -> Result<(ChromeWindow, bool), Error> {
        let (window, excluded) = match role {
            ChromeRole::Mark => create_recording_mark_window(placement)?,
            ChromeRole::Bar => create_record_bar_window(placement)?,
        };
        let size = physical_size(placement);
        let dpi = window.handle().dpi();
        let surface = device.create_window_surface(window.handle(), size, dpi, SurfaceOpacity::Translucent)?;
        Ok((ChromeWindow { handle: window.handle(), surface, placement, made_at: dpi, shown: false, drawn: false, window }, excluded))
    }

    /// Whether it is on screen: shown, its last draw taken.
    pub(super) fn on_screen(&self) -> bool {
        self.shown && self.drawn
    }

    /// Move it to `placement`, sized to it at its window's DPI.
    pub(super) fn place(&mut self, placement: ScreenRectangle) -> Result<(), RenderError> {
        if placement == self.placement {
            return Ok(());
        }
        self.placement = placement;
        self.handle.move_to(placement);
        let resized = self.surface.resize(physical_size(placement), self.handle.dpi());
        self.drawn &= resized.is_ok();
        resized
    }

    /// Draw it with `paint`, then show it once, never taking the focus.
    pub(super) fn draw(
        &mut self,
        device: &RenderDevice,
        paint: impl FnOnce(&mut RenderContext<'_>) -> Result<(), RenderError>,
    ) -> Result<(), RenderError> {
        let drawn = self.surface.draw(device, Color::TRANSPARENT, paint);
        self.drawn = drawn.is_ok();
        if self.drawn && !self.shown {
            self.window.show();
            self.shown = true;
        }
        drawn
    }

    /// Hide it at once.
    pub(super) fn hide(&mut self) {
        if std::mem::take(&mut self.shown) {
            self.window.hide();
        }
    }
}

/// The surface size of `placement`, at least a pixel each way.
fn physical_size(placement: ScreenRectangle) -> PhysicalSize {
    PhysicalSize { width: placement.width().max(1) as u32, height: placement.height().max(1) as u32 }
}
