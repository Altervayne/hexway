//! The drag window: a click-through, no-activate window above Start that the
//! lifted tile rides in, so it is never cut off at Start's edge and the edge
//! zones 24 DIP outside Start still show it. It is created once, hidden, and
//! follows Start's lifted tile after every input: drawn again only when what
//! it shows changes (its size, outside or over a merge target), otherwise
//! just moved, with no paint. Move bar borrows it for the bar's ghost, which
//! never overlaps a lifted tile: a press on a bar closes Start first.

// -- Crate Imports --
use super::AppState;
use crate::error::Error;
use crate::platform::{
    Monitor, PhysicalSize, ScreenRectangle, Window, WindowHandle, create_drag_window,
};
use crate::render::{
    Color, DpiScale, Error as RenderError, LogicalPoint, MotionScale, Presence, RenderContext,
    RenderDevice, SurfaceOpacity, WindowSurface,
};
use crate::ui::{LIFT_MARGIN, Rendition};

/// What the window shows: the rendition, the box's size in pixels at a DPI,
/// and the merge cue's chip, from where the target sits off the tile and
/// whether its hold is done. A change to any of these draws it again.
type Shown = (Rendition, i32, i32, u32, Option<(i32, i32, bool)>);

/// The drag window and what it shows. Field order is drop order: the surface
/// releases before its window is destroyed.
pub(super) struct DragWindow {
    pub(super) handle: WindowHandle,
    pub(super) surface: WindowSurface,
    shown: Option<Shown>,
    window: Window,
}

impl DragWindow {
    /// Create it hidden, on the primary monitor.
    pub(super) fn new(
        render_device: &RenderDevice,
        monitors: &[Monitor],
    ) -> Result<DragWindow, Error> {
        let monitor = monitors
            .iter()
            .find(|monitor| monitor.is_primary)
            .unwrap_or(&monitors[0]);
        let placement = ScreenRectangle {
            left: monitor.work_area.left,
            top: monitor.work_area.top,
            right: monitor.work_area.left + 64,
            bottom: monitor.work_area.top + 64,
        };
        let window = create_drag_window(placement)?;
        let mut surface = render_device.create_window_surface(
            window.handle(),
            PhysicalSize {
                width: 64,
                height: 64,
            },
            monitor.dpi,
            SurfaceOpacity::Translucent,
        )?;
        surface.set_presence(Presence::Hidden, MotionScale::Off)?;
        Ok(DragWindow {
            handle: window.handle(),
            surface,
            shown: None,
            window,
        })
    }

    /// Forget what it shows: a rebuilt surface draws again.
    pub(super) fn forget(&mut self) {
        self.shown = None;
    }

    /// Show `paint`'s frame filling `placement` on a screen at `dpi`, as a
    /// moving bar's ghost.
    pub(super) fn show_ghost(
        &mut self,
        render_device: &RenderDevice,
        placement: ScreenRectangle,
        dpi: u32,
        paint: impl FnOnce(&mut RenderContext<'_>) -> Result<(), RenderError>,
    ) -> Result<(), RenderError> {
        self.shown = None;
        self.handle.move_to(placement);
        let size = PhysicalSize {
            width: placement.width().max(1) as u32,
            height: placement.height().max(1) as u32,
        };
        self.surface.resize(size, dpi)?;
        self.surface
            .set_presence(Presence::Rest(1.0), MotionScale::Off)?;
        self.surface.draw(render_device, Color::TRANSPARENT, paint)?;
        self.window.show();
        Ok(())
    }

    /// Hide the ghost.
    pub(super) fn hide_ghost(&mut self) -> Result<(), RenderError> {
        self.window.hide();
        self.surface
            .set_presence(Presence::Hidden, MotionScale::Off)?;
        self.surface.commit()
    }
}

impl AppState {
    /// Bring the drag window in line with Start's lifted tile.
    pub(super) fn sync_drag_window(&mut self) {
        let lifted = if self.start.visible && !self.render_device_lost {
            self.start.start.lifted()
        } else {
            None
        };
        let Some(lifted) = lifted else {
            if self.drag_window.shown.take().is_some() {
                // Start's frame first: a tile flying home lands with it.
                self.draw_start_now();
                self.drag_window.window.hide();
                let hidden = self
                    .drag_window
                    .surface
                    .set_presence(Presence::Hidden, MotionScale::Off)
                    .and_then(|()| self.drag_window.surface.commit());
                if let Err(error) = hidden {
                    self.note_render_failure("drag window hide failed", &error);
                }
            }
            return;
        };
        let dpi = self.start.dpi;
        let scale = DpiScale::from_dots_per_inch(dpi);
        // Start's content may sit below its window's top, under the notch.
        let origin = self.start.handle.screen_bounds();
        let content = self.start.surface.content_origin();
        let left = origin.left + scale.logical_to_physical(lifted.rect.left + content.x - LIFT_MARGIN);
        let top = origin.top + scale.logical_to_physical(lifted.rect.top + content.y - LIFT_MARGIN);
        let width = scale.logical_to_physical(lifted.rect.width() + LIFT_MARGIN * 2.0);
        let height = scale.logical_to_physical(lifted.rect.height() + LIFT_MARGIN * 2.0);
        let wanted = (lifted.rendition, width, height, dpi, lifted.cue);
        if self.drag_window.shown == Some(wanted) {
            self.drag_window.handle.move_origin(left, top);
            return;
        }
        let first = self.drag_window.shown.is_none();
        let opacity = match lifted.rendition {
            Rendition::Full => 1.0,
            Rendition::Outside => 0.72,
            Rendition::Merging => 0.45,
        };
        let placement = ScreenRectangle {
            left,
            top,
            right: left + width,
            bottom: top + height,
        };
        self.drag_window.handle.move_to(placement);
        let palette = self.settings.palette;
        let start = &self.start.start;
        let window = &mut self.drag_window;
        let size = PhysicalSize {
            width: width.max(1) as u32,
            height: height.max(1) as u32,
        };
        let drawn = window
            .surface
            .resize(size, dpi)
            .and_then(|()| {
                window
                    .surface
                    .set_presence(Presence::Rest(opacity), MotionScale::Off)
            })
            .and_then(|()| {
                window
                    .surface
                    .draw(&self.render_device, Color::TRANSPARENT, |context| {
                        let at = LogicalPoint {
                            x: LIFT_MARGIN,
                            y: LIFT_MARGIN,
                        };
                        start.paint_lifted(context, &palette, at, lifted.rendition)
                    })
            });
        match drawn {
            Ok(()) => {
                window.shown = Some(wanted);
                if first {
                    window.window.show();
                }
            }
            Err(error) => self.note_render_failure("drag window draw failed", &error),
        }
    }
}
