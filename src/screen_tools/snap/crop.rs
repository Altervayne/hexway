//! Cutting a picture out of the frozen frames. A region, one screen or every
//! screen is the same cut: each frame contributes the rows it holds, at its
//! physical origin and in its own pixels, never resampled. Where the area
//! reaches past every screen, as in the gap beside a shorter screen, the
//! picture holds a transparent pixel (alpha 0). Pixels are premultiplied BGRA,
//! top row first, as the frames hold them.

// -- Crate Imports --
use crate::screen_tools::{FrameSet, VirtualRect};

/// The most pixels one picture may hold; a larger area is refused rather
/// than allocated.
pub const MAXIMUM_PIXELS: usize = 1 << 27;

/// A cut picture: four bytes a pixel, rows top to bottom.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub bytes: Vec<u8>,
}

/// The pixels of `area` (desktop pixels, right and bottom exclusive), or
/// `None` when the area is empty, too large, or touches no frame.
pub fn crop<Pixels: AsRef<[u8]>>(frames: &FrameSet<Pixels>, area: VirtualRect) -> Option<Picture> {
    let width = usize::try_from(i64::from(area.right) - i64::from(area.left)).ok().filter(|side| *side > 0)?;
    let height = usize::try_from(i64::from(area.bottom) - i64::from(area.top)).ok().filter(|side| *side > 0)?;
    let pixels = width.checked_mul(height).filter(|count| *count <= MAXIMUM_PIXELS)?;
    let mut bytes = vec![0u8; pixels * 4];
    let mut drew = false;
    for frame in frames.frames() {
        let bounds = frame.bounds();
        let (left, right) = (area.left.max(bounds.left), area.right.min(bounds.right));
        let (top, bottom) = (area.top.max(bounds.top), area.bottom.min(bounds.bottom));
        if left >= right || top >= bottom {
            continue;
        }
        drew = true;
        let frame_width = (bounds.right - bounds.left) as usize;
        let run = (right - left) as usize * 4;
        let source = frame.pixels().as_ref();
        for row in top..bottom {
            let from = ((row - bounds.top) as usize * frame_width + (left - bounds.left) as usize) * 4;
            let to = ((row - area.top) as usize * width + (left - area.left) as usize) * 4;
            bytes[to..to + run].copy_from_slice(&source[from..from + run]);
        }
    }
    drew.then_some(Picture { width: width as u32, height: height as u32, bytes })
}

/// The smallest rectangle holding every frame, or `None` with no frame.
pub fn desktop_bounds<Pixels: AsRef<[u8]>>(frames: &FrameSet<Pixels>) -> Option<VirtualRect> {
    frames.frames().iter().map(|frame| frame.bounds()).reduce(|whole, bounds| VirtualRect {
        left: whole.left.min(bounds.left),
        top: whole.top.min(bounds.top),
        right: whole.right.max(bounds.right),
        bottom: whole.bottom.max(bounds.bottom),
    })
}

/// Every screen as one picture, each at its place, the gaps transparent.
pub fn stitch<Pixels: AsRef<[u8]>>(frames: &FrameSet<Pixels>) -> Option<Picture> {
    crop(frames, desktop_bounds(frames)?)
}

