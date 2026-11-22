//! One screen's overlay: its window at the screen's whole bounds and DPI,
//! its opaque surface, the bar's state across frames, and the key its frozen
//! frame is held under on the device. Field order is drop order: the surface
//! goes before the window. Drawing an overlay is the tool's painter on it:
//! the frame, the marks, the loupe and, on the screen the bar is on, the bar.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::super::AppState;
use super::active_tool::ActiveTool;
use super::pick_input::KeptPick;
use crate::error::Error;
use crate::platform::{
    ImagePixels, Monitor, PhysicalPoint, PhysicalSize, PointerShape, ScreenRectangle, Window, WindowHandle,
    create_overlay_window, modifiers_held,
};
use crate::render::{LogicalPoint, RenderContext, RenderDevice, SurfaceOpacity, WindowSurface};
use crate::screen_tools::{CursorFacts, GripShape, OverlayCursor, Phase, VirtualPoint, VirtualRect, overlay_cursor};
use crate::ui::{
    BarPhase, BarState, CapturePainter, CaptureScreen, HeldFacts, LoupeShown, PickPainter, PickScreen, SpanPainter,
    SpanScreen, colour_text, pre_record_folded,
};

/// An overlay over one whole screen.
pub(super) struct OverlayInstance {
    pub(super) handle: WindowHandle,
    pub(super) surface: WindowSurface,
    pub(super) bar: BarState,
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
            bar: BarState::default(),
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

/// Where the loupe is centred: the point a dragged handle of Hexsnap's held
/// area places, else the pointer.
fn loupe_at(tool: &ActiveTool, pointer: Option<VirtualPoint>) -> Option<VirtualPoint> {
    match tool {
        ActiveTool::Snap(snap) => snap.placing_at().or(pointer),
        _ => pointer,
    }
}

/// A screen rectangle as the tools read it.
pub(super) fn virtual_rect(rectangle: ScreenRectangle) -> VirtualRect {
    VirtualRect { left: rectangle.left, top: rectangle.top, right: rectangle.right, bottom: rectangle.bottom }
}

impl AppState {
    /// Draw the overlay at `index` now: its frame, its marks, the loupe on
    /// the screen the pointer is on, and, on the screen the bar is on, the
    /// bar, unless a drag is under way.
    pub(super) fn draw_overlay(&mut self, index: usize) {
        if self.render_device_lost {
            return;
        }
        let (palette, style, catalog) = (self.settings.palette, self.settings.effective.look.start_style, self.catalog());
        let (motion, format) = (self.motion_scale, self.screen_tool.picker.format);
        let held_words = self.held_words();
        let Some(session) = self.screen_tool.session.as_mut() else {
            return;
        };
        let dragging = matches!(session.state.phase(), Phase::Dragging { .. });
        let shows_bar = index == session.bar_on && !dragging;
        let loupe = session.loupe;
        let now = Instant::now();
        let phase = match (session.cues.closing().is_some(), session.entering) {
            (true, _) => BarPhase::Leaving,
            (false, true) => BarPhase::Entering,
            (false, false) => BarPhase::Shown,
        };
        let (frame_lit, ring_lit) = (session.cues.frame_lit(now), session.cues.ring_lit(now));
        let screens: Vec<VirtualRect> = session.overlays.iter().map(OverlayInstance::screen).collect();
        let Some(instance) = session.overlays.get_mut(index) else {
            return;
        };
        let bounds = instance.screen();
        let work_area = shows_bar.then(|| virtual_rect(instance.work_area));
        let key = instance.frame_key;
        let mut frame = move |context: &mut RenderContext<'_>, region: VirtualRect, origin: LogicalPoint, magnification: u32| {
            let source = ScreenRectangle { left: region.left, top: region.top, right: region.right, bottom: region.bottom };
            context.draw_image_region(key, source, origin, magnification).map(|_| ())
        };
        let bar = &mut instance.bar;
        let drawn = match &session.tool {
            ActiveTool::Span(tool) => {
                let centre = session.pointer.filter(|at| loupe.shown() && bounds.contains(*at));
                let shown = centre.map(|centre| {
                    let sampled = VirtualRect { left: centre.x, top: centre.y, right: centre.x + 1, bottom: centre.y + 1 };
                    LoupeShown { centre, sampled, zoom: loupe.zoom(), colour: None, pulse: false, avoid: None }
                });
                let control = modifiers_held().control;
                let screen = SpanScreen { bounds, tool, loupe_on: loupe.shown(), loupe: shown, work_area, phase, control };
                let mut painter = SpanPainter { bar, screen, palette: &palette, style, catalog, frame: &mut frame };
                instance.surface.draw_with_layers(&self.render_device, palette.surface_base, motion, &mut painter)
            }
            ActiveTool::Pick(tool) => {
                let under = tool.pointer().filter(|at| bounds.contains(*at)).zip(tool.colour());
                let value = under.map(|(_, colour)| colour_text(format, colour));
                let shown = under.zip(value.as_deref()).zip(tool.sampled()).map(|(((centre, colour), value), sampled)| {
                    LoupeShown { centre, sampled, zoom: loupe.zoom(), colour: Some((colour, value)), pulse: ring_lit, avoid: None }
                });
                let last_pick = session.kept.as_ref().map(KeptPick::chip);
                let screen = PickScreen { bounds, loupe: shown, work_area, phase, last_pick, frame_lit };
                let mut painter = PickPainter { bar, screen, palette: &palette, style, catalog, frame: &mut frame };
                instance.surface.draw_with_layers(&self.render_device, palette.surface_base, motion, &mut painter)
            }
            ActiveTool::Snap(tool) => {
                let centre = loupe_at(&session.tool, session.pointer).filter(|at| loupe.shown() && bounds.contains(*at));
                let shown = centre.map(|centre| {
                    let sampled = VirtualRect { left: centre.x, top: centre.y, right: centre.x + 1, bottom: centre.y + 1 };
                    LoupeShown { centre, sampled, zoom: loupe.zoom(), colour: None, pulse: false, avoid: None }
                });
                let control = modifiers_held().control;
                let (screens, titles) = (&screens, session.titles.as_slice());
                let held = held_words.as_ref().map(|words| HeldFacts { size: words.size, note: words.note.as_deref(), record_off: words.record_off });
                let screen = CaptureScreen { bounds, screens, tool, titles, loupe_on: loupe.shown(), loupe: shown, work_area, phase, control, held };
                let mut painter = CapturePainter { bar, screen, palette: &palette, style, catalog, frame: &mut frame };
                instance.surface.draw_with_layers(&self.render_device, palette.surface_base, motion, &mut painter)
            }
        };
        // A "..." menu left open on a bar that now fits whole closes.
        if shows_bar && let ActiveTool::Snap(tool) = &mut session.tool {
            tool.bar_folded(pre_record_folded(&session.overlays[index].bar));
        }
        if let Err(error) = drawn {
            self.note_render_failure("an overlay's frame failed", &error);
        }
    }

