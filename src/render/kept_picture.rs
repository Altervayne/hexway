//! Pictures painted once and drawn again from the image cache: a picture made
//! of many shapes is painted off the frame's target into a bitmap of its own
//! size, under a key, and fills its place in every frame after. The clips open
//! come off while it paints, as a pushed clip would forbid leaving the target,
//! and go back on in their order.

// -- Windows Imports --
use windows::Win32::Graphics::Direct2D::Common::{
    D2D_RECT_F, D2D_SIZE_U, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_ANTIALIAS_MODE_ALIASED, D2D1_BITMAP_OPTIONS_TARGET, D2D1_BITMAP_PROPERTIES1,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;

// -- Crate Imports --
use super::Error;
use super::geometry::{LogicalPoint, LogicalSize};
use super::render_context::{RenderContext, draw_error};

impl RenderContext<'_> {
    /// The device pixels a picture of `size` takes, at least one each way.
    pub fn picture_pixels(&self, size: LogicalSize) -> (u32, u32) {
        let pixels = |length: f32| (length / self.scale.device_pixel()).round().max(1.0) as u32;
        (pixels(size.width), pixels(size.height))
    }

    /// Paint a picture of `size` into the image under `key`, replacing an
    /// older one: `paint` draws it from `0,0` at the frame's scale, on
    /// nothing.
    pub fn keep_picture(
        &mut self,
        key: u64,
        size: LogicalSize,
        paint: impl FnOnce(&mut RenderContext<'_>) -> Result<(), Error>,
    ) -> Result<(), Error> {
        let (width, height) = self.picture_pixels(size);
        // Stored at 96 DPI as every image is; the context draws at its own.
        let properties = D2D1_BITMAP_PROPERTIES1 {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: 96.0,
            dpiY: 96.0,
            bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET,
            ..Default::default()
        };
        // SAFETY: an empty bitmap on the bound device context.
        let bitmap = unsafe { self.context.CreateBitmap(D2D_SIZE_U { width, height }, None, 0, &properties) }
            .map_err(draw_error)?;
        let frame_clip = D2D_RECT_F { left: 0.0, top: 0.0, right: size.width, bottom: size.height };
        // SAFETY: every open clip comes off before the target changes, and the
        // picture's own takes their place.
        unsafe {
            for _ in 0..=self.clips.len() {
                self.context.PopAxisAlignedClip();
            }
            self.context.SetTarget(&bitmap);
            self.context.Clear(None);
            self.context.PushAxisAlignedClip(&frame_clip, D2D1_ANTIALIAS_MODE_ALIASED);
        }
        let mut picture = RenderContext {
            context: self.context,
            device: self.device,
            target: &bitmap,
            bar_origin: LogicalPoint { x: 0.0, y: 0.0 },
            bar_size: size,
            scale: self.scale,
            frame_clip,
            clips: Vec::new(),
            loading: Vec::new(),
        };
        let painted = paint(&mut picture);
        // SAFETY: the frame gets its target back, then its clips in the order
        // they were pushed, whether or not the picture painted.
        unsafe {
            self.context.PopAxisAlignedClip();
            self.context.SetTarget(self.target);
            for clip in std::iter::once(&self.frame_clip).chain(&self.clips) {
                self.context.PushAxisAlignedClip(clip, D2D1_ANTIALIAS_MODE_ALIASED);
            }
        }
        painted?;
        self.device.images().borrow_mut().insert(key, bitmap, width, height);
        Ok(())
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use crate::render::{Color, LogicalRect, LogicalSize, RenderDevice, Shape};

    const RED: Color = Color::from_rgb8(255, 0, 0);
    const BLUE: Color = Color::from_rgb8(0, 0, 255);

    fn rect(left: f32, top: f32, right: f32, bottom: f32) -> LogicalRect {
        LogicalRect { left, top, right, bottom }
    }

    #[test]
    fn a_kept_picture_paints_at_the_frame_s_scale_and_the_clips_open_still_hold() {
        let device = RenderDevice::new().expect("a render device");
        let side = |percent: u32| 40 * percent / 100;
        for percent in [100, 150, 200] {
            let drawn = device
                .draw_pixels(side(percent), 96 * percent / 100, |context| {
                    context.with_clip(rect(0.0, 0.0, 40.0, 20.0), |context| {
                        context.keep_picture(7, LogicalSize { width: 20.0, height: 20.0 }, |picture| {
                            picture.fill_rect(rect(0.0, 0.0, 10.0, 20.0), RED)
                        })?;
                        assert!(context.fill_shape_with_image(&Shape::Rect(rect(10.0, 10.0, 30.0, 30.0)), 7, 1.0)?);
                        context.fill_rect(rect(30.0, 0.0, 40.0, 40.0), BLUE)
                    })
                })
                .expect("drawn");
            let at = |x: u32, y: u32| {
                let (x, y) = (x * percent / 100, y * percent / 100);
                let start = ((y * side(percent) + x) * 4) as usize;
                let pixel = &drawn.bytes()[start..start + 4];
                (pixel[0], pixel[2], pixel[3])
            };
            assert_eq!(at(12, 12), (0, 255, 255), "{percent}: the picture's left half");
            assert_eq!(at(24, 12), (0, 0, 0), "{percent}: nothing where it painted nothing");
            assert_eq!(at(12, 24), (0, 0, 0), "{percent}: the open clip holds over the picture");
            assert_eq!(at(34, 12), (255, 0, 255), "{percent}: and over what draws after it");
            assert_eq!(at(34, 24), (0, 0, 0), "{percent}");
        }
        assert!(device.holds_image(7));
    }

    #[test]
    fn a_picture_that_fails_leaves_the_frame_drawing_and_keeps_nothing() {
        let device = RenderDevice::new().expect("a render device");
        let drawn = device
            .draw_pixels(8, 96, |context| {
                let failed = context.keep_picture(9, LogicalSize { width: 8.0, height: 8.0 }, |_| Err(crate::render::Error::DrawFailed(1)));
                assert!(failed.is_err());
                context.fill_rect(rect(0.0, 0.0, 8.0, 8.0), RED)
            })
            .expect("drawn");
        assert_eq!(drawn.bytes()[2], 255);
        assert!(!device.holds_image(9));
    }
}
