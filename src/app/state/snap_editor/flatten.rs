//! Flattening an editor's document into the pixels a file or the clipboard
//! takes: the still and its marks painted through `paint_document` under
//! the identity view, one still pixel to one picture pixel, with the output
//! area (the crop, else the whole still) as the picture. A picture of up to
//! 16 megapixels draws in one pass; a larger one draws one tile 2048 pixels
//! a side per step, each step its own turn of the message loop, so the
//! window keeps answering between tiles.

// -- Crate Imports --
use crate::platform::ImagePixels;
use crate::render::{DocumentView, Error as RenderError, LogicalPoint, RenderDevice};
use crate::screen_tools::{Document, VirtualRect};
use crate::ui::{BaseStill, paint_document};

/// The most pixels a picture draws in one pass.
const ONE_PASS_PIXELS: u64 = 16 << 20;
/// The side of a larger picture's tiles.
const TILE_SIDE: u32 = 2048;

/// A flatten under way: the area it covers, the pixels drawn so far and the
/// tile drawn next.
#[derive(Debug)]
pub(super) struct Flatten {
    area: VirtualRect,
    bytes: Vec<u8>,
    next: usize,
}

/// A part of a picture `width` by `height`: its left, top, width and height.
type Tile = (u32, u32, u32, u32);

/// The parts a picture `width` by `height` draws in, in order: the whole
/// picture up to `ONE_PASS_PIXELS`, else tiles `TILE_SIDE` a side, row by
/// row, the last of a row or column cut to the picture.
fn tiles_of(width: u32, height: u32) -> Vec<Tile> {
    if u64::from(width) * u64::from(height) <= ONE_PASS_PIXELS {
        return vec![(0, 0, width, height)];
    }
    let mut tiles = Vec::new();
    for top in (0..height).step_by(TILE_SIDE as usize) {
        for left in (0..width).step_by(TILE_SIDE as usize) {
            tiles.push((left, top, TILE_SIDE.min(width - left), TILE_SIDE.min(height - top)));
        }
    }
    tiles
}

/// Whether a picture of `area` draws in tiles, over more than one turn.
pub(super) fn is_tiled(area: VirtualRect) -> bool {
    let (width, height) = Flatten::new(area).size();
    u64::from(width) * u64::from(height) > ONE_PASS_PIXELS
}

impl Flatten {
    /// A flatten of the document's output `area`.
    pub(super) fn new(area: VirtualRect) -> Flatten {
        Flatten { area, bytes: Vec::new(), next: 0 }
    }

    fn size(&self) -> (u32, u32) {
        let side = |from: i32, to: i32| u32::try_from(to.saturating_sub(from)).unwrap_or(0);
        (side(self.area.left, self.area.right), side(self.area.top, self.area.bottom))
    }

    /// Draw the next part of `document` over `base` on `device`: the
    /// picture once its last part is drawn, else `None` with more to draw.
    pub(super) fn step(&mut self, device: &RenderDevice, document: &Document, base: BaseStill<'_>) -> Result<Option<ImagePixels>, RenderError> {
        let (width, height) = self.size();
        let tiles = tiles_of(width, height);
        let Some(&(left, top, tile_width, tile_height)) = tiles.get(self.next) else {
            return Err(RenderError::DrawFailed(0));
        };
        let origin = LogicalPoint { x: -((self.area.left + left as i32) as f32), y: -((self.area.top + top as i32) as f32) };
        let view = DocumentView { origin, ..DocumentView::IDENTITY };
        let drawn = device.draw_pixels_sized(tile_width, tile_height, |context| paint_document(context, document, base, view))?;
        if tiles.len() == 1 {
            return Ok(Some(drawn));
        }
        let pitch = width as usize * 4;
        if self.bytes.is_empty() {
            self.bytes = vec![0; pitch * height as usize];
        }
        let row = tile_width as usize * 4;
        for (index, line) in drawn.bytes().chunks_exact(row).enumerate() {
            let start = (top as usize + index) * pitch + left as usize * 4;
            self.bytes[start..start + row].copy_from_slice(line);
        }
        self.next += 1;
        if self.next < tiles.len() {
            return Ok(None);
        }
        ImagePixels::new(width, height, std::mem::take(&mut self.bytes)).map(Some).ok_or(RenderError::DrawFailed(0))
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Flatten, TILE_SIDE, is_tiled, tiles_of};
    use crate::render::RenderDevice;
    use crate::screen_tools::{Document, VirtualRect};
    use crate::ui::BaseStill;

