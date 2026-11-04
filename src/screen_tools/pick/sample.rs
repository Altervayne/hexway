//! The colour a pick takes: the pixel under the pointer, or the average of
//! the square of pixels round it. A side of 1 is exactly the frozen pixel.
//! A larger square averages each channel over the pixels it holds, and
//! rounds half up, so a pick is never a channel off a hand count. The square
//! stays on the pointer's screen: pixels of a neighbouring screen, at another
//! scale, never mix in, and the square is cut at the screen's edges.

// -- Crate Imports --
use super::super::session::frame_set::{Pixel, PixelSource, VirtualPoint, VirtualRect};

/// The square of pixels a pick at `centre` averages: `side` pixels across (an
/// even side reads as the odd one below it), cut to `screen`.
pub fn sample_square(centre: VirtualPoint, side: u8, screen: VirtualRect) -> VirtualRect {
    let reach = i32::from(side.max(1) - 1) / 2;
    VirtualRect {
        left: (centre.x - reach).max(screen.left),
        top: (centre.y - reach).max(screen.top),
        right: (centre.x + reach + 1).min(screen.right),
        bottom: (centre.y + reach + 1).min(screen.bottom),
    }
}

/// The colour at `centre`, averaged over its `sample_square` on `screen`.
/// `None` where `source` holds no pixel at `centre`.
pub fn picked_colour(source: &impl PixelSource, screen: VirtualRect, centre: VirtualPoint, side: u8) -> Option<Pixel> {
    let middle = source.pixel(centre)?;
    let square = sample_square(centre, side, screen);
    if square.right - square.left <= 1 && square.bottom - square.top <= 1 {
        return Some(middle);
    }
    let mut sums = [0u32; 3];
    let mut count = 0u32;
    for y in square.top..square.bottom {
        for x in square.left..square.right {
            if let Some(pixel) = source.pixel(VirtualPoint { x, y }) {
                sums[0] += u32::from(pixel.red);
                sums[1] += u32::from(pixel.green);
                sums[2] += u32::from(pixel.blue);
                count += 1;
            }
        }
    }
    let mean = |sum: u32| ((2 * sum + count) / (2 * count)) as u8;
    Some(Pixel { red: mean(sums[0]), green: mean(sums[1]), blue: mean(sums[2]) })
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{picked_colour, sample_square};
    use crate::screen_tools::session::frame_set::{Frame, FrameSet, Pixel, PixelSource, VirtualPoint, VirtualRect};
    use crate::screen_tools::test_support::{GREY, ORANGE, point, solid};

    /// The colour at `at` averaged over `side`, on the screen of `frame`.
    fn pick(frame: &Frame<Vec<u8>>, at: VirtualPoint, side: u8) -> Option<Pixel> {
        picked_colour(frame, frame.bounds(), at, side)
    }

    /// A 5 x 5 frame at (10, 20) whose pixel (column, row) is grey
    /// `10 * (row * 5 + column)`.
    fn ramp() -> Frame<Vec<u8>> {
        let bytes = (0..25u8).flat_map(|index| [10 * index, 10 * index, 10 * index, 255]).collect();
        Frame::new(point(10, 20), 5, 5, 96, bytes).expect("a whole frame")
    }

    fn level(pixel: Pixel) -> u8 {
        assert_eq!((pixel.red, pixel.green), (pixel.blue, pixel.blue), "a grey");
        pixel.red
    }

    #[test]
    fn a_side_of_one_is_exactly_the_pixel_under_the_pointer() {
        let frame = solid((0, 0), (4, 4), 96, ORANGE);
        assert_eq!(pick(&frame, point(2, 1), 1), Some(ORANGE));
        assert_eq!(pick(&frame, point(2, 1), 0), Some(ORANGE), "no side reads as one");
        let ramp = ramp();
        assert_eq!(level(pick(&ramp, point(12, 22), 1).unwrap()), 120);
    }

    #[test]
    fn a_square_averages_each_channel_and_rounds_half_up() {
        let ramp = ramp();
        // The 3 x 3 round (2, 2) holds 60..80, 110..130 and 160..180 in steps
        // of ten: their mean is the centre, 120.
        assert_eq!(level(pick(&ramp, point(12, 22), 3).unwrap()), 120);
        // The 3 x 3 round (1, 1) holds 0, 10, 20, 50, 60, 70, 100, 110, 120:
        // 540 over 9 is exactly 60.
        assert_eq!(level(pick(&ramp, point(11, 21), 3).unwrap()), 60);
        // Two pixels in a corner square: 1 and 2 average 1.5, which rounds to 2.
        let pair = Frame::new(point(0, 0), 2, 1, 96, vec![1, 1, 1, 255, 2, 2, 2, 255]).unwrap();
        assert_eq!(level(pick(&pair, point(0, 0), 3).unwrap()), 2);
        let third = Frame::new(point(0, 0), 3, 1, 96, vec![1, 1, 1, 255, 1, 1, 1, 255, 2, 2, 2, 255]).unwrap();
        assert_eq!(level(pick(&third, point(1, 0), 3).unwrap()), 1, "4 over 3 is 1.33");
    }

    #[test]
    fn the_square_is_cut_at_the_screen_s_edges_and_an_empty_spot_has_no_colour() {
        let ramp = ramp();
        // The top-left corner pixel with a 5 x 5 square holds 0..20, 50..70, 100..120.
        assert_eq!(level(pick(&ramp, point(10, 20), 5).unwrap()), 60);
        assert_eq!(pick(&ramp, point(9, 20), 3), None);
        let screen = VirtualRect { left: 10, top: 20, right: 15, bottom: 25 };
        let square = sample_square(point(10, 20), 5, screen);
        assert_eq!(square, VirtualRect { left: 10, top: 20, right: 13, bottom: 23 });
    }

    #[test]
    fn a_square_never_reaches_the_neighbouring_screen() {
        let desk = FrameSet::new(vec![solid((0, 0), (2, 2), 96, GREY), solid((2, 0), (2, 2), 96, ORANGE)]);
        let grey_screen = VirtualRect { left: 0, top: 0, right: 2, bottom: 2 };
        // Beside the seam on the grey screen, only its own pixels count.
        let near = picked_colour(&desk, grey_screen, point(1, 0), 3);
        assert_eq!(near, Some(GREY), "no orange from the screen beside it");
        let own = desk.pixel(point(2, 0));
        assert_eq!(picked_colour(&desk, VirtualRect { left: 2, top: 0, right: 4, bottom: 2 }, point(2, 0), 3), own);
    }
}
