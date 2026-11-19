//! Images too big for one bitmap: a document's base image, uploaded as tiles
//! no wider or taller than the device allows and kept beside the image cache,
//! outside its budget, until its owner lets it go. A rebuilt device starts
//! with none; the owner keeps the pixels and uploads them again. It draws
//! scaled to any rectangle: nearest at a whole number of device pixels per
//! image pixel, so a magnified pixel stays a sharp square, and cubic
//! otherwise. Each tile samples only its own pixels, so a cubic draw of an
//! image wider than one tile can soften the pixels along a tile's edge.

// -- Windows Imports --
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Direct2D::{
    D2D1_INTERPOLATION_MODE, D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC,
    D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR, ID2D1Bitmap1,
};

// -- Crate Imports --
use super::Error;
use super::device::RenderDevice;
use super::geometry::LogicalRect;
use super::render_context::RenderContext;
use crate::platform::ImagePixels;

/// How far a zoom may sit from a whole number and still draw nearest.
const WHOLE_ZOOM_TOLERANCE: f32 = 1e-3;

/// How a scaled image picks its pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sampling {
    /// Each device pixel takes the image pixel under it.
    Nearest,
    /// A smooth high-quality cubic, for shrinking and uneven zooms.
    Cubic,
}

impl Sampling {
    /// The sampling for `zoom` device pixels per image pixel: nearest at a
    /// whole multiple of one or more, cubic below one or off a whole multiple.
    pub fn at_zoom(zoom: f32) -> Sampling {
        let whole = zoom >= 1.0 - WHOLE_ZOOM_TOLERANCE && (zoom - zoom.round()).abs() <= WHOLE_ZOOM_TOLERANCE;
        if whole { Sampling::Nearest } else { Sampling::Cubic }
    }

    fn mode(self) -> D2D1_INTERPOLATION_MODE {
        match self {
            Sampling::Nearest => D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
            Sampling::Cubic => D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC,
        }
    }
}

/// One tile of a big image: its bitmap and where it sits in the image.
struct ImageTile {
    bitmap: ID2D1Bitmap1,
    left: u32,
    top: u32,
    width: u32,
    height: u32,
}

/// A big image on the device, under its key, as tiles row by row.
pub(super) struct BigImage {
    key: u64,
    tiles: Vec<ImageTile>,
}

impl RenderDevice {
    /// Upload `pixels` as the big image under `key`, replacing an older one,
    /// in tiles the device's largest bitmap a side. It is dropped only by
    /// `release_big_image`, never for room.
    pub fn upload_big_image(&self, key: u64, pixels: &ImagePixels) -> Result<(), Error> {
        // SAFETY: a plain query on the device context.
        let tile_side = unsafe { self.device_context().GetMaximumBitmapSize() };
        self.upload_big_image_in(key, pixels, tile_side)
    }

    /// `upload_big_image` in tiles `tile_side` pixels a side.
    pub(super) fn upload_big_image_in(&self, key: u64, pixels: &ImagePixels, tile_side: u32) -> Result<(), Error> {
        let tile_side = tile_side.max(1);
        let mut tiles = Vec::new();
        for top in (0..pixels.height()).step_by(tile_side as usize) {
            for left in (0..pixels.width()).step_by(tile_side as usize) {
                let width = tile_side.min(pixels.width() - left);
                let height = tile_side.min(pixels.height() - top);
                let bitmap = self.create_bitmap_region(pixels, left, top, width, height)?;
                tiles.push(ImageTile { bitmap, left, top, width, height });
            }
        }
        let mut images = self.big_images().borrow_mut();
        images.retain(|image| image.key != key);
        images.push(BigImage { key, tiles });
        Ok(())
    }

    /// Let the big image under `key` go; any other stays.
    pub fn release_big_image(&self, key: u64) {
        self.big_images().borrow_mut().retain(|image| image.key != key);
    }
}

