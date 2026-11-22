//! Pixelating a region: the still is cut into square cells on a grid that
//! starts at its top-left corner, and each cell shows the average of its own
//! pixels. The grid belongs to the still, not to the region, so dragging or
//! resizing a region never shifts the cells under it. Pixels are premultiplied
//! BGRA, top row first, averaged as they stand.

// -- Crate Imports --
use super::still::StillRect;

/// The cell sizes a Mosaic mark offers, in still pixels.
pub const BLOCK_SIZES: [u32; 3] = [8, 12, 20];

/// The offered cell size nearest `block`; a larger or smaller request lands on
/// the largest or smallest offered.
pub fn clamp_block(block: u32) -> u32 {
    BLOCK_SIZES.into_iter().min_by_key(|size| size.abs_diff(block)).unwrap_or(BLOCK_SIZES[0])
}

/// One painted cell: the part of a grid cell inside the region, and the
/// average colour of the whole cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Block {
    pub left: u32,
    pub top: u32,
    pub right: u32,
    pub bottom: u32,
    pub bgra: [u8; 4],
}

/// The cells `area` touches, each cut to the area, from a still of `width` by
/// `height` pixels. Empty when the area lies off the still, the block size is
/// zero or `pixels` is shorter than the still.
pub fn blocks(pixels: &[u8], width: u32, height: u32, area: StillRect, block: u32) -> Vec<Block> {
    let wanted = (width as usize).saturating_mul(height as usize).saturating_mul(4);
    if block == 0 || width == 0 || height == 0 || pixels.len() < wanted {
        return Vec::new();
    }
    let left = area.left.floor().max(0.0) as u32;
    let top = area.top.floor().max(0.0) as u32;
    let right = (area.right.ceil().max(0.0) as u32).min(width);
    let bottom = (area.bottom.ceil().max(0.0) as u32).min(height);
    if left >= right || top >= bottom {
        return Vec::new();
    }
    let mut cells = Vec::new();
    // Saturating: a block size near u32::MAX must not wrap a cell's far edge.
    for cell_top in (top / block * block..bottom).step_by(block as usize) {
        for cell_left in (left / block * block..right).step_by(block as usize) {
            let (cell_right, cell_bottom) = (cell_left.saturating_add(block), cell_top.saturating_add(block));
            cells.push(Block {
                left: cell_left.max(left),
                top: cell_top.max(top),
                right: cell_right.min(right),
                bottom: cell_bottom.min(bottom),
                bgra: average(pixels, width, cell_left, cell_top, cell_right.min(width), cell_bottom.min(height)),
            });
        }
    }
    cells
}

/// The rounded mean of each channel over the pixels in the rectangle.
fn average(pixels: &[u8], width: u32, left: u32, top: u32, right: u32, bottom: u32) -> [u8; 4] {
    let mut sums = [0u64; 4];
    for row in top..bottom {
        let start = (row as usize * width as usize + left as usize) * 4;
        for pixel in pixels[start..start + (right - left) as usize * 4].chunks_exact(4) {
            for (sum, channel) in sums.iter_mut().zip(pixel) {
                *sum += u64::from(*channel);
            }
        }
    }
    let count = u64::from(right - left) * u64::from(bottom - top);
    sums.map(|sum| ((sum + count / 2) / count) as u8)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{blocks, clamp_block};
    use crate::screen_tools::snap::editor::still::StillRect;

    fn rect(left: f32, top: f32, right: f32, bottom: f32) -> StillRect {
        StillRect { left, top, right, bottom }
    }

    /// A still whose pixel at (x, y) is grey `x + 10 * y`, opaque.
    fn ramp(width: u32, height: u32) -> Vec<u8> {
        (0..height).flat_map(|y| (0..width).flat_map(move |x| [(x + 10 * y) as u8, (x + 10 * y) as u8, (x + 10 * y) as u8, 255])).collect()
    }

    #[test]
    fn a_cell_shows_the_average_of_its_own_pixels() {
        let still = ramp(8, 8);
        // Cell 4 by 4 at the origin: x 0..4, y 0..4, mean of x + 10y is 1.5 + 15 = 16.5, rounds to 17.
        let cells = blocks(&still, 8, 8, rect(0.0, 0.0, 4.0, 4.0), 4);
        assert_eq!(cells.len(), 1);
        assert_eq!(cells[0].bgra, [17, 17, 17, 255]);
    }

    #[test]
    fn cells_sit_on_the_still_s_grid_whatever_the_region() {
        let still = ramp(16, 16);
        let cells = blocks(&still, 16, 16, rect(5.0, 3.0, 11.0, 6.0), 4);
        let spans: Vec<(u32, u32, u32, u32)> = cells.iter().map(|cell| (cell.left, cell.top, cell.right, cell.bottom)).collect();
        // Grid columns break at 4 and 8, rows at 4: the region's edges cut the outer cells only.
        assert_eq!(spans, vec![(5, 3, 8, 4), (8, 3, 11, 4), (5, 4, 8, 6), (8, 4, 11, 6)]);
        let moved = blocks(&still, 16, 16, rect(4.0, 0.0, 12.0, 8.0), 4);
        let from_other_region = cells.iter().find(|cell| cell.left == 5 && cell.top == 4).expect("a cell");
        let whole = moved.iter().find(|cell| cell.left == 4 && cell.top == 4).expect("the same grid cell");
        assert_eq!(from_other_region.bgra, whole.bgra, "the cell's colour does not depend on the region");
    }

    #[test]
    fn a_cell_over_the_still_s_edge_averages_only_the_pixels_it_has() {
        let still = ramp(6, 2);
        let cells = blocks(&still, 6, 2, rect(4.0, 0.0, 99.0, 99.0), 4);
        assert_eq!(cells.len(), 1);
        assert_eq!((cells[0].left, cells[0].right, cells[0].bottom), (4, 6, 2));
        // x 4..6, y 0..2: values 4, 5, 14, 15 average 9.5, rounds to 10.
        assert_eq!(cells[0].bgra, [10, 10, 10, 255]);
    }

    #[test]
    fn a_huge_block_size_does_not_wrap() {
        let still = ramp(8, 8);
        let cells = blocks(&still, 8, 8, rect(2.0, 2.0, 6.0, 6.0), u32::MAX - 3);
        assert_eq!(cells.len(), 1);
        assert_eq!((cells[0].left, cells[0].top, cells[0].right, cells[0].bottom), (2, 2, 6, 6));
        assert_eq!(clamp_block(u32::MAX - 3), 20);
        assert_eq!((clamp_block(0), clamp_block(9), clamp_block(11), clamp_block(12)), (8, 8, 12, 12));
    }

    #[test]
    fn nothing_comes_of_an_empty_or_off_still_request() {
        let still = ramp(8, 8);
        assert!(blocks(&still, 8, 8, rect(20.0, 20.0, 30.0, 30.0), 4).is_empty());
        assert!(blocks(&still, 8, 8, rect(0.0, 0.0, 8.0, 8.0), 0).is_empty());
        assert!(blocks(&still[..10], 8, 8, rect(0.0, 0.0, 8.0, 8.0), 4).is_empty());
    }
}
