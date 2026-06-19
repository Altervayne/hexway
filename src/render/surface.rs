//! The per-window composition target and the single-frame draw entry point. Each
//! frame clears to the brand dark background, then hands a `RenderContext` to
//! whatever draws the bar's content (the bar and its widgets).

// -- Windows Imports --
use windows::Win32::Foundation::POINT;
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
use windows::Win32::Graphics::DirectWrite::{DWRITE_MEASURING_MODE_NATURAL, IDWriteTextFormat};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_ALPHA_MODE_IGNORE, DXGI_FORMAT_B8G8R8A8_UNORM};
use windows::Win32::Graphics::Dxgi::IDXGISurface;

// -- Crate Imports --
use super::Error;
use super::device::hresult_code;
use crate::platform::WindowHandle;

// ===================
//  Brand dark background — warm charcoal #15120E (sRGB), written to a UNORM
//  target so the 8-bit channel values land exactly.
// ===================
const BRAND_DARK_BACKGROUND: D2D1_COLOR_F = D2D1_COLOR_F {
    r: 0.082_352_94,
    g: 0.070_588_24,
    b: 0.054_901_96,
    a: 1.0,
};

// #########
// # Color #
// #########

/// A straight-alpha color the layers above pass to drawing calls, so `ui` never
/// names a windows-rs color type. Components are sRGB in `0.0..=1.0`.
#[derive(Clone, Copy)]
pub struct Color {
    pub red: f32,
    pub green: f32,
    pub blue: f32,
    pub alpha: f32,
}

// #################
// # Window surface #
// #################

/// A window's composition target plus the surface it draws into. Holds cloned
/// COM references (device context, composition device, text format), so it is
/// self-contained for drawing once created.
pub struct WindowSurface {
    context: ID2D1DeviceContext,
    composition_device: IDCompositionDevice,
    text_format: IDWriteTextFormat,
    _target: IDCompositionTarget,
    _visual: IDCompositionVisual,
    surface: IDCompositionSurface,
    width: u32,
    height: u32,
}

impl WindowSurface {
    pub(super) fn new(
        context: &ID2D1DeviceContext,
        composition_device: &IDCompositionDevice,
        text_format: &IDWriteTextFormat,
        window: WindowHandle,
        width: u32,
        height: u32,
    ) -> Result<WindowSurface, Error> {
        // SAFETY: a valid HWND from `platform`; the composition device was
        // created on this thread and the visual tree is wired below.
        let target = unsafe { composition_device.CreateTargetForHwnd(window.hwnd(), true) }
            .map_err(|error| Error::CompositionInitializationFailed(hresult_code(&error)))?;
        let visual = unsafe { composition_device.CreateVisual() }
            .map_err(|error| Error::CompositionInitializationFailed(hresult_code(&error)))?;
        let surface = unsafe {
            composition_device.CreateSurface(
                width,
                height,
                DXGI_FORMAT_B8G8R8A8_UNORM,
                DXGI_ALPHA_MODE_IGNORE,
            )
        }
        .map_err(|error| Error::SurfaceCreationFailed(hresult_code(&error)))?;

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

        Ok(WindowSurface {
            context: context.clone(),
            composition_device: composition_device.clone(),
            text_format: text_format.clone(),
            _target: target,
            _visual: visual,
            surface,
            width,
            height,
        })
    }

    /// Draw one frame: clear to the brand dark background, then hand a
    /// `RenderContext` to `paint` for the bar's content.
    pub fn draw(
        &self,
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
            dpiX: 96.0,
            dpiY: 96.0,
            bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
            ..Default::default()
        };
        // SAFETY: the DXGI surface is a valid D2D render target.
        let bitmap = unsafe {
            self.context
                .CreateBitmapFromDxgiSurface(&dxgi_surface, Some(&properties as *const _))
        }
        .map_err(|error| Error::DrawFailed(hresult_code(&error)))?;

        // SAFETY: a complete draw cycle on the bound target. The clip restricts
        // drawing (and the clear) to our region of the backing texture.
        let (end_result, paint_result) = unsafe {
            self.context.SetTarget(&bitmap);
            self.context.BeginDraw();
            let clip = D2D_RECT_F {
                left: offset.x as f32,
                top: offset.y as f32,
                right: (offset.x + self.width as i32) as f32,
                bottom: (offset.y + self.height as i32) as f32,
            };
            self.context
                .PushAxisAlignedClip(&clip, D2D1_ANTIALIAS_MODE_ALIASED);
            self.context.Clear(Some(&BRAND_DARK_BACKGROUND as *const _));
            let mut render_context = RenderContext {
                context: &self.context,
                text_format: &self.text_format,
                offset,
                width: self.width,
                height: self.height,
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

// #################
// # Render context #
// #################

/// The drawing handle a widget receives inside a frame. Offers safe drawing over
/// the device context, so `ui` never touches windows-rs. `offset`/`width`/
/// `height` describe this bar's region within the backing texture.
pub struct RenderContext<'frame> {
    context: &'frame ID2D1DeviceContext,
    text_format: &'frame IDWriteTextFormat,
    offset: POINT,
    width: u32,
    height: u32,
}

impl RenderContext<'_> {
    /// Draw `text` in `color`, centered within the bar (the M0 text path; the
    /// M1 layout core replaces this with positioned zones).
    pub fn draw_text(&mut self, text: &str, color: Color) -> Result<(), Error> {
        let fill = D2D1_COLOR_F {
            r: color.red,
            g: color.green,
            b: color.blue,
            a: color.alpha,
        };
        // SAFETY: a solid brush on the bound device context.
        let brush = unsafe { self.context.CreateSolidColorBrush(&fill, None) }
            .map_err(|error| Error::DrawFailed(hresult_code(&error)))?;

        let layout = D2D_RECT_F {
            left: self.offset.x as f32,
            top: self.offset.y as f32,
            right: (self.offset.x + self.width as i32) as f32,
            bottom: (self.offset.y + self.height as i32) as f32,
        };
        let encoded: Vec<u16> = text.encode_utf16().collect();
        // SAFETY: draws within the clipped target using the shared text format.
        unsafe {
            self.context.DrawText(
                &encoded,
                self.text_format,
                &layout,
                &brush,
                D2D1_DRAW_TEXT_OPTIONS_NONE,
                DWRITE_MEASURING_MODE_NATURAL,
            );
        }
        Ok(())
    }
}
