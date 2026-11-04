//! Frozen screen frames on the device. A frame is uploaded beside the image
//! cache, outside its budget, and kept until its owner lets it go: a whole
//! screen is far past the cache's budget, and is needed whole for as long as
//! a screen tool is open. A rebuilt device starts with none; the owner keeps
//! the frame's pixels and uploads them again. A region of a frame draws with
//! each of its pixels a whole number of device pixels a side, sampled
//! nearest, so the frozen screen shows one to one and a magnified pixel stays
//! a sharp square.

// -- Windows Imports --
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Direct2D::{D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR, ID2D1Bitmap1};

// -- Crate Imports --
use super::Error;
use super::device::RenderDevice;
use super::geometry::LogicalPoint;
use super::render_context::RenderContext;
use crate::platform::{ImagePixels, ScreenRectangle};

/// A frozen screen frame on the device, under its key.
pub(super) struct FrameBitmap {
    key: u64,
    bitmap: ID2D1Bitmap1,
    width: u32,
    height: u32,
}

impl RenderDevice {
    /// Upload `pixels` as the frozen frame under `key`, replacing an older
    /// one. It is dropped only by `release_frame`, never for room.
    #[cfg_attr(not(test), expect(dead_code, reason = "no screen tool freezes a screen yet"))]
    pub fn upload_frame(&self, key: u64, pixels: &ImagePixels) -> Result<(), Error> {
        let bitmap = self.create_bitmap(pixels)?;
        let mut frames = self.frames().borrow_mut();
        frames.retain(|frame| frame.key != key);
        frames.push(FrameBitmap {
            key,
            bitmap,
            width: pixels.width(),
            height: pixels.height(),
        });
        Ok(())
    }

    /// Let the frozen frame under `key` go; any other frame stays.
    #[cfg_attr(not(test), expect(dead_code, reason = "no screen tool freezes a screen yet"))]
    pub fn release_frame(&self, key: u64) {
        self.frames().borrow_mut().retain(|frame| frame.key != key);
    }

    /// Whether the frozen frame under `key` is on the device.
    #[cfg(test)]
    pub fn holds_frame(&self, key: u64) -> bool {
        self.frames().borrow().iter().any(|frame| frame.key == key)
    }
}

