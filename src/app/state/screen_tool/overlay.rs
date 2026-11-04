//! One screen's overlay: its window at the screen's whole bounds and DPI,
//! its opaque surface, the bar's state across frames, and the key its frozen
//! frame is held under on the device. Field order is drop order: the surface
//! goes before the window.

// -- Crate Imports --
use super::super::AppState;
use crate::error::Error;
use crate::platform::{
    ImagePixels, Monitor, PhysicalPoint, PhysicalSize, ScreenRectangle, Window, WindowHandle, create_overlay_window,
};
use crate::render::{LogicalPoint, RenderContext, RenderDevice, SurfaceOpacity, WindowSurface};
use crate::screen_tools::{Phase, VirtualPoint, VirtualRect};
use crate::ui::{SpanOverlay, SpanPainter, SpanScreen};

/// An overlay over one whole screen.
pub(super) struct OverlayInstance {
    pub(super) handle: WindowHandle,
    pub(super) surface: WindowSurface,
    pub(super) overlay: SpanOverlay,
    /// The screen's bounds and work area on the desktop, and the DPI the
    /// overlay was made at.
    pub(super) bounds: ScreenRectangle,
    pub(super) work_area: ScreenRectangle,
    pub(super) dpi: u32,
    pub(super) frame_key: u64,
    pub(super) window: Window,
}

impl OverlayInstance {
    /// A hidden overlay over `monitor`, its frame `pixels` on the device
    /// under `frame_key`. It shows nothing until its first frame.
    pub(super) fn new(
        render_device: &RenderDevice,
        monitor: &Monitor,
        frame_key: u64,
        pixels: &ImagePixels,
    ) -> Result<OverlayInstance, Error> {
        let window = create_overlay_window(monitor.bounds)?;
        let size = PhysicalSize { width: monitor.bounds.width() as u32, height: monitor.bounds.height() as u32 };
        let dpi = window.handle().dpi();
        let surface = render_device.create_window_surface(window.handle(), size, dpi, SurfaceOpacity::Opaque)?;
        render_device.upload_frame(frame_key, pixels)?;
        Ok(OverlayInstance {
            handle: window.handle(),
            surface,
            overlay: SpanOverlay::default(),
            bounds: monitor.bounds,
            work_area: monitor.work_area,
            dpi,
            frame_key,
            window,
        })
    }

    /// The screen's bounds on the desktop, as the tools read them.
    pub(super) fn screen(&self) -> VirtualRect {
        virtual_rect(self.bounds)
    }

    /// The desktop point under `position`, in the overlay's client pixels;
    /// a captured drag reports positions past its edges too.
    pub(super) fn desktop_point(&self, position: PhysicalPoint) -> VirtualPoint {
        VirtualPoint { x: self.bounds.left + position.x, y: self.bounds.top + position.y }
    }
}

/// A screen rectangle as the tools read it.
pub(super) fn virtual_rect(rectangle: ScreenRectangle) -> VirtualRect {
    VirtualRect { left: rectangle.left, top: rectangle.top, right: rectangle.right, bottom: rectangle.bottom }
}

impl AppState {
    /// Draw the overlay at `index` now: its frame, its marks and, on the
    /// screen the bar is on, the bar, unless a drag is under way.
    pub(super) fn draw_overlay(&mut self, index: usize) {
        if self.render_device_lost {
            return;
        }
        let (palette, style, catalog) = (self.settings.palette, self.settings.effective.look.start_style, self.catalog());
        let motion = self.motion_scale;
        let Some(session) = self.screen_tool.session.as_mut() else {
            return;
        };
        let dragging = matches!(session.state.phase(), Phase::Dragging { .. });
        let shows_bar = index == session.bar_on && !dragging;
        let (tool, entering) = (&session.tool, session.entering);
        let Some(instance) = session.overlays.get_mut(index) else {
            return;
        };
        let drawn = {
            let screen = SpanScreen {
                bounds: instance.screen(),
                tool,
                work_area: shows_bar.then(|| virtual_rect(instance.work_area)),
                entering,
            };
            let key = instance.frame_key;
            let (width, height) = (instance.bounds.width(), instance.bounds.height());
            let whole = ScreenRectangle { left: 0, top: 0, right: width, bottom: height };
            let origin = LogicalPoint { x: 0.0, y: 0.0 };
            let mut frame =
                move |context: &mut RenderContext<'_>| context.draw_image_region(key, whole, origin, 1).map(|_| ());
            let overlay = &mut instance.overlay;
            let mut painter = SpanPainter { overlay, screen, palette: &palette, style, catalog, frame: &mut frame };
            instance.surface.draw_with_layers(&self.render_device, palette.surface_base, motion, &mut painter)
        };
        if let Err(error) = drawn {
            self.note_render_failure("an overlay's frame failed", &error);
        }
    }

    /// The system asked `window` to draw: whether it is an overlay, drawn
    /// again unless its screen's scale changed under it, which ends the
    /// session.
    pub(in crate::app::state) fn redraw_overlay(&mut self, window: WindowHandle) -> bool {
        let Some(index) = self.overlay_index(window) else {
            return false;
        };
        if !self.overlay_rescaled(index) {
            self.draw_overlay(index);
        }
        true
    }

    /// The overlay `window` is, by its place.
    pub(super) fn overlay_index(&self, window: WindowHandle) -> Option<usize> {
        let session = self.screen_tool.session.as_ref()?;
        session.overlays.iter().position(|overlay| overlay.handle == window)
    }

    /// The overlay the tool's marks are on: the measurement's screen, or the
    /// one the guides cross.
    pub(super) fn marked_overlay(&self) -> Option<usize> {
        let session = self.screen_tool.session.as_ref()?;
        let screens = || session.overlays.iter().map(OverlayInstance::screen);
        let guides = || session.tool.guides_at().and_then(|at| screens().find(|screen| screen.contains(at)));
        let screen = session.tool.shown().map(|shown| shown.screen).or_else(guides)?;
        screens().position(|candidate| candidate == screen)
    }

    /// The overlays at `indices` draw again on their next paint.
    pub(super) fn invalidate_overlays_at(&self, indices: &[Option<usize>]) {
        let Some(session) = self.screen_tool.session.as_ref() else {
            return;
        };
        let overlays = indices.iter().flatten().filter_map(|index| session.overlays.get(*index));
        overlays.for_each(|overlay| overlay.handle.invalidate_all());
    }

    /// Every overlay draws again on its next paint.
    pub(super) fn invalidate_overlays(&self) {
        let overlays = self.screen_tool.session.iter().flat_map(|session| session.overlays.iter());
        overlays.for_each(|overlay| overlay.handle.invalidate_all());
    }

    /// A rebuilt render device holds no frame: each goes on it again from
    /// the session's own copy, and every overlay draws again.
    pub(in crate::app::state) fn restore_screen_tool_frames(&mut self) {
        let Some(session) = self.screen_tool.session.as_ref() else {
            return;
        };
        let mut frames = session.overlays.iter().zip(session.frames.frames());
        let device = &self.render_device;
        let restored = frames.try_for_each(|(overlay, frame)| device.upload_frame(overlay.frame_key, frame.pixels()));
        match restored {
            Ok(()) => self.invalidate_overlays(),
            Err(error) => self.note_render_failure("a frozen screen could not be restored", &error),
        }
    }
}
