//! One frame drawn into one composition surface: the window's base surface or
//! a painted layer's. The device context is shared by every surface, so its
//! DPI, text antialiasing, text rendering parameters and primitive
//! antialiasing are set on every frame; the frame clears per the opacity, then
//! a `RenderContext` in logical DIPs is handed to whatever draws. The atlas
//! offset the compositor hands back is folded into the context's origin, and
//! so is a layer's place in its window, so a layer draws in window
//! coordinates.

// -- Windows Imports --
use windows::Win32::Foundation::POINT;
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Direct2D::{
    D2D1_ANTIALIAS_MODE_ALIASED, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, ID2D1DeviceContext,
};
use windows::Win32::Graphics::DirectComposition::IDCompositionSurface;
use windows::Win32::Graphics::Dxgi::IDXGISurface;

// -- Crate Imports --
use super::Error;
use super::color::Color;
use super::composition::{clear_color, create_target_bitmap, text_antialias_mode};
use super::device::RenderDevice;
use super::geometry::{DpiScale, LogicalPoint, LogicalSize};
use super::opacity::SurfaceOpacity;
use super::render_context::{RenderContext, draw_error, to_direct2d_color};
use crate::platform::PhysicalSize;

/// What a frame draws into and how.
pub(super) struct FrameTarget<'a> {
    pub(super) surface: &'a IDCompositionSurface,
    pub(super) physical_size: PhysicalSize,
    pub(super) dpi: u32,
    pub(super) opacity: SurfaceOpacity,
    /// Where the surface's top-left sits in its window, in DIPs: zero for the
    /// base surface, the layer's place for a layer.
    pub(super) window_origin: LogicalPoint,
}

/// Draw one frame into `target`. A failed frame leaves the surface as it was.
pub(super) fn draw_frame(
    context: &ID2D1DeviceContext,
    render_device: &RenderDevice,
    target: FrameTarget<'_>,
    background: Color,
    paint: impl FnOnce(&mut RenderContext<'_>) -> Result<(), Error>,
) -> Result<(), Error> {
    let settings = target.opacity.settings();
    let mut offset = POINT::default();
    // SAFETY: BeginDraw yields the backing DXGI surface and our offset into
    // its (possibly atlased) texture; we draw only within that offset.
    let dxgi_surface: IDXGISurface =
        unsafe { target.surface.BeginDraw(None, &mut offset) }.map_err(draw_error)?;

    let bitmap = match create_target_bitmap(context, &dxgi_surface, settings, target.dpi) {
        Ok(bitmap) => bitmap,
        Err(error) => {
            // SAFETY: closes the surface update opened above.
            unsafe {
                let _ = target.surface.EndDraw();
            }
            return Err(error);
        }
    };

    // The atlas offset and the size are physical; convert to DIPs once,
    // because all drawing below happens in DIPs (context DPI = monitor DPI).
    let scale = DpiScale::from_dots_per_inch(target.dpi);
    let atlas_origin = LogicalPoint {
        x: scale.physical_to_logical(offset.x),
        y: scale.physical_to_logical(offset.y),
    };
    let size = LogicalSize {
        width: scale.physical_to_logical(target.physical_size.width as i32),
        height: scale.physical_to_logical(target.physical_size.height as i32),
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
        context.SetTarget(&bitmap);
        context.SetDpi(target.dpi as f32, target.dpi as f32);
        context.SetTextAntialiasMode(text_antialias);
        context.SetTextRenderingParams(rendering_params);
        context.SetAntialiasMode(D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
        context.BeginDraw();
        let clip = D2D_RECT_F {
            left: atlas_origin.x,
            top: atlas_origin.y,
            right: atlas_origin.x + size.width,
            bottom: atlas_origin.y + size.height,
        };
        context.PushAxisAlignedClip(&clip, D2D1_ANTIALIAS_MODE_ALIASED);
        context.Clear(Some(&clear as *const _));
        let mut render_context = RenderContext {
            context,
            device: render_device,
            target: &bitmap,
            bar_origin: LogicalPoint {
                x: atlas_origin.x - target.window_origin.x,
                y: atlas_origin.y - target.window_origin.y,
            },
            bar_size: size,
            scale,
            frame_clip: clip,
            clips: Vec::new(),
            loading: Vec::new(),
        };
        let paint_result = paint(&mut render_context);
        context.PopAxisAlignedClip();
        let end_result = context.EndDraw(None, None);
        context.SetTarget(None);
        (end_result, paint_result)
    };

    // SAFETY: closes the surface update regardless of the draw outcome.
    unsafe {
        target.surface.EndDraw().map_err(draw_error)?;
    }
    end_result.map_err(draw_error)?;
    paint_result
}
