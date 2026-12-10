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
/// zero or `pixels` is shorter than the still. What `scaled_blocks` gives for
/// a picture at the still's size, which the tests hold it to.
#[cfg(test)]
pub fn blocks(pixels: &[u8], width: u32, height: u32, area: StillRect, block: u32) -> Vec<Block> {
    if !holds(pixels, (width, height)) {
        return Vec::new();
    }
    grid((width, height), area, block, |left, top, right, bottom| average(pixels, width, left, top, right, bottom))
}

/// `blocks` of a still `still` pixels large, read from a picture of it
/// `width` by `height` pixels drawn over the whole still, as a video's frame
/// decoded at the view's size is: the cells lie on the still's grid, each
/// the average of the picture's pixels under it, at least one. The same as
/// `blocks` when the picture is the still's size.
pub fn scaled_blocks(pixels: &[u8], (width, height): (u32, u32), still: (u32, u32), area: StillRect, block: u32) -> Vec<Block> {
    if !holds(pixels, (width, height)) || still.0 == 0 || still.1 == 0 {
        return Vec::new();
    }
    // A still edge in the picture's pixels: rounded down for a near edge,
    // up for a far one, so the picture's pixels under a cell are all read.
    let near = |edge: u32, side: u32, of: u32| (u64::from(edge) * u64::from(side) / u64::from(of)) as u32;
    let far = |edge: u32, side: u32, of: u32| (u64::from(edge) * u64::from(side)).div_ceil(u64::from(of)) as u32;
    grid(still, area, block, |left, top, right, bottom| {
        let (from_x, from_y) = (near(left, width, still.0).min(width - 1), near(top, height, still.1).min(height - 1));
        let to_x = far(right, width, still.0).clamp(from_x + 1, width);
        let to_y = far(bottom, height, still.1).clamp(from_y + 1, height);
        average(pixels, width, from_x, from_y, to_x, to_y)
    })
}

/// Whether `pixels` hold a picture of `width` by `height` with a pixel.
fn holds(pixels: &[u8], (width, height): (u32, u32)) -> bool {
    let wanted = (width as usize).saturating_mul(height as usize).saturating_mul(4);
    width > 0 && height > 0 && pixels.len() >= wanted
}

/// The cells of a grid of `block` pixels from the corner of a still `width`
/// by `height` that `area` touches, each cut to the area, its colour from
/// `colour` over the whole cell held to the still.
fn grid((width, height): (u32, u32), area: StillRect, block: u32, colour: impl Fn(u32, u32, u32, u32) -> [u8; 4]) -> Vec<Block> {
    if block == 0 {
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
                bgra: colour(cell_left, cell_top, cell_right.min(width), cell_bottom.min(height)),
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
    use super::{blocks, clamp_block, scaled_blocks};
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
    fn a_picture_at_the_still_s_size_gives_the_still_s_cells_and_a_smaller_one_the_same_grid() {
        let still = ramp(40, 20);
        let area = rect(3.0, 2.0, 37.0, 19.0);
        assert_eq!(scaled_blocks(&still, (40, 20), (40, 20), area, 8), blocks(&still, 40, 20, area, 8));
        // Half the size: each picture pixel stands for two still pixels a side.
        let half: Vec<u8> = (0..10).flat_map(|y| (0..20).flat_map(move |x| [(x + 10 * y) as u8, 0, 0, 255])).collect();
        let cells = scaled_blocks(&half, (20, 10), (40, 20), area, 8);
        let spans: Vec<(u32, u32)> = cells.iter().map(|cell| (cell.left, cell.top)).collect();
        assert_eq!(spans.len(), 5 * 3, "the still's grid of 8, not the picture's");
        assert_eq!(spans[0], (3, 2));
        // Still cell x 8..16, y 0..8 is picture x 4..8, y 0..4: mean of x + 10y is 5.5 + 15, rounds to 21.
        assert_eq!(cells[1].bgra, [21, 0, 0, 255]);
        // A tiny picture still gives every cell a pixel.
        let one = [9, 9, 9, 255];
        assert!(scaled_blocks(&one, (1, 1), (40, 20), area, 8).iter().all(|cell| cell.bgra == [9, 9, 9, 255]));
        assert!(scaled_blocks(&half, (20, 10), (0, 20), area, 8).is_empty());
    }

    #[test]
    fn nothing_comes_of_an_empty_or_off_still_request() {
        let still = ramp(8, 8);
        assert!(blocks(&still, 8, 8, rect(20.0, 20.0, 30.0, 30.0), 4).is_empty());
        assert!(blocks(&still, 8, 8, rect(0.0, 0.0, 8.0, 8.0), 0).is_empty());
        assert!(blocks(&still[..10], 8, 8, rect(0.0, 0.0, 8.0, 8.0), 4).is_empty());
    }
}
