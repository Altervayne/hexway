//! The per-window composition target and the single-frame draw entry point. A
//! window has no redirection surface, so it shows exactly what its visual holds:
//! a new composition surface (for a new size, scale, opacity, or device) is
//! staged, drawn, and only then made the visual's content, in the same commit
//! as its first frame. Each frame re-asserts the shared device context's state,
//! clears per the surface's opacity, then hands a `RenderContext` (logical DIP
//! coordinates, backed by the shared device) to whatever draws the content.

// -- Windows Imports --
use windows::Win32::Foundation::POINT;
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Direct2D::{
    D2D1_ANTIALIAS_MODE_ALIASED, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, ID2D1DeviceContext,
};
use windows::Win32::Graphics::DirectComposition::{
    IDCompositionDevice, IDCompositionSurface, IDCompositionTarget, IDCompositionVisual,
};
use windows::Win32::Graphics::Dxgi::IDXGISurface;

// -- Crate Imports --
use super::Error;
use super::color::Color;
use super::composition::{
    clear_color, compose_window, create_composition_surface, create_target_bitmap,
    text_antialias_mode,
};
use super::device::RenderDevice;
use super::geometry::{DpiScale, LogicalPoint, LogicalSize};
use super::opacity::SurfaceOpacity;
use super::render_context::{RenderContext, draw_error, to_direct2d_color};
use crate::platform::{PhysicalPoint, PhysicalSize, WindowHandle};

// ##################
// # Window surface #
// ##################

