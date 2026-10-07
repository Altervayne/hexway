//! The composition plumbing under a window surface: binding a window to a
//! composition target and visual, creating composition surfaces with the
//! alpha an opacity calls for, and the Direct2D bitmap a frame draws into.
//! The composition surface and the Direct2D target always agree on alpha.

// -- Windows Imports --
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE, D2D1_ALPHA_MODE_IGNORE, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_BITMAP_OPTIONS_CANNOT_DRAW, D2D1_BITMAP_OPTIONS_TARGET, D2D1_BITMAP_PROPERTIES1,
    D2D1_TEXT_ANTIALIAS_MODE, D2D1_TEXT_ANTIALIAS_MODE_CLEARTYPE,
    D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE, ID2D1Bitmap1, ID2D1DeviceContext,
};
use windows::Win32::Graphics::DirectComposition::{
    IDCompositionDevice, IDCompositionSurface, IDCompositionTarget, IDCompositionVisual,
};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_ALPHA_MODE, DXGI_ALPHA_MODE_IGNORE, DXGI_ALPHA_MODE_PREMULTIPLIED,
    DXGI_FORMAT_B8G8R8A8_UNORM,
};
use windows::Win32::Graphics::Dxgi::IDXGISurface;

// -- Crate Imports --
use super::Error;
use super::color::Color;
use super::device::hresult_code;
use super::opacity::{OpacitySettings, SurfaceOpacity};
use super::presence::PresenceObjects;
use crate::platform::{PhysicalSize, WindowHandle};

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

/// The frame's clear: the background on an opaque surface, nothing on a
/// translucent one.
pub(super) fn clear_color(settings: OpacitySettings, background: Color) -> Color {
    if settings.transparent_clear {
        Color::TRANSPARENT
    } else {
        background
    }
}

/// Grayscale text on a translucent surface; ClearType needs an opaque
/// background under every glyph.
pub(super) fn text_antialias_mode(settings: OpacitySettings) -> D2D1_TEXT_ANTIALIAS_MODE {
    if settings.grayscale_text {
        D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE
    } else {
        D2D1_TEXT_ANTIALIAS_MODE_CLEARTYPE
    }
}

fn target_alpha_mode(settings: OpacitySettings) -> D2D1_ALPHA_MODE {
    if settings.premultiplied_alpha {
        D2D1_ALPHA_MODE_PREMULTIPLIED
    } else {
        D2D1_ALPHA_MODE_IGNORE
    }
}

/// The Direct2D bitmap a frame draws into, over the composition surface's
/// DXGI surface, at the frame's DPI and with the opacity's alpha.
pub(super) fn create_target_bitmap(
    context: &ID2D1DeviceContext,
    dxgi_surface: &IDXGISurface,
    settings: OpacitySettings,
    dpi: u32,
) -> Result<ID2D1Bitmap1, Error> {
    let properties = D2D1_BITMAP_PROPERTIES1 {
        pixelFormat: D2D1_PIXEL_FORMAT {
            format: DXGI_FORMAT_B8G8R8A8_UNORM,
            alphaMode: target_alpha_mode(settings),
        },
        // Reconcile the bitmap DPI with the context DPI the frame sets, so
        // logical coordinates scale to physical pixels exactly once.
        dpiX: dpi as f32,
        dpiY: dpi as f32,
        bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
        ..Default::default()
    };
    // SAFETY: the DXGI surface is a valid D2D render target.
    unsafe { context.CreateBitmapFromDxgiSurface(dxgi_surface, Some(&properties as *const _)) }
        .map_err(|error| Error::DrawFailed(hresult_code(&error)))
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
pub(super) fn create_composition_surface(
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

/// The visual tree under a window: its target, a root visual carrying the
/// window's presence (shown or hidden), and the base visual under it that
/// holds the base surface.
pub(super) fn build_tree(
    composition_device: &IDCompositionDevice,
    window: WindowHandle,
    visible: bool,
) -> Result<(IDCompositionTarget, IDCompositionVisual, IDCompositionVisual, PresenceObjects), Error>
{
    let (target, root) = compose_window(composition_device, window)?;
    let presence = PresenceObjects::attach(composition_device, &root, visible)?;
    // SAFETY: a fresh visual of the same device, the root's only child.
    let base = unsafe {
        let base = composition_device
            .CreateVisual()
            .map_err(|error| Error::CompositionInitializationFailed(hresult_code(&error)))?;
        root.AddVisual(&base, false, None)
            .map_err(|error| Error::CompositionInitializationFailed(hresult_code(&error)))?;
        base
    };
    Ok((target, root, base, presence))
}
