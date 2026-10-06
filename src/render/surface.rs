//! The per-window composition target and the single-frame draw entry point. A
//! window has no redirection surface, so it shows exactly what its visual holds:
//! a new composition surface (for a new size, scale, opacity, or device) is
//! staged, drawn, and only then made the visual's content, in the same commit
//! as its first frame. Each frame re-asserts the shared device context's state,
//! clears per the surface's opacity, then hands a `RenderContext` (logical DIP
//! coordinates, backed by the shared text core) to whatever draws the content.

// -- Windows Imports --
use windows::Win32::Foundation::POINT;
use windows::Win32::Graphics::Direct2D::Common::{
    D2D_RECT_F, D2D1_ALPHA_MODE, D2D1_ALPHA_MODE_IGNORE, D2D1_ALPHA_MODE_PREMULTIPLIED,
    D2D1_COLOR_F, D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_ANTIALIAS_MODE_ALIASED, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
    D2D1_BITMAP_OPTIONS_CANNOT_DRAW, D2D1_BITMAP_OPTIONS_TARGET, D2D1_BITMAP_PROPERTIES1,
    D2D1_DRAW_TEXT_OPTIONS_NONE, D2D1_TEXT_ANTIALIAS_MODE_CLEARTYPE,
    D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE, ID2D1DeviceContext,
};
use windows::Win32::Graphics::DirectComposition::{
    IDCompositionDevice, IDCompositionSurface, IDCompositionTarget, IDCompositionVisual,
};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_ALPHA_MODE, DXGI_ALPHA_MODE_IGNORE, DXGI_ALPHA_MODE_PREMULTIPLIED,
    DXGI_FORMAT_B8G8R8A8_UNORM,
};
use windows::Win32::Graphics::Dxgi::IDXGISurface;
use windows_numerics::Vector2;

// -- Crate Imports --
use super::Error;
use super::color::Color;
use super::device::{RenderDevice, hresult_code};
use super::geometry::{DpiScale, LogicalPoint, LogicalRect, LogicalSize};
use super::opacity::{OpacitySettings, SurfaceOpacity};
use super::text::{TextAlignment, TextCore, TextStyle};
use crate::platform::{PhysicalPoint, PhysicalSize, WindowHandle};

/// The Direct2D color a `Color` draws as, channel for channel.
const fn to_direct2d_color(color: Color) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: color.red,
        g: color.green,
        b: color.blue,
        a: color.alpha,
    }
}

// ===================
//  The alpha modes an opacity's settings translate to. The composition surface
//  and the Direct2D target always agree.
// ===================
fn composition_alpha_mode(settings: OpacitySettings) -> DXGI_ALPHA_MODE {
    if settings.premultiplied_alpha {
        DXGI_ALPHA_MODE_PREMULTIPLIED
    } else {
        DXGI_ALPHA_MODE_IGNORE
    }
}

fn target_alpha_mode(settings: OpacitySettings) -> D2D1_ALPHA_MODE {
    if settings.premultiplied_alpha {
        D2D1_ALPHA_MODE_PREMULTIPLIED
    } else {
        D2D1_ALPHA_MODE_IGNORE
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
    /// antialiasing, and primitive antialiasing are set on every frame. An opaque
    /// surface clears to `background`; a translucent one clears to nothing. A
    /// failed frame leaves a staged surface staged for the next draw.
    pub fn draw(
        &mut self,
        text_core: &TextCore,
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
        let dxgi_surface: IDXGISurface = unsafe { surface.BeginDraw(None, &mut offset) }
            .map_err(|error| Error::DrawFailed(hresult_code(&error)))?;

        let properties = D2D1_BITMAP_PROPERTIES1 {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: target_alpha_mode(settings),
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
        };
        let bitmap = match bitmap {
            Ok(bitmap) => bitmap,
            Err(error) => {
                // SAFETY: closes the surface update opened above.
                unsafe {
                    let _ = surface.EndDraw();
                }
                return Err(Error::DrawFailed(hresult_code(&error)));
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
        let clear = to_direct2d_color(if settings.transparent_clear {
            Color::TRANSPARENT
        } else {
            background
        });
        let text_antialias = if settings.grayscale_text {
            D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE
        } else {
            D2D1_TEXT_ANTIALIAS_MODE_CLEARTYPE
        };

        // SAFETY: a complete draw cycle on the bound target. The DPI and both
        // antialias modes are set before anything draws, unconditionally, since
        // whatever the previous surface set on the shared context would
        // otherwise carry over. The clip restricts drawing to our (DIP-expressed)
        // region of the backing texture.
        let (end_result, paint_result) = unsafe {
            self.context.SetTarget(&bitmap);
            self.context.SetDpi(self.dpi as f32, self.dpi as f32);
            self.context.SetTextAntialiasMode(text_antialias);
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
            surface
                .EndDraw()
                .map_err(|error| Error::DrawFailed(hresult_code(&error)))?;
        }
        end_result.map_err(|error| Error::DrawFailed(hresult_code(&error)))?;
        paint_result?;

        if let Some(staged) = &self.staged {
            // SAFETY: valid handles; the drawn surface becomes the visual's
            // content, committed below together with its frame.
            unsafe {
                self.visual
                    .SetContent(staged)
                    .map_err(|error| Error::DrawFailed(hresult_code(&error)))?;
            }
        }
        // SAFETY: presents the composited frame.
        unsafe {
            self.composition_device
                .Commit()
                .map_err(|error| Error::DrawFailed(hresult_code(&error)))?;
        }
        if let Some(staged) = self.staged.take() {
            self.shown = Some(staged);
        }
        Ok(())
    }
}

/// Bind a new composition target to `window` with an empty root visual,
/// committed. An empty visual composes as nothing, so the window shows nothing
/// until a surface's first frame gives the visual content.
fn compose_window(
    composition_device: &IDCompositionDevice,
    window: WindowHandle,
) -> Result<(IDCompositionTarget, IDCompositionVisual), Error> {
    // SAFETY: a valid HWND from `platform`; the composition device was
    // created on this thread and the visual tree is wired below.
    let target = unsafe { composition_device.CreateTargetForHwnd(window.hwnd(), true) }
        .map_err(|error| Error::CompositionInitializationFailed(hresult_code(&error)))?;
    let visual = unsafe { composition_device.CreateVisual() }
        .map_err(|error| Error::CompositionInitializationFailed(hresult_code(&error)))?;

    // SAFETY: both handles are valid; this roots the visual and commits it.
    unsafe {
        target
            .SetRoot(&visual)
            .map_err(|error| Error::SurfaceCreationFailed(hresult_code(&error)))?;
        composition_device
            .Commit()
            .map_err(|error| Error::SurfaceCreationFailed(hresult_code(&error)))?;
    }
    Ok((target, visual))
}

/// Create a composition surface of the given physical size, with the alpha its
/// opacity calls for.
fn create_composition_surface(
    composition_device: &IDCompositionDevice,
    physical_size: PhysicalSize,
    opacity: SurfaceOpacity,
) -> Result<IDCompositionSurface, Error> {
    // SAFETY: a valid composition device; a BGRA surface is requested.
    unsafe {
        composition_device.CreateSurface(
            physical_size.width,
            physical_size.height,
            DXGI_FORMAT_B8G8R8A8_UNORM,
            composition_alpha_mode(opacity.settings()),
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
