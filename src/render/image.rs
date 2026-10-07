//! Images on the device: pixels uploaded once as a bitmap the device's cache
//! keeps, and drawn one pixel to one pixel at a snapped origin, so an icon is
//! never resampled at rest. A key the cache does not hold draws nothing and
//! says so, and the caller asks for the pixels again.

// -- Windows Imports --
use windows::Win32::Graphics::Direct2D::Common::{
    D2D_RECT_F, D2D_SIZE_U, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_BITMAP_OPTIONS_NONE, D2D1_BITMAP_PROPERTIES1, D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;

// -- Crate Imports --
use super::Error;
use super::device::RenderDevice;
use super::geometry::LogicalRect;
use super::render_context::{RenderContext, draw_error};
use crate::platform::ImagePixels;

impl RenderDevice {
    /// Upload `pixels` as the image under `key`, replacing an older one.
    pub fn upload_image(&self, key: u64, pixels: &ImagePixels) -> Result<(), Error> {
        let properties = D2D1_BITMAP_PROPERTIES1 {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: 96.0,
            dpiY: 96.0,
            bitmapOptions: D2D1_BITMAP_OPTIONS_NONE,
            ..Default::default()
        };
        let size = D2D_SIZE_U {
            width: pixels.width(),
            height: pixels.height(),
        };
        // SAFETY: the bytes are `width x height` premultiplied BGRA pixels,
        // four bytes each, as the pitch says; Direct2D copies them.
        let bitmap = unsafe {
            self.device_context().CreateBitmap(
                size,
                Some(pixels.bytes().as_ptr() as *const core::ffi::c_void),
                pixels.width() * 4,
                &properties,
            )
        }
        .map_err(draw_error)?;
        self.images()
            .borrow_mut()
            .insert(key, bitmap, pixels.width(), pixels.height());
        Ok(())
    }

    /// Whether the image under `key` is on the device.
    pub fn holds_image(&self, key: u64) -> bool {
        self.images().borrow().contains(key)
    }

    /// Keep only the images under `keys`.
    pub fn trim_images(&self, keys: &[u64]) {
        self.images().borrow_mut().retain(keys);
    }
}

impl RenderContext<'_> {
    /// Draw the image under `key` one pixel to one pixel, centred in `bounds`
    /// (window DIPs) on whole device pixels, at `opacity`. Returns false, and
    /// draws nothing, when the device does not hold it.
    pub fn draw_image(
        &mut self,
        key: u64,
        bounds: LogicalRect,
        opacity: f32,
    ) -> Result<bool, Error> {
        let Some((bitmap, width, height)) = self.device.images().borrow_mut().get(key) else {
            return Ok(false);
        };
        let pixel = self.scale.device_pixel();
        let (logical_width, logical_height) = (width as f32 * pixel, height as f32 * pixel);
        let left = self
            .scale
            .snap(bounds.left + (bounds.width() - logical_width) / 2.0);
        let top = self
            .scale
            .snap(bounds.top + (bounds.height() - logical_height) / 2.0);
        let destination = D2D_RECT_F {
            left: self.bar_origin.x + left,
            top: self.bar_origin.y + top,
            right: self.bar_origin.x + left + logical_width,
            bottom: self.bar_origin.y + top + logical_height,
        };
        // SAFETY: draws a bitmap of this device at a destination its exact
        // size, so the nearest-neighbour mode never resamples it.
        unsafe {
            self.context.DrawBitmap(
                &bitmap,
                Some(&destination),
                opacity,
                D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
                None,
                None,
            );
        }
        Ok(true)
    }
}
