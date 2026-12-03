//! The area a recording covers, as an encoder takes it. It lies on one
//! screen, in that screen's physical pixels from its top-left corner, so a
//! change on another screen never moves it. The area is the one chosen,
//! clamped to its screen: a side at a screen edge stays there, so the full
//! screen is recorded whole, and the border that cannot be drawn outside it
//! is drawn over its edge, left out of captures. Width and height are
//! rounded down to even, as 4:2:0 colour needs, and an area under 64 x 64 is
//! refused. What is encoded is the area scaled down to fit the encoder's
//! limit when it is larger, its proportions kept and its sides even again.

// -- Crate Imports --
use super::crop::fit_within;
use crate::screen_tools::VirtualRect;

/// The smallest width and height recorded.
pub const MINIMUM_SIDE: u32 = 64;

/// The largest frame a hardware H.264 encoder takes: level 5.2's 4096 x 2304,
/// either way round.
pub const HARDWARE_LIMIT: EncoderLimit = EncoderLimit { longest: 4096, shortest: 2304 };

/// The software encoder's cap: 1080p, either way round.
pub const SOFTWARE_LIMIT: EncoderLimit = EncoderLimit { longest: 1920, shortest: 1080 };

/// The largest frame an encoder is given, by its longer and shorter side.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EncoderLimit {
    pub longest: u32,
    pub shortest: u32,
}

/// A recorded area, in its screen's physical pixels from the screen's
/// top-left corner; width and height even.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RecordArea {
    pub left: u32,
    pub top: u32,
    pub width: u32,
    pub height: u32,
}

/// The area recorded for `area` chosen on `screen`, both on the virtual
/// desktop. None when what is left on the screen is under the minimum.
/// Ruling an area it already gave returns it unchanged.
pub fn recorded_area(area: VirtualRect, screen: VirtualRect) -> Option<RecordArea> {
    let screen_width = i64::from(screen.right) - i64::from(screen.left);
    let screen_height = i64::from(screen.bottom) - i64::from(screen.top);
    let side = |from: i32, origin: i32, extent: i64| (i64::from(from) - i64::from(origin)).clamp(0, extent);
    let left = side(area.left, screen.left, screen_width);
    let top = side(area.top, screen.top, screen_height);
    let right = side(area.right, screen.left, screen_width);
    let bottom = side(area.bottom, screen.top, screen_height);
    let even = |length: i64| if length > 0 { length & !1 } else { 0 };
    let (width, height) = (even(right - left), even(bottom - top));
    let minimum = i64::from(MINIMUM_SIDE);
    (width >= minimum && height >= minimum).then_some(RecordArea {
        left: left as u32,
        top: top as u32,
        width: width as u32,
        height: height as u32,
    })
}

