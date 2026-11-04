//! The text a measurement copies: code, the same in every language. Numbers
//! only, a decimal point and the ASCII `x`, no unit ("300 x 120", "240.8"),
//! so it pastes into CSS or a design tool as it is. The readout on screen
//! writes the decimal the person's language uses; the clipboard never does.

// -- Crate Imports --
use super::measure::Reading;
use super::units::{Unit, in_unit, number_text};

/// The text that copies `reading`, taken on a screen of `dpi`, in `unit`.
#[cfg_attr(not(test), expect(dead_code, reason = "no measurement is copied yet"))]
pub fn copy_text(reading: Reading, unit: Unit, dpi: u32) -> String {
    let number = |pixels: f64| number_text(in_unit(pixels, unit, dpi), reading.decimals(), '.');
    match reading {
        Reading::Size { width, height } => format!("{} x {}", number(f64::from(width)), number(f64::from(height))),
        Reading::Length { pixels, .. } => number(pixels),
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::copy_text;
    use crate::screen_tools::span::measure::Reading;
    use crate::screen_tools::span::units::{Decimals, Unit, in_unit, number_text};

    const SWATCH: Reading = Reading::Size { width: 300, height: 120 };

    fn slanted(pixels: f64) -> Reading {
        Reading::Length { pixels, straight: false }
    }

    #[test]
    fn a_size_copies_as_two_numbers_and_an_ascii_x() {
        assert_eq!(copy_text(SWATCH, Unit::ScreenPixels, 144), "300 x 120");
        assert_eq!(copy_text(SWATCH, Unit::ScaledPixels, 144), "200 x 80", "the same swatch at 150 percent");
        assert_eq!(copy_text(SWATCH, Unit::ScaledPixels, 96), "300 x 120");
    }

    #[test]
    fn a_length_at_125_percent_copies_with_a_decimal_point_in_every_language() {
        let line = Reading::Length { pixels: 301.0, straight: true };
        assert_eq!(copy_text(line, Unit::ScaledPixels, 120), "240.8");
        assert_eq!(copy_text(line, Unit::ScreenPixels, 120), "301");
        // The French readout shows a comma; what it copies does not change.
        assert_eq!(number_text(in_unit(301.0, Unit::ScaledPixels, 120), Decimals::WholeWhenExact, ','), "240,8");
        assert!(!copy_text(line, Unit::ScaledPixels, 120).contains(','));
    }

    #[test]
    fn a_slanted_length_copies_to_one_decimal() {
        assert_eq!(copy_text(slanted(500.0), Unit::ScreenPixels, 96), "500.0");
        assert_eq!(copy_text(slanted(240.96), Unit::ScreenPixels, 96), "241.0");
        assert_eq!(copy_text(slanted(2.0f64.sqrt() * 100.0), Unit::ScreenPixels, 96), "141.4");
        assert_eq!(copy_text(slanted(300.0), Unit::ScaledPixels, 144), "200.0", "in either unit");
        // The French readout of the same length; the copy keeps its point.
        assert_eq!(number_text(240.96, slanted(240.96).decimals(), ','), "241,0");
        let size = Reading::Size { width: 301, height: 151 };
        assert_eq!(copy_text(size, Unit::ScaledPixels, 120), "240.8 x 120.8");
        assert_eq!(copy_text(SWATCH, Unit::ScaledPixels, 144), "200 x 80", "an exact size stays whole");
    }
}