/// `width` by `height` scaled down to fit `longest` on its longer side, the
/// ratio kept and neither side under one pixel. A picture already within
/// `longest` keeps its size: nothing is enlarged.
pub fn fit_within(width: u32, height: u32, longest: u32) -> (u32, u32) {
    let current = width.max(height);
    if current <= longest || current == 0 || longest == 0 {
        return (width, height);
    }
    let scaled = |side: u32| ((u64::from(side) * u64::from(longest) + u64::from(current) / 2) / u64::from(current)).max(1) as u32;
    (scaled(width), scaled(height))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{crop, desktop_bounds, fit_within, stitch};
    use crate::screen_tools::test_support::{GREY, ORANGE, TEAL, painted, solid};
    use crate::screen_tools::{FrameSet, VirtualRect};

    fn area(left: i32, top: i32, right: i32, bottom: i32) -> VirtualRect {
        VirtualRect { left, top, right, bottom }
    }

    fn pixel_at(bytes: &[u8], width: u32, x: u32, y: u32) -> [u8; 4] {
        let start = (y as usize * width as usize + x as usize) * 4;
        bytes[start..start + 4].try_into().expect("four bytes")
    }

    #[test]
    fn a_region_holds_the_rows_it_covers_and_nothing_else() {
        let spot = area(12, 7, 14, 9);
        let frames = FrameSet::new(vec![painted((0, 0), (40, 20), 96, GREY, &[(spot, ORANGE)])]);
        let picture = crop(&frames, area(10, 5, 16, 11)).expect("a region on the screen");
        assert_eq!((picture.width, picture.height, picture.bytes.len()), (6, 6, 6 * 6 * 4));
        assert_eq!(pixel_at(&picture.bytes, 6, 2, 2), [20, 120, 240, 255], "the painted corner");
        assert_eq!(pixel_at(&picture.bytes, 6, 1, 2), [40, 40, 40, 255]);
        assert_eq!(pixel_at(&picture.bytes, 6, 4, 4), [40, 40, 40, 255]);
    }

    #[test]
    fn a_region_off_every_screen_or_empty_is_refused() {
        let frames = FrameSet::new(vec![solid((0, 0), (10, 10), 96, GREY)]);
        assert_eq!(crop(&frames, area(20, 20, 30, 30)), None);
        assert_eq!(crop(&frames, area(5, 5, 5, 9)), None);
        assert_eq!(crop(&frames, area(9, 9, 3, 3)), None);
        assert_eq!(crop(&frames, area(0, 0, i32::MAX, i32::MAX)), None, "past the pixel cap");
    }

    #[test]
    fn a_region_across_two_screens_takes_each_screen_s_own_pixels() {
        let frames = FrameSet::new(vec![solid((-10, 0), (10, 10), 144, GREY), solid((0, 0), (10, 10), 96, TEAL)]);
        let picture = crop(&frames, area(-4, 2, 4, 6)).expect("a region over the seam");
        assert_eq!(pixel_at(&picture.bytes, 8, 3, 0), [40, 40, 40, 255]);
        assert_eq!(pixel_at(&picture.bytes, 8, 4, 0), [128, 128, 0, 255]);
    }

    #[test]
    fn the_stitch_places_each_screen_at_its_origin_and_leaves_the_gaps_transparent() {
        let frames = FrameSet::new(vec![solid((0, 0), (4, 4), 144, GREY), solid((4, 0), (4, 2), 96, TEAL)]);
        assert_eq!(desktop_bounds(&frames), Some(area(0, 0, 8, 4)));
        let picture = stitch(&frames).expect("two screens");
        assert_eq!((picture.width, picture.height), (8, 4));
        assert_eq!(pixel_at(&picture.bytes, 8, 3, 3), [40, 40, 40, 255]);
        assert_eq!(pixel_at(&picture.bytes, 8, 5, 1), [128, 128, 0, 255]);
        for (x, y) in [(4, 2), (7, 3), (5, 3)] {
            assert_eq!(pixel_at(&picture.bytes, 8, x, y), [0, 0, 0, 0], "gap at {x},{y}");
        }
        let transparent = picture.bytes.chunks_exact(4).filter(|pixel| pixel[3] == 0).count();
        assert_eq!(transparent, 4 * 2, "only the gap under the shorter screen");
        assert_eq!(stitch(&FrameSet::<Vec<u8>>::new(Vec::new())), None);
    }

    #[test]
    fn a_picture_is_fitted_down_never_up() {
        assert_eq!(fit_within(1920, 1080, 960), (960, 540));
        assert_eq!(fit_within(1080, 1920, 960), (540, 960));
        assert_eq!(fit_within(300, 200, 960), (300, 200));
        assert_eq!(fit_within(4000, 1, 100), (100, 1), "a side never reaches zero");
        assert_eq!(fit_within(10, 10, 0), (10, 10));
    }
}