    #[test]
    fn up_to_sixteen_megapixels_draws_in_one_pass_and_more_in_tiles() {
        assert_eq!(tiles_of(4096, 4096), [(0, 0, 4096, 4096)]);
        assert!(!is_tiled(VirtualRect { left: 10, top: 10, right: 4106, bottom: 4106 }));
        assert!(is_tiled(VirtualRect { left: 0, top: 0, right: 5000, bottom: 4000 }));
        assert_eq!(tiles_of(16_000, 1000), [(0, 0, 16_000, 1000)], "a wide strip is one pass");
        let tiles = tiles_of(5000, 4000);
        assert_eq!(tiles.len(), 6);
        assert_eq!(tiles[0], (0, 0, TILE_SIDE, TILE_SIDE));
        assert_eq!(tiles[2], (4096, 0, 904, TILE_SIDE), "the last of a row is cut");
        assert_eq!(tiles[5], (4096, 2048, 904, 1952));
        let covered: u64 = tiles.iter().map(|tile| u64::from(tile.2) * u64::from(tile.3)).sum();
        assert_eq!(covered, 5000 * 4000);
    }

    #[test]
    fn a_crop_flattens_only_its_area_of_the_still() {
        let device = RenderDevice::new().expect("a render device");
        let (width, height) = (8u32, 6u32);
        let mut bgra = vec![0u8; (width * height * 4) as usize];
        for (index, pixel) in bgra.chunks_exact_mut(4).enumerate() {
            let x = index as u32 % width;
            pixel.copy_from_slice(&[(x * 30) as u8, 0, 0, 255]);
        }
        let still = crate::platform::ImagePixels::new(width, height, bgra.clone()).expect("a still");
        device.upload_big_image(9, &still).expect("uploaded");
        let mut document = Document::new(width, height).expect("a document");
        let crop = VirtualRect { left: 2, top: 1, right: 6, bottom: 4 };
        document.set_crop(Some(crop)).expect("cropped");
        let base = BaseStill { key: 9, size: (width, height), bgra: &bgra, scale: 1.0 };
        let mut flatten = Flatten::new(document.output_area());
        let picture = flatten.step(&device, &document, base).expect("drawn").expect("one pass");
        assert_eq!((picture.width(), picture.height()), (4, 3));
        let first_blue: Vec<u8> = picture.bytes().chunks_exact(4).take(4).map(|pixel| pixel[0]).collect();
        assert_eq!(first_blue, [60, 90, 120, 150], "columns 2 to 5 of the still");
        device.release_big_image(9);
    }

    #[test]
    fn a_tiled_flatten_joins_its_tiles_across_each_seam_pixel_for_pixel() {
        let device = RenderDevice::new().expect("a render device");
        let side = 2 * TILE_SIDE + 1;
        let ink = |x: u32, y: u32| [(x % 251) as u8, (y % 241) as u8, ((x + y) % 7) as u8 * 30, 255];
        let mut bgra = Vec::with_capacity((side * side * 4) as usize);
        for y in 0..side {
            for x in 0..side {
                bgra.extend_from_slice(&ink(x, y));
            }
        }
        let still = crate::platform::ImagePixels::new(side, side, bgra.clone()).expect("a still");
        device.upload_big_image(10, &still).expect("uploaded");
        let document = Document::new(side, side).expect("a document");
        let base = BaseStill { key: 10, size: (side, side), bgra: &bgra, scale: 1.0 };
        let mut flatten = Flatten::new(document.output_area());
        let mut steps = 1;
        let picture = loop {
            match flatten.step(&device, &document, base).expect("drawn") {
                Some(picture) => break picture,
                None => steps += 1,
            }
        };
        device.release_big_image(10);
        assert_eq!(steps, 9, "three tiles a side, the last one pixel wide");
        assert_eq!((picture.width(), picture.height()), (side, side));
        let at = |x: u32, y: u32| {
            let start = ((y * side + x) * 4) as usize;
            <[u8; 4]>::try_from(&picture.bytes()[start..start + 4]).expect("a pixel")
        };
        let seam = TILE_SIDE;
        for (x, y) in [(seam - 1, 5), (seam, 5), (5, seam - 1), (5, seam), (seam - 1, seam - 1), (seam, seam), (2 * seam, 2 * seam)] {
            assert_eq!(at(x, y), ink(x, y), "the pixel at {x}, {y}");
        }
    }
}
