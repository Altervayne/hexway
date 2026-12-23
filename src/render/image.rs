//! Images on the device: pixels uploaded once as a bitmap the device's cache
//! keeps, and drawn one pixel to one pixel at a snapped origin, so an icon is
//! never resampled at rest. A key the cache does not hold draws nothing and
//! says so, and the caller asks for the pixels again.

// -- Windows Imports --
use windows::Win32::Graphics::Direct2D::Common::{
    D2D_RECT_F, D2D_SIZE_U, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_BITMAP_BRUSH_PROPERTIES1, D2D1_BITMAP_OPTIONS_NONE, D2D1_BITMAP_PROPERTIES1,
    D2D1_BRUSH_PROPERTIES, D2D1_EXTEND_MODE_CLAMP, D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
    ID2D1Bitmap1,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows_numerics::Matrix3x2;

// -- Crate Imports --
use super::Error;
use super::device::RenderDevice;
use super::geometry::LogicalRect;
use super::icon_plate::has_plate;
use super::render_context::{RenderContext, draw_error};
use super::shape::Shape;
use crate::platform::ImagePixels;

impl RenderDevice {
    /// Upload `pixels` as the image under `key`, replacing an older one.
    pub fn upload_image(&self, key: u64, pixels: &ImagePixels) -> Result<(), Error> {
        let bitmap = self.create_bitmap(pixels)?;
        let mut images = self.images().borrow_mut();
        images.insert(key, bitmap, pixels.width(), pixels.height());
        images.note_plated(key, has_plate(pixels));
        Ok(())
    }

    /// A bitmap of this device holding `pixels`, stored at 96 DPI so one of
    /// its pixels is one DIP.
    pub(super) fn create_bitmap(&self, pixels: &ImagePixels) -> Result<ID2D1Bitmap1, Error> {
        self.create_bitmap_region(pixels, 0, 0, pixels.width(), pixels.height())
    }

    /// A bitmap as `create_bitmap` makes, of the `width` by `height` pixels
    /// of `pixels` from `left`, `top`. A region past the image's edge fails.
    pub(super) fn create_bitmap_region(
        &self,
        pixels: &ImagePixels,
        left: u32,
        top: u32,
        width: u32,
        height: u32,
    ) -> Result<ID2D1Bitmap1, Error> {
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
        let size = D2D_SIZE_U { width, height };
        let pitch = pixels.width() as usize * 4;
        let (Some(right), Some(bottom)) = (left.checked_add(width), top.checked_add(height)) else {
            return Err(Error::DrawFailed(0));
        };
        let start = top as usize * pitch + left as usize * 4;
        if right > pixels.width() || bottom > pixels.height() {
            return Err(Error::DrawFailed(0));
        }
        // SAFETY: from `start`, `height` rows of `width` premultiplied BGRA
        // pixels lie a pitch of the whole image apart, all inside the bytes,
        // as checked above; Direct2D copies them.
        unsafe {
            self.device_context().CreateBitmap(
                size,
                Some(pixels.bytes()[start..].as_ptr() as *const core::ffi::c_void),
                pitch as u32,
                &properties,
            )
        }
        .map_err(draw_error)
    }

    /// Whether the image under `key` is on the device.
    pub fn holds_image(&self, key: u64) -> bool {
        self.images().borrow().contains(key)
    }

    /// Drop the images under `keys`; any other image stays.
    pub fn drop_images(&self, keys: &[u64]) {
        self.images().borrow_mut().remove(keys);
    }

    /// Mark the image under `key` as one that will not come, so drawing
    /// stands its placeholder in rather than showing it loading. Uploading
    /// it clears the mark.
    pub fn mark_image_failed(&self, key: u64) {
        self.images().borrow_mut().mark_failed(key);
    }

    /// Forget every failed mark: each image may come after all.
    pub fn forget_failed_images(&self) {
        self.images().borrow_mut().forget_failed();
    }

    /// Whether `key` is marked as an image that will not come.
    #[cfg(test)]
    pub fn image_marked_failed(&self, key: u64) -> bool {
        self.images().borrow().is_failed(key)
    }

    /// Forget the failed marks of `keys` alone.
    pub fn forget_failed_images_of(&self, keys: &[u64]) {
        self.images().borrow_mut().forget_failed_of(keys);
    }
}

impl RenderContext<'_> {
    /// Whether the image under `key` is marked as one that will not come.
    pub fn image_failed(&self, key: u64) -> bool {
        self.device.images().borrow().is_failed(key)
    }

    /// Whether the device holds the image under `key`.
    pub fn holds_image(&self, key: u64) -> bool {
        self.device.holds_image(key)
    }

    /// Whether the image under `key` is here and has a plate of its own: it
    /// fills a rounded square, so it needs no plate drawn under it.
    pub fn image_has_plate(&self, key: u64) -> bool {
        self.device.images().borrow().is_plated(key)
    }

    /// Note that `bounds` (window DIPs) waits for the image under `key`, so
    /// the window can show it loading above the frame.
    pub fn note_loading(&mut self, key: u64, bounds: LogicalRect) {
        self.loading.push((key, bounds));
    }

    /// The boxes noted as waiting for an image in this frame, taken.
    pub fn take_loading(&mut self) -> Vec<(u64, LogicalRect)> {
        std::mem::take(&mut self.loading)
    }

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

    /// The pixel size of the image under `key`, when the device holds it.
    pub fn image_size(&self, key: u64) -> Option<(u32, u32)> {
        self.device
            .images()
            .borrow_mut()
            .get(key)
            .map(|(_, width, height)| (width, height))
    }

    /// Fill `shape` with the image under `key`, its pixels one to one from the
    /// shape's snapped top-left corner, so a picture decoded at the shape's
    /// exact pixel size covers it with no resampling and takes its outline.
    /// Returns false, and draws nothing, when the device does not hold it.
    pub fn fill_shape_with_image(
        &mut self,
        shape: &Shape,
        key: u64,
        opacity: f32,
    ) -> Result<bool, Error> {
        let Some((bitmap, ..)) = self.device.images().borrow_mut().get(key) else {
            return Ok(false);
        };
        let placed = shape.with_bounds(self.scale.snap_rect(shape.bounds()));
        let (geometry, transform) = self.place(&placed)?;
        let pixel = self.scale.device_pixel();
        let bitmap_properties = D2D1_BITMAP_BRUSH_PROPERTIES1 {
            extendModeX: D2D1_EXTEND_MODE_CLAMP,
            extendModeY: D2D1_EXTEND_MODE_CLAMP,
            interpolationMode: D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
        };
        // The bitmap is stored at 96 DPI; a pixel of it is one device pixel.
        let brush_properties = D2D1_BRUSH_PROPERTIES {
            opacity,
            transform: Matrix3x2::scale(pixel, pixel),
        };
        // SAFETY: a brush over a bitmap of this device, filling the placed
        // geometry under its transform, reset to identity after.
        unsafe {
            let brush = self
                .context
                .CreateBitmapBrush(&bitmap, Some(&bitmap_properties), Some(&brush_properties))
                .map_err(draw_error)?;
            self.context.SetTransform(&transform);
            self.context.FillGeometry(&geometry, &brush, None);
            self.context.SetTransform(&Matrix3x2::identity());
        }
        Ok(true)
    }
}