impl RenderContext<'_> {
    /// Draw `source` (image pixels of the big image under `key`) stretched
    /// over `destination` (bar-local DIPs, or document units in a document
    /// scope), unsnapped, sampled as `sampling` says. The part of `source`
    /// past the image's edges draws nothing. Returns false, and draws
    /// nothing, when the device holds no such image.
    pub fn draw_image_scaled(
        &mut self,
        key: u64,
        source: LogicalRect,
        destination: LogicalRect,
        sampling: Sampling,
    ) -> Result<bool, Error> {
        let images = self.device.big_images().borrow();
        let Some(image) = images.iter().find(|image| image.key == key) else {
            return Ok(false);
        };
        if source.width() <= 0.0 || source.height() <= 0.0 {
            return Ok(true);
        }
        let scale_x = destination.width() / source.width();
        let scale_y = destination.height() / source.height();
        for tile in &image.tiles {
            let left = source.left.max(tile.left as f32);
            let top = source.top.max(tile.top as f32);
            let right = source.right.min((tile.left + tile.width) as f32);
            let bottom = source.bottom.min((tile.top + tile.height) as f32);
            if right <= left || bottom <= top {
                continue;
            }
            let placed = D2D_RECT_F {
                left: self.bar_origin.x + destination.left + (left - source.left) * scale_x,
                top: self.bar_origin.y + destination.top + (top - source.top) * scale_y,
                right: self.bar_origin.x + destination.left + (right - source.left) * scale_x,
                bottom: self.bar_origin.y + destination.top + (bottom - source.top) * scale_y,
            };
            // The tile is stored at 96 DPI: one of its pixels is one DIP of it.
            let region = D2D_RECT_F {
                left: left - tile.left as f32,
                top: top - tile.top as f32,
                right: right - tile.left as f32,
                bottom: bottom - tile.top as f32,
            };
            // SAFETY: draws a bitmap of this device from a region inside it.
            unsafe {
                self.context.DrawBitmap(&tile.bitmap, Some(&placed), 1.0, sampling.mode(), Some(&region), None);
            }
        }
        Ok(true)
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::Sampling;
    use crate::platform::ImagePixels;
    use crate::render::canvas::DocumentView;
    use crate::render::{LogicalPoint, LogicalRect, RenderDevice};

    /// An image of `width` by `height` opaque pixels, each its own grey:
    /// pixel (x, y) has every channel at `10 * (y * width + x) + 10`.
    fn numbered_image(width: u32, height: u32) -> ImagePixels {
        let bytes = (0..width * height)
            .flat_map(|index| {
                let level = (10 * index + 10) as u8;
                [level, level, level, 255]
            })
            .collect();
        ImagePixels::new(width, height, bytes).expect("a whole image")
    }

    fn rect(left: f32, top: f32, right: f32, bottom: f32) -> LogicalRect {
        LogicalRect { left, top, right, bottom }
    }

    /// The level of each drawn pixel, row by row, from blue alone.
    fn levels(pixels: &ImagePixels) -> Vec<u8> {
        pixels.bytes().chunks_exact(4).map(|pixel| pixel[0]).collect()
    }

    #[test]
    fn whole_zooms_sample_nearest_and_every_other_zoom_cubic() {
        for zoom in [1.0, 2.0, 3.0, 8.0, 2.0005] {
            assert_eq!(Sampling::at_zoom(zoom), Sampling::Nearest, "{zoom}");
        }
        for zoom in [0.25, 0.5, 0.99, 1.25, 1.5, 2.5] {
            assert_eq!(Sampling::at_zoom(zoom), Sampling::Cubic, "{zoom}");
        }
    }

    #[test]
    fn a_tiled_image_draws_back_whole_with_no_seam_between_its_tiles() {
        let device = RenderDevice::new().expect("a render device");
        let image = numbered_image(5, 5);
        // Tiles of two: three columns and three rows, the last ones one pixel.
        device.upload_big_image_in(1, &image, 2).expect("uploaded");
        let whole = rect(0.0, 0.0, 5.0, 5.0);
        let drawn = device
            .draw_pixels(5, 96, |context| context.draw_image_scaled(1, whole, whole, Sampling::Nearest).map(|_| ()))
            .expect("drawn");
        assert_eq!(levels(&drawn), levels(&image));
    }

    #[test]
    fn a_whole_zoom_in_a_document_scope_draws_each_pixel_as_a_sharp_square() {
        let device = RenderDevice::new().expect("a render device");
        device.upload_big_image_in(2, &numbered_image(3, 2), 2).expect("uploaded");
        let view = DocumentView { origin: LogicalPoint { x: 0.0, y: 0.0 }, scale: 2.0 };
        // Columns 1 and 2 of both rows, across the tiles' edge at column 2.
        let source = rect(1.0, 0.0, 3.0, 2.0);
        let drawn = device
            .draw_pixels(4, 96, |context| {
                context.with_document(view, |document| {
                    document.draw_image_scaled(2, source, rect(0.0, 0.0, 2.0, 2.0), Sampling::Nearest).map(|_| ())
                })
            })
            .expect("drawn");
        let wanted: Vec<u8> = [[20, 20, 30, 30], [20, 20, 30, 30], [50, 50, 60, 60], [50, 50, 60, 60]].concat();
        assert_eq!(levels(&drawn), wanted);
    }

    #[test]
    fn a_cubic_half_size_blends_neighbouring_pixels() {
        let device = RenderDevice::new().expect("a render device");
        let mut bytes = Vec::new();
        for _ in 0..4 {
            bytes.extend_from_slice(&[0, 0, 0, 255, 0, 0, 0, 255, 200, 200, 200, 255, 200, 200, 200, 255]);
        }
        device.upload_big_image(3, &ImagePixels::new(4, 4, bytes).expect("an image")).expect("uploaded");
        let drawn = device
            .draw_pixels(2, 96, |context| {
                context
                    .draw_image_scaled(3, rect(0.0, 0.0, 4.0, 4.0), rect(0.0, 0.0, 2.0, 2.0), Sampling::Cubic)
                    .map(|_| ())
            })
            .expect("drawn");
        let levels = levels(&drawn);
        assert!(levels[0] < 100 && levels[1] > 100, "dark on the left, light on the right: {levels:?}");
        assert!(drawn.bytes().chunks_exact(4).all(|pixel| pixel[3] == 255), "every pixel covered");
    }

    #[test]
    fn a_released_or_unknown_image_draws_nothing_and_says_so() {
        let device = RenderDevice::new().expect("a render device");
        device.upload_big_image(4, &numbered_image(2, 2)).expect("uploaded");
        device.upload_big_image(5, &numbered_image(2, 2)).expect("uploaded");
        device.release_big_image(4);
        let whole = rect(0.0, 0.0, 2.0, 2.0);
        let mut answers = Vec::new();
        let drawn = device
            .draw_pixels(2, 96, |context| {
                answers.push(context.draw_image_scaled(4, whole, whole, Sampling::Nearest)?);
                answers.push(context.draw_image_scaled(9, whole, whole, Sampling::Nearest)?);
                Ok(())
            })
            .expect("drawn");
        assert_eq!(answers, [false, false]);
        assert!(drawn.bytes().iter().all(|byte| *byte == 0));
        let kept = device
            .draw_pixels(2, 96, |context| context.draw_image_scaled(5, whole, whole, Sampling::Nearest).map(|_| ()))
            .expect("drawn");
        assert_eq!(levels(&kept), [10, 20, 30, 40], "the other image stays");
    }
}
