//! The per-window composition target and the frame entry points. A window has
//! no redirection surface, so it shows exactly what its visuals hold: a root
//! visual carrying the window's presence (opacity and offset), the base visual
//! holding the base surface, and the layers above it. A new base surface (for a
//! new size, scale, opacity, or device) is staged, drawn, and only then made the
//! base visual's content, in the same commit as its first frame; layer changes
//! made in a frame land in that same commit, and so does a crossfade's start.

// -- Windows Imports --
use windows::Win32::Graphics::Direct2D::ID2D1DeviceContext;
use windows::Win32::Graphics::DirectComposition::{
    IDCompositionDevice, IDCompositionSurface, IDCompositionTarget, IDCompositionVisual,
};

// -- Crate Imports --
use super::Error;
use super::color::Color;
use super::composition::{build_tree, create_composition_surface};
use super::crossfade::SurfaceCrossfade;
use super::device::RenderDevice;
use super::frame::{FrameTarget, draw_frame};
use super::geometry::{DpiScale, LogicalPoint};
use super::layers::{LayerFrame, LayerPainter, LayerTree, MotionScale};
use super::opacity::SurfaceOpacity;
use super::presence::PresenceObjects;
use super::render_context::{RenderContext, draw_error};
use crate::platform::{PhysicalPoint, PhysicalSize, WindowHandle};

// ##################
// # Window surface #
// ##################

/// A window's composition target, its visual tree, and the surface its base
/// content draws into. Holds cloned COM references (device context,
/// composition device), so it is self-contained for compositing; the shared
/// device is threaded in at draw time. Sized in physical pixels; drawing is in
/// logical DIPs, scaled by the stored DPI.
pub struct WindowSurface {
    context: ID2D1DeviceContext,
    pub(super) composition_device: IDCompositionDevice,
    /// Held only to keep the window composed. Optional so `rebind` can release
    /// it before the replacement is created.
    _target: Option<IDCompositionTarget>,
    root: IDCompositionVisual,
    pub(super) base: IDCompositionVisual,
    pub(super) presence: PresenceObjects,
    layers: LayerTree,
    /// The surface on screen; `None` until a first frame shows one.
    pub(super) shown: Option<IDCompositionSurface>,
    /// A surface waiting for its first frame. The next draw draws into it and
    /// puts it on screen in the same commit; until then the window keeps
    /// showing what it showed.
    pub(super) staged: Option<IDCompositionSurface>,
    pub(super) opacity: SurfaceOpacity,
    pub(super) crossfade: SurfaceCrossfade,
    window: WindowHandle,
    physical_width: u32,
    physical_height: u32,
    pub(super) dpi: u32,
}

impl WindowSurface {
    pub(super) fn new(
        context: &ID2D1DeviceContext,
        composition_device: &IDCompositionDevice,
        window: WindowHandle,
        physical_size: PhysicalSize,
        dpi: u32,
        opacity: SurfaceOpacity,
    ) -> Result<WindowSurface, Error> {
        let (target, root, base, presence) = build_tree(composition_device, window, true)?;
        let staged = create_composition_surface(composition_device, physical_size, opacity)?;
        Ok(WindowSurface {
            context: context.clone(),
            composition_device: composition_device.clone(),
            _target: Some(target),
            root,
            base,
            presence,
            layers: LayerTree::default(),
            shown: None,
            staged: Some(staged),
            opacity,
            crossfade: SurfaceCrossfade::default(),
            window,
            physical_width: physical_size.width,
            physical_height: physical_size.height,
            dpi,
        })
    }

    /// Move this surface onto `render_device` after the old device was lost:
    /// a new target and visuals, no layers (the next scene rebuilds them, with
    /// no motion), the presence the window had, and a staged surface sized
    /// from the live window rather than the stored size, which a resize that
    /// failed meanwhile left stale, and the DPI reset to the window's. The
    /// window shows nothing until the next draw; a crossfade under way goes
    /// with the old device, and the new one asks none.
    pub fn rebind(&mut self, render_device: &RenderDevice) -> Result<(), Error> {
        // A window holds one composition target at a time: creating the new one
        // while the old one lives fails, so the old one is released first. The
        // release is committed on the old device like any other composition
        // change; a lost device refuses the commit, which changes nothing.
        self._target = None;
        // SAFETY: a commit on the composition device this surface was built on.
        unsafe {
            let _ = self.composition_device.Commit();
        }

        let bounds = self.window.screen_bounds();
        let physical_size = PhysicalSize {
            width: bounds.width().max(1) as u32,
            height: bounds.height().max(1) as u32,
        };
        let composition_device = render_device.composition_device();
        let visible = self.presence.is_visible();
        let (target, root, base, presence) = build_tree(composition_device, self.window, visible)?;
        let staged = create_composition_surface(composition_device, physical_size, self.opacity)?;

        self.context = render_device.device_context().clone();
        self.composition_device = composition_device.clone();
        self._target = Some(target);
        self.root = root;
        self.base = base;
        self.presence = presence;
        self.layers = LayerTree::default();
        self.shown = None;
        self.staged = Some(staged);
        self.crossfade = SurfaceCrossfade::default();
        self.physical_width = physical_size.width;
        self.physical_height = physical_size.height;
        self.dpi = self.window.dpi();
        Ok(())
    }

