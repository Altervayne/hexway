//! The per-window composition target and the single-frame draw entry point. Each
//! frame sets the device context DPI to the surface's monitor DPI, clears to the
//! brand dark background, then hands a `RenderContext` (logical DIP coordinates,
//! backed by the shared text core) to whatever draws the bar's content.

// -- Windows Imports --
use windows::Win32::Foundation::POINT;
use windows_numerics::Vector2;
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_IGNORE, D2D1_COLOR_F, D2D1_PIXEL_FORMAT, D2D_RECT_F,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_ANTIALIAS_MODE_ALIASED, D2D1_BITMAP_OPTIONS_CANNOT_DRAW, D2D1_BITMAP_OPTIONS_TARGET,
    D2D1_BITMAP_PROPERTIES1, D2D1_DRAW_TEXT_OPTIONS_NONE, ID2D1DeviceContext,
};
use windows::Win32::Graphics::DirectComposition::{
    IDCompositionDevice, IDCompositionSurface, IDCompositionTarget, IDCompositionVisual,
};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_ALPHA_MODE_IGNORE, DXGI_FORMAT_B8G8R8A8_UNORM};
use windows::Win32::Graphics::Dxgi::IDXGISurface;

// -- Crate Imports --
use super::Error;
use super::color::Color;
use super::device::{RenderDevice, hresult_code};
use super::geometry::{DpiScale, LogicalPoint, LogicalRect, LogicalSize};
use super::text::{TextAlignment, TextCore, TextStyle};
use crate::platform::{PhysicalPoint, PhysicalSize, WindowHandle};

// ===================
//  Brand dark background: warm charcoal #15120E (sRGB), written to a UNORM
//  target so the 8-bit channel values land exactly.
// ===================
const BRAND_DARK_BACKGROUND: D2D1_COLOR_F = to_direct2d_color(Color::BACKGROUND);

/// The Direct2D color a `Color` draws as, channel for channel.
const fn to_direct2d_color(color: Color) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: color.red,
        g: color.green,
        b: color.blue,
        a: color.alpha,
    }
}

// ##################
// # Window surface #
// ##################

