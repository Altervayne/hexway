//! Drawing into pixels the CPU can read: a square at any DPI, such as the
//! settings window's icon (Windows wants an icon as a bitmap, and the icon is
//! the same drawing the window list shows, made by the same device), and the
//! draw cycle and readback the tiled pictures of `offscreen_tiles` share. A
//! frame draws into a target bitmap, is copied into one the CPU can map, and
//! comes back as premultiplied BGRA rows.

// -- Windows Imports --
use windows::Win32::Graphics::Direct2D::Common::{
    D2D_RECT_F, D2D_RECT_U, D2D_SIZE_U, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F,
    D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_ANTIALIAS_MODE_ALIASED, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
    D2D1_BITMAP_OPTIONS_CANNOT_DRAW, D2D1_BITMAP_OPTIONS_CPU_READ, D2D1_BITMAP_OPTIONS_TARGET,
    D2D1_BITMAP_PROPERTIES1, D2D1_MAP_OPTIONS_READ, D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE,
    ID2D1Bitmap1,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;

// -- Crate Imports --
use super::Error;
use super::device::RenderDevice;
use super::geometry::{DpiScale, LogicalPoint, LogicalSize};
use super::render_context::{RenderContext, draw_error};
use crate::platform::ImagePixels;

impl RenderDevice {
    /// Draw `paint` into a transparent square `side` pixels across at `dpi`,
    /// and read the pixels back.
    pub fn draw_pixels(
        &self,
        side: u32,
        dpi: u32,
        paint: impl FnOnce(&mut RenderContext<'_>) -> Result<(), Error>,
    ) -> Result<ImagePixels, Error> {
        self.draw_pixels_at((side, side), dpi, paint)
    }

    /// The same, `width` by `height` pixels.
    pub(crate) fn draw_pixels_at(
        &self,
        (width, height): (u32, u32),
        dpi: u32,
        paint: impl FnOnce(&mut RenderContext<'_>) -> Result<(), Error>,
    ) -> Result<ImagePixels, Error> {
        let (target, readable) = self.offscreen_bitmaps(width, height, dpi)?;
        let origin = LogicalPoint { x: 0.0, y: 0.0 };
        self.draw_offscreen(&target, dpi, origin, width, height, paint)?;
        let row = width as usize * 4;
        let mut bytes = vec![0; row * height as usize];
        read_back(&readable, &target, width, height, &mut bytes, row)?;
        ImagePixels::new(width, height, bytes).ok_or(Error::DrawFailed(0))
    }

    /// Two bitmaps `width` by `height` at `dpi`: one to draw into, one the
    /// CPU reads.
    pub(super) fn offscreen_bitmaps(
        &self,
        width: u32,
        height: u32,
        dpi: u32,
    ) -> Result<(ID2D1Bitmap1, ID2D1Bitmap1), Error> {
        let context = self.device_context();
        let size = D2D_SIZE_U { width, height };
        let properties = |options| D2D1_BITMAP_PROPERTIES1 {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: dpi as f32,
            dpiY: dpi as f32,
            bitmapOptions: options,
            ..Default::default()
        };
        // SAFETY: two bitmaps on the device context: one to draw into, one
        // the CPU reads.
        unsafe {
            let target = context
                .CreateBitmap(size, None, 0, &properties(D2D1_BITMAP_OPTIONS_TARGET))
                .map_err(draw_error)?;
            let readable = context
                .CreateBitmap(
                    size,
                    None,
                    0,
                    &properties(D2D1_BITMAP_OPTIONS_CPU_READ | D2D1_BITMAP_OPTIONS_CANNOT_DRAW),
                )
                .map_err(draw_error)?;
            Ok((target, readable))
        }
    }

    /// Draw `paint` into the top-left `width` by `height` pixels of `target`
    /// at `dpi`, cleared first, with the frame's origin at `origin` (DIPs):
    /// a negative origin draws a picture's region away from its corner.
    pub(super) fn draw_offscreen(
        &self,
        target: &ID2D1Bitmap1,
        dpi: u32,
        origin: LogicalPoint,
        width: u32,
        height: u32,
        paint: impl FnOnce(&mut RenderContext<'_>) -> Result<(), Error>,
    ) -> Result<(), Error> {
        let context = self.device_context();
        let scale = DpiScale::from_dots_per_inch(dpi);
        let extent = LogicalSize {
            width: scale.physical_to_logical(width as i32),
            height: scale.physical_to_logical(height as i32),
        };
        let clip = D2D_RECT_F {
            left: 0.0,
            top: 0.0,
            right: extent.width,
            bottom: extent.height,
        };
        let clear = D2D1_COLOR_F::default();
        // SAFETY: one complete draw cycle on a target of our own, with the
        // shared context's state set for it and the target released after.
        let (end_result, paint_result) = unsafe {
            context.SetTarget(target);
            context.SetDpi(dpi as f32, dpi as f32);
            context.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            context.SetAntialiasMode(D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
            context.BeginDraw();
            context.PushAxisAlignedClip(&clip, D2D1_ANTIALIAS_MODE_ALIASED);
            context.Clear(Some(&clear as *const _));
            let mut render_context = RenderContext {
                context,
                device: self,
                target,
                bar_origin: origin,
                bar_size: extent,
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
        end_result.map_err(draw_error)?;
        paint_result
    }
}

/// Copy the top-left `width` by `height` pixels of `target` through
/// `readable` into `destination`, whose rows lie `pitch` bytes apart.
pub(super) fn read_back(
    readable: &ID2D1Bitmap1,
    target: &ID2D1Bitmap1,
    width: u32,
    height: u32,
    destination: &mut [u8],
    pitch: usize,
) -> Result<(), Error> {
    let row = width as usize * 4;
    if height == 0 || destination.len() < (height as usize - 1) * pitch + row {
        return Err(Error::DrawFailed(0));
    }
    let region = D2D_RECT_U { left: 0, top: 0, right: width, bottom: height };
    // SAFETY: copies a region of one bitmap into another of one size and
    // format, then maps the readable one for reading, copies each row into
    // `destination`, whose length is checked above, and unmaps it.
    unsafe {
        readable
            .CopyFromBitmap(None, target, Some(&region))
            .map_err(draw_error)?;
        let mapped = readable.Map(D2D1_MAP_OPTIONS_READ).map_err(draw_error)?;
        for line in 0..height as usize {
            let start = mapped.bits.add(line * mapped.pitch as usize);
            let into = &mut destination[line * pitch..line * pitch + row];
            into.copy_from_slice(std::slice::from_raw_parts(start, row));
        }
        readable.Unmap().map_err(draw_error)?;
    }
    Ok(())
}