impl RenderContext<'_> {
    /// Draw `source` (pixels of the frozen frame under `key`, right and bottom
    /// exclusive) with its top-left at `origin` (window DIPs, snapped to a
    /// device pixel), each frame pixel a square `magnification` device pixels
    /// a side. The part of `source` past the frame's edges draws nothing.
    /// Returns false, and draws nothing, when the device holds no such frame.
    #[cfg_attr(not(test), expect(dead_code, reason = "no screen tool draws a frozen frame yet"))]
    pub fn draw_image_region(
        &mut self,
        key: u64,
        source: ScreenRectangle,
        origin: LogicalPoint,
        magnification: u32,
    ) -> Result<bool, Error> {
        let frames = self.device.frames().borrow();
        let Some(frame) = frames.iter().find(|frame| frame.key == key) else {
            return Ok(false);
        };
        let left = source.left.max(0);
        let top = source.top.max(0);
        let right = source.right.min(frame.width as i32);
        let bottom = source.bottom.min(frame.height as i32);
        if right <= left || bottom <= top {
            return Ok(true);
        }
        let cell = magnification.max(1) as f32 * self.scale.device_pixel();
        let start_x = self.bar_origin.x + self.scale.snap(origin.x) + (left - source.left) as f32 * cell;
        let start_y = self.bar_origin.y + self.scale.snap(origin.y) + (top - source.top) as f32 * cell;
        let destination = D2D_RECT_F {
            left: start_x,
            top: start_y,
            right: start_x + (right - left) as f32 * cell,
            bottom: start_y + (bottom - top) as f32 * cell,
        };
        // The frame is stored at 96 DPI: one of its pixels is one DIP of it.
        let region = D2D_RECT_F {
            left: left as f32,
            top: top as f32,
            right: right as f32,
            bottom: bottom as f32,
        };
        // SAFETY: draws a bitmap of this device into a destination a whole
        // number of device pixels per source pixel, so nearest sampling
        // repeats each pixel exactly.
        unsafe {
            self.context.DrawBitmap(
                &frame.bitmap,
                Some(&destination),
                1.0,
                D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
                Some(&region),
                None,
            );
        }
        Ok(true)
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use crate::platform::{ImagePixels, ScreenRectangle};
    use crate::render::{LogicalPoint, RenderDevice};

    /// A frame of `width` by `height` opaque pixels, each its own grey:
    /// pixel (x, y) has every channel at `10 * (y * width + x) + 10`.
    fn numbered_frame(width: u32, height: u32) -> ImagePixels {
        let bytes = (0..width * height)
            .flat_map(|index| {
                let level = (10 * index + 10) as u8;
                [level, level, level, 255]
            })
            .collect();
        ImagePixels::new(width, height, bytes).expect("a whole frame")
    }

    fn region(left: i32, top: i32, right: i32, bottom: i32) -> ScreenRectangle {
        ScreenRectangle { left, top, right, bottom }
    }

    /// The level of each drawn pixel, row by row, from blue alone.
    fn levels(pixels: &ImagePixels) -> Vec<u8> {
        pixels.bytes().chunks_exact(4).map(|pixel| pixel[0]).collect()
    }

    const ORIGIN: LogicalPoint = LogicalPoint { x: 0.0, y: 0.0 };

    #[test]
    fn a_frame_region_draws_each_pixel_as_a_sharp_square_of_whole_device_pixels() {
        let device = RenderDevice::new().expect("a render device");
        device.upload_frame(7, &numbered_frame(4, 2)).expect("uploaded");
        // Columns 1 and 2 of both rows, three device pixels a side at 100 percent.
        let drawn = device
            .draw_pixels(6, 96, |context| context.draw_image_region(7, region(1, 0, 3, 2), ORIGIN, 3).map(|_| ()))
            .expect("drawn");
        let row_one = [20, 20, 20, 30, 30, 30];
        let row_two = [60, 60, 60, 70, 70, 70];
        let wanted: Vec<u8> = [row_one, row_one, row_one, row_two, row_two, row_two].concat();
        assert_eq!(levels(&drawn), wanted);
        // Two device pixels a side at 150 percent, where a DIP is no whole pixel.
        let drawn = device
            .draw_pixels(4, 144, |context| context.draw_image_region(7, region(0, 0, 2, 2), ORIGIN, 2).map(|_| ()))
            .expect("drawn");
        let wanted: Vec<u8> = [[10, 10, 20, 20], [10, 10, 20, 20], [50, 50, 60, 60], [50, 50, 60, 60]].concat();
        assert_eq!(levels(&drawn), wanted);
    }

    #[test]
    fn a_region_past_the_frame_s_edge_draws_only_what_the_frame_holds() {
        let device = RenderDevice::new().expect("a render device");
        device.upload_frame(3, &numbered_frame(2, 2)).expect("uploaded");
        let drawn = device
            .draw_pixels(3, 96, |context| context.draw_image_region(3, region(-1, -1, 2, 2), ORIGIN, 1).map(|_| ()))
            .expect("drawn");
        let alphas: Vec<u8> = drawn.bytes().chunks_exact(4).map(|pixel| pixel[3]).collect();
        assert_eq!(alphas, [0, 0, 0, 0, 255, 255, 0, 255, 255], "the row and column before the frame stay clear");
        assert_eq!(levels(&drawn)[4], 10, "the frame's first pixel lands one pixel in");
    }

    #[test]
    fn a_released_or_unknown_frame_draws_nothing_and_says_so() {
        let device = RenderDevice::new().expect("a render device");
        device.upload_frame(1, &numbered_frame(2, 2)).expect("uploaded");
        device.upload_frame(2, &numbered_frame(2, 2)).expect("uploaded");
        device.release_frame(1);
        assert!(!device.holds_frame(1));
        assert!(device.holds_frame(2), "another frame stays");
        let mut answers = Vec::new();
        let drawn = device
            .draw_pixels(2, 96, |context| {
                answers.push(context.draw_image_region(1, region(0, 0, 2, 2), ORIGIN, 1)?);
                answers.push(context.draw_image_region(9, region(0, 0, 2, 2), ORIGIN, 1)?);
                Ok(())
            })
            .expect("drawn");
        assert_eq!(answers, [false, false]);
        assert!(drawn.bytes().iter().all(|byte| *byte == 0));
    }

    #[test]
    fn at_125_percent_an_unsnapped_origin_moves_to_a_whole_device_pixel() {
        let device = RenderDevice::new().expect("a render device");
        device.upload_frame(4, &numbered_frame(2, 1)).expect("uploaded");
        // 0.5 DIP is 0.625 device pixels: the region starts one pixel in,
        // each frame pixel two device pixels a side.
        let origin = LogicalPoint { x: 0.5, y: 0.5 };
        let drawn = device
            .draw_pixels(5, 120, |context| context.draw_image_region(4, region(0, 0, 2, 1), origin, 2).map(|_| ()))
            .expect("drawn");
        let alphas: Vec<u8> = drawn.bytes().chunks_exact(4).map(|pixel| pixel[3]).collect();
        let row = |line: usize| &alphas[line * 5..line * 5 + 5];
        assert_eq!(row(0), [0, 0, 0, 0, 0]);
        assert_eq!(row(1), [0, 255, 255, 255, 255]);
        assert_eq!(row(2), [0, 255, 255, 255, 255]);
        assert_eq!(row(3), [0, 0, 0, 0, 0]);
        assert_eq!(&levels(&drawn)[5..10], [0, 10, 10, 20, 20], "no pixel split across two");
    }

    #[test]
    fn a_frame_uploaded_again_under_its_key_replaces_the_old_one() {
        let device = RenderDevice::new().expect("a render device");
        device.upload_frame(5, &numbered_frame(1, 1)).expect("uploaded");
        device.upload_frame(5, &numbered_frame(2, 1)).expect("uploaded again");
        let drawn = device
            .draw_pixels(2, 96, |context| context.draw_image_region(5, region(0, 0, 2, 1), ORIGIN, 1).map(|_| ()))
            .expect("drawn");
        assert_eq!(&levels(&drawn)[..2], [10, 20], "the second frame, two pixels wide");
    }
}