/// The frame size `width` by `height` is encoded at under `limit`: the same
/// when it fits, else scaled down with its proportions kept, sides rounded
/// down to even and never under the minimum.
pub fn encoded_size(width: u32, height: u32, limit: EncoderLimit) -> (u32, u32) {
    let (mut width, mut height) = fit_within(width, height, limit.longest);
    let (longer, shorter) = (width.max(height), width.min(height));
    if shorter > limit.shortest {
        // The longer side the shorter one reaches its cap at, rounded down,
        // so the shorter side rounds to the cap at most.
        let longest = (u64::from(longer) * u64::from(limit.shortest) / u64::from(shorter)) as u32;
        (width, height) = fit_within(width, height, longest);
    }
    let even = |side: u32| (side & !1).max(MINIMUM_SIDE);
    (even(width), even(height))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{EncoderLimit, HARDWARE_LIMIT, MINIMUM_SIDE, RecordArea, SOFTWARE_LIMIT, encoded_size, recorded_area};
    use crate::screen_tools::VirtualRect;

    fn rect(left: i32, top: i32, right: i32, bottom: i32) -> VirtualRect {
        VirtualRect { left, top, right, bottom }
    }

    fn area(left: u32, top: u32, width: u32, height: u32) -> RecordArea {
        RecordArea { left, top, width, height }
    }

    const SCREEN: VirtualRect = VirtualRect { left: 0, top: 0, right: 1920, bottom: 1080 };

    #[test]
    fn an_area_inside_the_screen_keeps_its_place_and_is_rounded_down_to_even() {
        assert_eq!(recorded_area(rect(100, 50, 741, 531), SCREEN), Some(area(100, 50, 640, 480)));
        assert_eq!(recorded_area(rect(100, 50, 740, 530), SCREEN), Some(area(100, 50, 640, 480)));
    }

    #[test]
    fn the_area_is_relative_to_its_screen_wherever_that_screen_is() {
        let left_screen = rect(-2560, -200, 0, 1240);
        assert_eq!(recorded_area(rect(-2460, -100, -1820, 380), left_screen), Some(area(100, 100, 640, 480)));
    }

    #[test]
    fn a_side_at_a_screen_edge_stays_there_and_the_full_screen_is_recorded_whole() {
        assert_eq!(recorded_area(SCREEN, SCREEN), Some(area(0, 0, 1920, 1080)));
        assert_eq!(recorded_area(rect(1, 200, 801, 600), SCREEN), Some(area(1, 200, 800, 400)));
        assert_eq!(recorded_area(rect(-50, -50, 2000, 1200), SCREEN), Some(area(0, 0, 1920, 1080)), "kept on the screen");
    }

    #[test]
    fn the_full_screen_of_a_second_screen_at_negative_coordinates_is_recorded_whole() {
        let left_screen = rect(-2560, -200, 0, 1240);
        assert_eq!(recorded_area(left_screen, left_screen), Some(area(0, 0, 2560, 1440)));
        assert_eq!(recorded_area(rect(-2560, -200, -1000, 300), left_screen), Some(area(0, 0, 1560, 500)));
    }

    #[test]
    fn an_area_under_the_minimum_or_off_its_screen_is_refused() {
        assert_eq!(recorded_area(rect(10, 10, 74, 74), SCREEN), Some(area(10, 10, 64, 64)));
        assert_eq!(recorded_area(rect(10, 10, 73, 200), SCREEN), None, "62 wide once even");
        assert_eq!(recorded_area(rect(0, 0, 63, 66), SCREEN), None, "62 wide once even at the edge");
        assert_eq!(recorded_area(rect(3000, 0, 3500, 500), SCREEN), None);
        assert_eq!(recorded_area(rect(500, 500, 400, 400), SCREEN), None, "inside out");
    }

    #[test]
    fn ruling_a_ruled_area_changes_nothing() {
        for chosen in [rect(0, 0, 1920, 1080), rect(1, 2, 333, 999), rect(77, 3, 1917, 1077), rect(4, 4, 101, 101)] {
            let Some(once) = recorded_area(chosen, SCREEN) else { continue };
            let again = rect(once.left as i32, once.top as i32, (once.left + once.width) as i32, (once.top + once.height) as i32);
            assert_eq!(recorded_area(again, SCREEN), Some(once), "{chosen:?}");
        }
    }

    #[test]
    fn a_frame_within_the_limit_is_encoded_as_it_is() {
        assert_eq!(encoded_size(1914, 1074, HARDWARE_LIMIT), (1914, 1074));
        assert_eq!(encoded_size(3840, 2160, HARDWARE_LIMIT), (3840, 2160));
        assert_eq!(encoded_size(2160, 3840, HARDWARE_LIMIT), (2160, 3840), "portrait fits either way round");
        assert_eq!(encoded_size(1920, 1080, SOFTWARE_LIMIT), (1920, 1080));
    }

    #[test]
    fn a_larger_frame_scales_down_to_fit_with_its_proportions_and_even_sides() {
        assert_eq!(encoded_size(5120, 1440, HARDWARE_LIMIT), (4096, 1152));
        assert_eq!(encoded_size(5120, 2880, HARDWARE_LIMIT), (4096, 2304));
        assert_eq!(encoded_size(3840, 2160, SOFTWARE_LIMIT), (1920, 1080));
        assert_eq!(encoded_size(1440, 2560, SOFTWARE_LIMIT), (1080, 1920));
        assert_eq!(encoded_size(2000, 2000, SOFTWARE_LIMIT), (1080, 1080), "the shorter side is the cap");
        let (width, height) = encoded_size(2561, 1441, SOFTWARE_LIMIT);
        assert!(width % 2 == 0 && height % 2 == 0 && width <= 1920 && height <= 1080, "{width} x {height}");
    }

    #[test]
    fn a_very_long_thin_frame_never_goes_under_the_minimum() {
        let limit = EncoderLimit { longest: 1920, shortest: 1080 };
        assert_eq!(encoded_size(4096, 64, limit), (1920, MINIMUM_SIDE));
    }
}