    /// Stage a surface at a new physical size and DPI (after a resize or DPI
    /// change). The size and scale apply at once, so pointer input already maps
    /// at the new scale; the surface shows with its first frame.
    pub fn resize(&mut self, physical_size: PhysicalSize, dpi: u32) -> Result<(), Error> {
        // A zero dimension (e.g. a transient minimize) has nothing to draw.
        if physical_size.width == 0 || physical_size.height == 0 {
            return Ok(());
        }
        self.staged = Some(create_composition_surface(
            &self.composition_device,
            physical_size,
            self.opacity,
        )?);
        self.physical_width = physical_size.width;
        self.physical_height = physical_size.height;
        self.dpi = dpi;
        Ok(())
    }

    /// Switch between opaque and translucent: a surface with the new alpha is
    /// staged at the current size, and shows with its first frame.
    pub fn set_opacity(&mut self, opacity: SurfaceOpacity) -> Result<(), Error> {
        if opacity == self.opacity {
            return Ok(());
        }
        let (_, physical_size) = self.scale_and_size();
        // The opacity changes only with a surface to carry it, so a failure
        // leaves the surface as it was.
        self.staged = Some(create_composition_surface(
            &self.composition_device,
            physical_size,
            opacity,
        )?);
        self.opacity = opacity;
        Ok(())
    }

    /// Convert a pointer position in physical client pixels to window-local
    /// logical DIPs, the exact inverse of the scaling a frame draws with. It
    /// divides by the surface's stored DPI and adds nothing else.
    ///
    /// It must NOT add the atlas offset, even though a frame does. A frame
    /// offsets by the compositor's atlas position because it writes into a
    /// possibly-atlased backing texture; the OS delivers cursor coordinates in
    /// already-composited client space, where that offset is resolved away.
    /// That offset is usually `(0, 0)`, so adding it here would pass every test
    /// until the compositor atlases the surface, then silently mis-hit every
    /// widget.
    pub fn to_bar_local(&self, point: PhysicalPoint) -> LogicalPoint {
        let scale = DpiScale::from_dots_per_inch(self.dpi);
        LogicalPoint {
            x: scale.physical_to_logical(point.x),
            y: scale.physical_to_logical(point.y),
        }
    }

    /// Draw one base frame and commit; a staged surface goes on screen in that
    /// same commit. The layers stay as they are. An opaque surface clears to
    /// `background`; a translucent one clears to nothing. A failed frame leaves
    /// a staged surface staged for the next draw.
    pub fn draw(
        &mut self,
        render_device: &RenderDevice,
        background: Color,
        paint: impl FnOnce(&mut RenderContext<'_>) -> Result<(), Error>,
    ) -> Result<(), Error> {
        self.draw_base(render_device, background, paint)?;
        self.commit()
    }

    /// Draw one base frame, then bring the layers in line with the scene the
    /// painter describes after it (painting the painted layers that need it),
    /// and commit them together.
    pub fn draw_with_layers(
        &mut self,
        render_device: &RenderDevice,
        background: Color,
        motion_scale: MotionScale,
        painter: &mut dyn LayerPainter,
    ) -> Result<(), Error> {
        self.draw_base(render_device, background, |context| painter.paint_base(context))?;
        let scene = painter.scene();
        let frame = LayerFrame {
            dpi: self.dpi,
            motion_scale,
        };
        self.layers.apply(
            render_device,
            &self.root,
            &self.base,
            &scene,
            frame,
            &mut |key, context| painter.paint_layer(key, context),
        )?;
        if let Some(settled) = painter.settled_scene() {
            self.layers.apply(
                render_device,
                &self.root,
                &self.base,
                &settled,
                frame,
                &mut |key, context| painter.paint_layer(key, context),
            )?;
        }
        self.commit()
    }

    /// Drop every layer, releasing its surface; the next scene builds them
    /// again. Lands with the next commit.
    pub fn release_layers(&mut self) -> Result<(), Error> {
        self.layers = LayerTree::default();
        // SAFETY: visuals of this surface's composition device.
        unsafe {
            self.root.RemoveAllVisuals().map_err(draw_error)?;
            self.root.AddVisual(&self.base, false, None).map_err(draw_error)
        }
    }

    /// The DPI its frames draw at, and its size in physical pixels.
    pub fn scale_and_size(&self) -> (u32, PhysicalSize) {
        (self.dpi, PhysicalSize { width: self.physical_width, height: self.physical_height })
    }

    /// Commit every composition change made since the last commit.
    pub fn commit(&self) -> Result<(), Error> {
        // SAFETY: presents the composited changes of this device.
        unsafe { self.composition_device.Commit().map_err(draw_error) }
    }

    /// Draw into the staged surface when there is one, else into the shown
    /// one, and make a staged one the base visual's content.
    fn draw_base(
        &mut self,
        render_device: &RenderDevice,
        background: Color,
        paint: impl FnOnce(&mut RenderContext<'_>) -> Result<(), Error>,
    ) -> Result<(), Error> {
        self.take_crossfade(render_device)?;
        let Some(surface) = self.staged.as_ref().or(self.shown.as_ref()).cloned() else {
            return Ok(());
        };
        let target = FrameTarget {
            surface: &surface,
            physical_size: self.scale_and_size().1,
            dpi: self.dpi,
            opacity: self.opacity,
            window_origin: LogicalPoint { x: 0.0, y: 0.0 },
        };
        draw_frame(&self.context, render_device, target, background, paint)?;
        if let Some(staged) = self.staged.take() {
            // SAFETY: valid handles; the drawn surface becomes the base
            // visual's content, committed with its frame.
            unsafe {
                self.base.SetContent(&staged).map_err(draw_error)?;
            }
            self.shown = Some(staged);
            self.crossfade.shown_size = Some(self.scale_and_size().1);
        }
        Ok(())
    }
}
