//! The crop of a video, in source pixels. The encoder takes only even sizes
//! and has a least picture, so a crop is cut to the source, brought to even
//! sides and refused under 64 by 64: it can only ever shrink the picture.

// -- Crate Imports --
use super::limits::Refusal;
use crate::screen_tools::session::frame_set::VirtualRect;

/// The least width and height of a video crop, in pixels.
pub const MIN_CROP_SIDE: i32 = 64;

/// `area` as a video of `width` by `height` keeps it: cut to the picture, its
/// top-left corner brought down to even and its sides to even lengths, always
/// inside the picture. `Refusal::CropTooSmall` when a side comes under
/// `MIN_CROP_SIDE`, or none of the picture is in `area`.
pub fn fit(area: VirtualRect, width: u32, height: u32) -> Result<VirtualRect, Refusal> {
    let right = i64::from(area.right).min(i64::from(width));
    let bottom = i64::from(area.bottom).min(i64::from(height));
    let left = i64::from(area.left).max(0) & !1;
    let top = i64::from(area.top).max(0) & !1;
    let (across, down) = ((right - left) & !1, (bottom - top) & !1);
    if across < i64::from(MIN_CROP_SIDE) || down < i64::from(MIN_CROP_SIDE) {
        return Err(Refusal::CropTooSmall);
    }
    // Every number is inside the picture, so inside `i32`.
    Ok(VirtualRect { left: left as i32, top: top as i32, right: (left + across) as i32, bottom: (top + down) as i32 })
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{MIN_CROP_SIDE, fit};
    use crate::screen_tools::session::frame_set::VirtualRect;
    use crate::screen_tools::snap::editor::limits::Refusal;

    fn rect(left: i32, top: i32, right: i32, bottom: i32) -> VirtualRect {
        VirtualRect { left, top, right, bottom }
    }

    #[test]
    fn a_crop_has_even_sides_and_an_even_corner() {
        assert_eq!(fit(rect(100, 100, 500, 400), 1920, 1080), Ok(rect(100, 100, 500, 400)), "already even");
        assert_eq!(fit(rect(101, 103, 501, 403), 1920, 1080), Ok(rect(100, 102, 500, 402)), "the corner down to even, the sides even");
        assert_eq!(fit(rect(0, 0, 333, 201), 1920, 1080), Ok(rect(0, 0, 332, 200)));
        let kept = fit(rect(13, 7, 999, 777), 1920, 1080).unwrap();
        assert!((kept.right - kept.left) % 2 == 0 && (kept.bottom - kept.top) % 2 == 0 && kept.left % 2 == 0 && kept.top % 2 == 0);
    }

    #[test]
    fn a_crop_is_cut_to_the_picture_first() {
        assert_eq!(fit(rect(-50, -50, 5000, 5000), 1920, 1080), Ok(rect(0, 0, 1920, 1080)));
        assert_eq!(fit(rect(1000, 500, 4000, 4000), 1920, 1080), Ok(rect(1000, 500, 1920, 1080)));
        assert_eq!(fit(rect(0, 0, 1921, 1081), 1921, 1081), Ok(rect(0, 0, 1920, 1080)), "an odd picture keeps an even crop");
        assert_eq!(fit(rect(1, 1, 1921, 1081), 1921, 1081), Ok(rect(0, 0, 1920, 1080)));
    }

    #[test]
    fn a_crop_under_the_least_size_or_off_the_picture_is_refused() {
        assert_eq!(MIN_CROP_SIDE, 64);
        assert_eq!(fit(rect(0, 0, 64, 64), 1920, 1080), Ok(rect(0, 0, 64, 64)), "the least is allowed");
        assert_eq!(fit(rect(0, 0, 63, 64), 1920, 1080), Err(Refusal::CropTooSmall));
        assert_eq!(fit(rect(0, 0, 64, 63), 1920, 1080), Err(Refusal::CropTooSmall));
        assert_eq!(fit(rect(1, 0, 65, 64), 1920, 1080), Ok(rect(0, 0, 64, 64)), "the corner's step down does not shrink it");
        assert_eq!(fit(rect(1900, 0, 3000, 500), 1920, 1080), Err(Refusal::CropTooSmall), "clamped under the least");
        assert_eq!(fit(rect(2000, 0, 3000, 500), 1920, 1080), Err(Refusal::CropTooSmall), "none of the picture");
        assert_eq!(fit(rect(500, 500, 100, 100), 1920, 1080), Err(Refusal::CropTooSmall), "backwards");
        assert_eq!(fit(rect(0, 0, 100, 100), 50, 50), Err(Refusal::CropTooSmall), "a picture under the least");
    }
}