/// A window's composition target plus the surface it draws into. Holds cloned
/// COM references (device context, composition device), so it is self-contained
/// for compositing; the shared text core is threaded in at draw time. Sized in
/// physical pixels; drawing is in logical DIPs, scaled by the stored monitor DPI.
pub struct WindowSurface {
    context: ID2D1DeviceContext,
    composition_device: IDCompositionDevice,
    /// Held only to keep the window composed. Optional so `rebind` can release
    /// it before the replacement is created.
    _target: Option<IDCompositionTarget>,
    visual: IDCompositionVisual,
    surface: IDCompositionSurface,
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
    ) -> Result<WindowSurface, Error> {
        let (target, visual, surface) = compose_window(composition_device, window, physical_size)?;
        Ok(WindowSurface {
            context: context.clone(),
            composition_device: composition_device.clone(),
            _target: Some(target),
            visual,
            surface,
            window,
            physical_width: physical_size.width,
            physical_height: physical_size.height,
            dpi,
        })
    }

    /// Move this surface onto `render_device` after the old device was lost:
    /// a new target, visual, and surface, sized from the live window rather than
    /// the stored size, which a resize that failed meanwhile left stale.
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
        let (target, visual, surface) =
            compose_window(composition_device, self.window, physical_size)?;

        self.context = render_device.device_context().clone();
        self.composition_device = composition_device.clone();
        self._target = Some(target);
        self.visual = visual;
        self.surface = surface;
        self.physical_width = physical_size.width;
        self.physical_height = physical_size.height;
        self.dpi = self.window.dpi();
        Ok(())
    }

    /// Recreate the composition surface at a new physical size and DPI (after a
    /// resize or DPI change). The target and visual are reused; only the surface
    /// is replaced and re-set as the visual's content.
    pub fn resize(&mut self, physical_size: PhysicalSize, dpi: u32) -> Result<(), Error> {
        // A zero dimension (e.g. a transient minimize) has nothing to draw.
        if physical_size.width == 0 || physical_size.height == 0 {
            return Ok(());
        }

        let surface = create_composition_surface(&self.composition_device, physical_size)?;
        // SAFETY: valid handles; swap the visual's content to the new surface.
        unsafe {
            self.visual
                .SetContent(&surface)
                .map_err(|error| Error::SurfaceCreationFailed(hresult_code(&error)))?;
            self.composition_device
                .Commit()
                .map_err(|error| Error::SurfaceCreationFailed(hresult_code(&error)))?;
        }

        self.surface = surface;
        self.physical_width = physical_size.width;
        self.physical_height = physical_size.height;
        self.dpi = dpi;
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

    /// Draw one frame: set the context DPI, clear to the brand dark background,
    /// then hand a `RenderContext` to `paint` for the bar's content. The shared
    /// `text_core` backs all text drawing for the frame.
    pub fn draw(
        &self,
        text_core: &TextCore,
        paint: impl FnOnce(&mut RenderContext<'_>) -> Result<(), Error>,
    ) -> Result<(), Error> {
        let mut offset = POINT::default();
        // SAFETY: BeginDraw yields the backing DXGI surface and our offset into
        // its (possibly atlased) texture; we draw only within that offset.
        let dxgi_surface: IDXGISurface = unsafe { self.surface.BeginDraw(None, &mut offset) }
            .map_err(|error| Error::DrawFailed(hresult_code(&error)))?;

        let properties = D2D1_BITMAP_PROPERTIES1 {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_IGNORE,
            },
            // Reconcile the bitmap DPI with the context DPI set below, so logical
            // coordinates scale to physical pixels exactly once.
            dpiX: self.dpi as f32,
            dpiY: self.dpi as f32,
            bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
            ..Default::default()
        };
        // SAFETY: the DXGI surface is a valid D2D render target.
        let bitmap = unsafe {
            self.context
                .CreateBitmapFromDxgiSurface(&dxgi_surface, Some(&properties as *const _))
        }
        .map_err(|error| Error::DrawFailed(hresult_code(&error)))?;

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

        // SAFETY: a complete draw cycle on the bound target. SetDpi runs before
        // the clip/clear/draw so they are interpreted in DIPs; the clip restricts
        // drawing to our (DIP-expressed) region of the backing texture.
        let (end_result, paint_result) = unsafe {
            self.context.SetTarget(&bitmap);
            self.context.SetDpi(self.dpi as f32, self.dpi as f32);
            self.context.BeginDraw();
            let clip = D2D_RECT_F {
                left: bar_origin.x,
                top: bar_origin.y,
                right: bar_origin.x + bar_size.width,
                bottom: bar_origin.y + bar_size.height,
            };
            self.context
                .PushAxisAlignedClip(&clip, D2D1_ANTIALIAS_MODE_ALIASED);
            self.context.Clear(Some(&BRAND_DARK_BACKGROUND as *const _));
            let mut render_context = RenderContext {
                context: &self.context,
                text_core,
                bar_origin,
                bar_size,
            };
            let paint_result = paint(&mut render_context);
            self.context.PopAxisAlignedClip();
            let end_result = self.context.EndDraw(None, None);
            self.context.SetTarget(None);
            (end_result, paint_result)
        };

        // SAFETY: closes the surface update regardless of the draw outcome.
        unsafe {
            self.surface
                .EndDraw()
                .map_err(|error| Error::DrawFailed(hresult_code(&error)))?;
        }
        end_result.map_err(|error| Error::DrawFailed(hresult_code(&error)))?;
        paint_result?;

        // SAFETY: presents the composited frame.
        unsafe {
            self.composition_device
                .Commit()
                .map_err(|error| Error::DrawFailed(hresult_code(&error)))?;
        }
        Ok(())
    }
}

/// A window's composition target, its root visual, and the surface it shows.
type ComposedWindow = (
    IDCompositionTarget,
    IDCompositionVisual,
    IDCompositionSurface,
);

/// Bind a new composition target to `window` and give it a visual showing a new
/// surface of `physical_size`, committed.
fn compose_window(
    composition_device: &IDCompositionDevice,
    window: WindowHandle,
    physical_size: PhysicalSize,
) -> Result<ComposedWindow, Error> {
    // SAFETY: a valid HWND from `platform`; the composition device was
    // created on this thread and the visual tree is wired below.
    let target = unsafe { composition_device.CreateTargetForHwnd(window.hwnd(), true) }
        .map_err(|error| Error::CompositionInitializationFailed(hresult_code(&error)))?;
    let visual = unsafe { composition_device.CreateVisual() }
        .map_err(|error| Error::CompositionInitializationFailed(hresult_code(&error)))?;
    let surface = create_composition_surface(composition_device, physical_size)?;

    // SAFETY: all handles are valid; this builds and commits the visual tree.
    unsafe {
        visual
            .SetContent(&surface)
            .map_err(|error| Error::SurfaceCreationFailed(hresult_code(&error)))?;
        target
            .SetRoot(&visual)
            .map_err(|error| Error::SurfaceCreationFailed(hresult_code(&error)))?;
        composition_device
            .Commit()
            .map_err(|error| Error::SurfaceCreationFailed(hresult_code(&error)))?;
    }
    Ok((target, visual, surface))
}

/// Create a composition surface of the given physical size in the bar's format.
fn create_composition_surface(
    composition_device: &IDCompositionDevice,
    physical_size: PhysicalSize,
) -> Result<IDCompositionSurface, Error> {
    // SAFETY: a valid composition device; an opaque BGRA surface is requested.
    unsafe {
        composition_device.CreateSurface(
            physical_size.width,
            physical_size.height,
            DXGI_FORMAT_B8G8R8A8_UNORM,
            DXGI_ALPHA_MODE_IGNORE,
        )
    }
    .map_err(|error| Error::SurfaceCreationFailed(hresult_code(&error)))
}