    /// The system asked `window` to draw: whether it is an overlay, drawn
    /// again unless its screen's scale changed under it, which ends the
    /// session.
    pub(super) fn redraw_overlay(&mut self, window: WindowHandle) -> bool {
        let Some(index) = self.overlay_index(window) else {
            return false;
        };
        if !self.overlay_rescaled(index) {
            self.draw_overlay(index);
        }
        true
    }

    /// The pointer's shape at `position` over `window`, when it is an overlay.
    /// The bar is tested first, as a press is; a closing overlay shows the
    /// arrow. A drag in Hexsnap holds the capture, so its shape is the
    /// grip's, not the point's.
    pub(in crate::app::state) fn overlay_shape_at(&self, window: WindowHandle, position: PhysicalPoint) -> Option<PointerShape> {
        let index = self.overlay_index(window)?;
        let session = self.screen_tool.session.as_ref()?;
        let instance = session.overlays.get(index)?;
        if session.cues.closing().is_some() {
            return Some(PointerShape::Arrow);
        }
        let (dragged, under) = match &session.tool {
            ActiveTool::Snap(tool) => (tool.dragged_grip_shape(), tool.grip_shape_at(instance.desktop_point(position), instance.dpi)),
            _ => (None, None),
        };
        let on_bar = instance.bar.holds_press() || instance.bar.on_bar(instance.surface.to_bar_local(position));
        Some(match overlay_cursor(CursorFacts { on_bar, dragged, under }) {
            OverlayCursor::Arrow => PointerShape::Arrow,
            OverlayCursor::Cross => PointerShape::Cross,
            OverlayCursor::Grip(GripShape::Move) => PointerShape::Move,
            OverlayCursor::Grip(GripShape::Horizontal) => PointerShape::ResizeHorizontal,
            OverlayCursor::Grip(GripShape::Vertical) => PointerShape::ResizeVertical,
            OverlayCursor::Grip(GripShape::NwSe) => PointerShape::ResizeNwSe,
            OverlayCursor::Grip(GripShape::NeSw) => PointerShape::ResizeNeSw,
        })
    }

    /// The overlay `window` is, by its place.
    pub(super) fn overlay_index(&self, window: WindowHandle) -> Option<usize> {
        let session = self.screen_tool.session.as_ref()?;
        session.overlays.iter().position(|overlay| overlay.handle == window)
    }

    /// The overlay the tool's marks are on: Hexspan's measurement screen, or
    /// the one its guides cross.
    pub(super) fn marked_overlay(&self) -> Option<usize> {
        let session = self.screen_tool.session.as_ref()?;
        let ActiveTool::Span(tool) = &session.tool else {
            return None;
        };
        let screens = || session.overlays.iter().map(OverlayInstance::screen);
        let guides = || tool.guides_at().and_then(|at| screens().find(|screen| screen.contains(at)));
        let screen = tool.shown().map(|shown| shown.screen).or_else(guides)?;
        screens().position(|candidate| candidate == screen)
    }

    /// The overlay the loupe is on while it shows: the one its centre is on.
    pub(super) fn loupe_overlay(&self) -> Option<usize> {
        let session = self.screen_tool.session.as_ref().filter(|session| session.loupe.shown())?;
        let centre = loupe_at(&session.tool, session.pointer)?;
        session.overlays.iter().position(|overlay| overlay.screen().contains(centre))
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
        self.restore_snap_chip_thumbnail();
        self.redraw_record_chrome();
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