/// A window's composition target plus the surface it draws into. Holds cloned
/// COM references (device context, composition device), so it is self-contained
/// for compositing; the shared device is threaded in at draw time. Sized in
/// physical pixels; drawing is in logical DIPs, scaled by the stored monitor DPI.
pub struct WindowSurface {
    context: ID2D1DeviceContext,
    composition_device: IDCompositionDevice,
    /// Held only to keep the window composed. Optional so `rebind` can release
    /// it before the replacement is created.
    _target: Option<IDCompositionTarget>,
    visual: IDCompositionVisual,
    /// The surface on screen; `None` until a first frame shows one.
    shown: Option<IDCompositionSurface>,
    /// A surface waiting for its first frame. The next draw draws into it and
    /// puts it on screen in the same commit; until then the window keeps
    /// showing what it showed.
    staged: Option<IDCompositionSurface>,
    opacity: SurfaceOpacity,
    window: WindowHandle,
    physical_width: u32,
    physical_height: u32,
    dpi: u32,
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
        let (target, visual) = compose_window(composition_device, window)?;
        let staged = create_composition_surface(composition_device, physical_size, opacity)?;
        Ok(WindowSurface {
            context: context.clone(),
            composition_device: composition_device.clone(),
            _target: Some(target),
            visual,
            shown: None,
            staged: Some(staged),
            opacity,
            window,
            physical_width: physical_size.width,
            physical_height: physical_size.height,
            dpi,
        })
    }

    /// Move this surface onto `render_device` after the old device was lost:
    /// a new target and visual, and a staged surface sized from the live window
    /// rather than the stored size, which a resize that failed meanwhile left
    /// stale. The window shows nothing until the next draw.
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
        let (target, visual) = compose_window(composition_device, self.window)?;
        let staged = create_composition_surface(composition_device, physical_size, self.opacity)?;

        self.context = render_device.device_context().clone();
        self.composition_device = composition_device.clone();
        self._target = Some(target);
        self.visual = visual;
        self.shown = None;
        self.staged = Some(staged);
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
        let physical_size = PhysicalSize {
            width: self.physical_width,
            height: self.physical_height,
        };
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

    /// Convert a pointer position in physical client pixels to bar-local logical
    /// DIPs, the exact inverse of the `bar_size` scaling `draw` performs. It
    /// divides by the stored monitor DPI and adds nothing else.
    ///
    /// It must NOT add `bar_origin`, even though `draw` does. `draw` offsets by
    /// the compositor's atlas position because it writes into a possibly-atlased
    /// backing texture; the OS delivers cursor coordinates in already-composited
    /// client space, where that offset is resolved away. That offset is usually
    /// `(0, 0)`, so adding it here would pass every test until the compositor
    /// atlases the surface, then silently mis-hit every widget.
    pub fn to_bar_local(&self, point: PhysicalPoint) -> LogicalPoint {
        let scale = DpiScale::from_dots_per_inch(self.dpi);
        LogicalPoint {
            x: scale.physical_to_logical(point.x),
            y: scale.physical_to_logical(point.y),
        }
    }

    /// Draw one frame into the staged surface when there is one, else into the
    /// shown one, then commit; a staged surface goes on screen in that same
    /// commit. The device context is shared by every surface, so its DPI, text
    /// antialiasing, text rendering parameters, and primitive antialiasing are
    /// set on every frame. An opaque surface clears to `background`; a
    /// translucent one clears to nothing. A failed frame leaves a staged
    /// surface staged for the next draw.
    pub fn draw(
        &mut self,
        render_device: &RenderDevice,
        background: Color,
        paint: impl FnOnce(&mut RenderContext<'_>) -> Result<(), Error>,
    ) -> Result<(), Error> {
        let Some(surface) = self.staged.as_ref().or(self.shown.as_ref()).cloned() else {
            return Ok(());
        };
        let settings = self.opacity.settings();

        let mut offset = POINT::default();
        // SAFETY: BeginDraw yields the backing DXGI surface and our offset into
        // its (possibly atlased) texture; we draw only within that offset.
        let dxgi_surface: IDXGISurface =
            unsafe { surface.BeginDraw(None, &mut offset) }.map_err(draw_error)?;

        let bitmap = create_target_bitmap(&self.context, &dxgi_surface, settings, self.dpi);
        let bitmap = match bitmap {
            Ok(bitmap) => bitmap,
            Err(error) => {
                // SAFETY: closes the surface update opened above.
                unsafe {
                    let _ = surface.EndDraw();
                }
                return Err(error);
            }
        };

        // The atlas offset and the bar size are physical; convert to DIPs once,
        // because all drawing below happens in DIPs (context DPI = monitor DPI).
        let scale = DpiScale::from_dots_per_inch(self.dpi);
        let bar_origin = LogicalPoint {
            x: scale.physical_to_logical(offset.x),
            y: scale.physical_to_logical(offset.y),
        };
        let bar_size = LogicalSize {
            width: scale.physical_to_logical(self.physical_width as i32),
            height: scale.physical_to_logical(self.physical_height as i32),
        };
        let clear = to_direct2d_color(clear_color(settings, background));
        let text_antialias = text_antialias_mode(settings);
        let rendering_params = render_device
            .text_core()
            .rendering_params(settings.grayscale_text);

        // SAFETY: a complete draw cycle on the bound target. The DPI, both
        // antialias modes, and the text rendering parameters are set before
        // anything draws, unconditionally, since whatever the previous surface
        // set on the shared context would otherwise carry over. The clip
        // restricts drawing to our (DIP-expressed) region of the backing texture.
        let (end_result, paint_result) = unsafe {
            self.context.SetTarget(&bitmap);
            self.context.SetDpi(self.dpi as f32, self.dpi as f32);
            self.context.SetTextAntialiasMode(text_antialias);
            self.context.SetTextRenderingParams(rendering_params);
            self.context
                .SetAntialiasMode(D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
            self.context.BeginDraw();
            let clip = D2D_RECT_F {
                left: bar_origin.x,
                top: bar_origin.y,
                right: bar_origin.x + bar_size.width,
                bottom: bar_origin.y + bar_size.height,
            };
            self.context
                .PushAxisAlignedClip(&clip, D2D1_ANTIALIAS_MODE_ALIASED);
            self.context.Clear(Some(&clear as *const _));
            let mut render_context = RenderContext {
                context: &self.context,
                device: render_device,
                target: &bitmap,
                bar_origin,
                bar_size,
                scale,
                frame_clip: clip,
                clip_depth: 0,
            };
            let paint_result = paint(&mut render_context);
            self.context.PopAxisAlignedClip();
            let end_result = self.context.EndDraw(None, None);
            self.context.SetTarget(None);
            (end_result, paint_result)
        };

        // SAFETY: closes the surface update regardless of the draw outcome.
        unsafe {
            surface.EndDraw().map_err(draw_error)?;
        }
        end_result.map_err(draw_error)?;
        paint_result?;

        if let Some(staged) = &self.staged {
            // SAFETY: valid handles; the drawn surface becomes the visual's
            // content, committed below together with its frame.
            unsafe {
                self.visual.SetContent(staged).map_err(draw_error)?;
            }
        }
        // SAFETY: presents the composited frame.
        unsafe {
            self.composition_device.Commit().map_err(draw_error)?;
        }
        if let Some(staged) = self.staged.take() {
            self.shown = Some(staged);
        }
        Ok(())
    }
}