// ##################
// # Render context #
// ##################

/// The drawing handle a widget receives inside a frame. Offers safe drawing over
/// the device context in **logical DIPs**, so `ui` never touches windows-rs.
/// `bar_origin` is this bar's atlas offset in DIPs; `bar_size` is its logical
/// size. Coordinates passed in are bar-local (origin `0,0` at the bar's start).
pub struct RenderContext<'frame> {
    context: &'frame ID2D1DeviceContext,
    text_core: &'frame TextCore,
    bar_origin: LogicalPoint,
    bar_size: LogicalSize,
}

impl RenderContext<'_> {
    /// The bar's logical drawable size (DIPs). Layout positions widgets within it.
    pub fn bar_size(&self) -> LogicalSize {
        self.bar_size
    }

    /// Draw `text` in `style`, aligned within `bounds` (bar-local DIPs), filled
    /// with `color`.
    pub fn draw_text(
        &mut self,
        text: &str,
        style: TextStyle,
        bounds: LogicalRect,
        color: Color,
        alignment: TextAlignment,
    ) -> Result<(), Error> {
        let fill = to_direct2d_color(color);
        // SAFETY: a solid brush on the bound device context.
        let brush = unsafe { self.context.CreateSolidColorBrush(&fill, None) }
            .map_err(|error| Error::DrawFailed(hresult_code(&error)))?;

        let bounds_size = LogicalSize {
            width: bounds.width(),
            height: bounds.height(),
        };
        let layout = self
            .text_core
            .create_draw_layout(text, style, bounds_size, alignment)?;

        // Translate bar-local bounds into atlas-DIP coordinates by the bar origin.
        let origin = Vector2 {
            X: self.bar_origin.x + bounds.left,
            Y: self.bar_origin.y + bounds.top,
        };
        // SAFETY: draws the configured layout within the clipped target.
        unsafe {
            self.context
                .DrawTextLayout(origin, &layout, &brush, D2D1_DRAW_TEXT_OPTIONS_NONE);
        }
        Ok(())
    }

    /// Fill `bounds` (bar-local DIPs) with a solid `color`. The bar's first
    /// non-text drawing primitive: panel backgrounds, the search row, and the
    /// selection highlight are all solid rectangles.
    pub fn fill_rect(&mut self, bounds: LogicalRect, color: Color) -> Result<(), Error> {
        let fill = to_direct2d_color(color);
        // SAFETY: a solid brush on the bound device context.
        let brush = unsafe { self.context.CreateSolidColorBrush(&fill, None) }
            .map_err(|error| Error::DrawFailed(hresult_code(&error)))?;

        // Translate bar-local bounds into atlas-DIP coordinates by the bar origin,
        // exactly as `draw_text` offsets its layout: the fill writes into the same
        // possibly-atlased backing texture, so it must carry the identical offset or
        // it mis-registers against the text under it once the compositor atlases.
        let rectangle = D2D_RECT_F {
            left: self.bar_origin.x + bounds.left,
            top: self.bar_origin.y + bounds.top,
            right: self.bar_origin.x + bounds.right,
            bottom: self.bar_origin.y + bounds.bottom,
        };
        // SAFETY: fills the rectangle within the clipped target.
        unsafe {
            self.context.FillRectangle(&rectangle, &brush);
        }
        Ok(())
    }

    /// Run `body` with drawing clipped to `bounds` (bar-local DIPs). The push and
    /// pop are paired here so a caller (the scrolling list viewport) cannot leave
    /// the clip stack unbalanced. The pop runs even when `body` errors.
    pub fn with_clip(
        &mut self,
        bounds: LogicalRect,
        body: impl FnOnce(&mut RenderContext<'_>) -> Result<(), Error>,
    ) -> Result<(), Error> {
        // Translate the clip into atlas-DIP coordinates by the bar origin, exactly
        // as the frame clip in `draw` does and as `fill_rect` translates its fill:
        // it clips the same possibly-atlased backing texture, so it must carry the
        // identical offset or it clips the wrong region once the compositor atlases.
        // ALIASED matches the frame clip so the two nest without a fractional seam.
        let clip = D2D_RECT_F {
            left: self.bar_origin.x + bounds.left,
            top: self.bar_origin.y + bounds.top,
            right: self.bar_origin.x + bounds.right,
            bottom: self.bar_origin.y + bounds.bottom,
        };
        // SAFETY: pushes a clip on the bound device context; balanced by the pop below.
        unsafe {
            self.context
                .PushAxisAlignedClip(&clip, D2D1_ANTIALIAS_MODE_ALIASED);
        }
        let body_result = body(self);
        // SAFETY: pops the clip unconditionally, even on a body error, so the
        // clip stack the frame path depends on stays balanced.
        unsafe {
            self.context.PopAxisAlignedClip();
        }
        body_result
    }
}
