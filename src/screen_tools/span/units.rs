//! Hexspan's two units. Screen pixels are exact on every screen. Scaled
//! pixels (DIP) are a length at 100 percent, what a browser at 100 percent
//! zoom counts as CSS pixels: screen pixels times 96 over the screen's own
//! DPI. A length is shown whole when it is and to one decimal otherwise, so
//! 301 screen pixels at 125 percent read 240.8.

/// The DPI of a screen at 100 percent.
pub const STANDARD_DPI: u32 = 96;

/// The unit a measurement reads in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(test), expect(dead_code, reason = "no measurement is read yet"))]
pub enum Unit {
    /// The screen's own pixels.
    ScreenPixels,
    /// Pixels at 100 percent (DIP).
    ScaledPixels,
}

/// A length of `pixels` screen pixels on a screen of `dpi`, in `unit`.
pub fn in_unit(pixels: f64, unit: Unit, dpi: u32) -> f64 {
    match unit {
        Unit::ScreenPixels => pixels,
        Unit::ScaledPixels => pixels * f64::from(STANDARD_DPI) / f64::from(dpi.max(1)),
    }
}

/// A screen's scale in percent, as Windows names it: 120 DPI is 125.
#[cfg_attr(not(test), expect(dead_code, reason = "no readout names a screen's scale yet"))]
pub fn scale_percent(dpi: u32) -> u32 {
    (dpi * 100 + STANDARD_DPI / 2) / STANDARD_DPI
}

/// How many decimals a length shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(test), expect(dead_code, reason = "no measurement is read yet"))]
pub enum Decimals {
    /// Whole when its tenth is zero, else one: sizes and level or upright
    /// lines, so an exact length in either unit stays whole.
    WholeWhenExact,
    /// Always one: a slanted line, whose length is never a pixel count.
    AlwaysOne,
}

/// A length as text, rounded to a tenth and written with `decimal_mark`.
// An exact scaled length stays whole ("200 x 80"), and the copy follows the
// chosen unit; neither always shows a decimal nor always copies screen pixels.
pub fn number_text(length: f64, decimals: Decimals, decimal_mark: char) -> String {
    let tenths = (length.max(0.0) * 10.0).round() as u64;
    if decimals == Decimals::WholeWhenExact && tenths % 10 == 0 {
        format!("{}", tenths / 10)
    } else {
        format!("{}{decimal_mark}{}", tenths / 10, tenths % 10)
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Decimals, Unit, in_unit, number_text, scale_percent};

    const EXACT: Decimals = Decimals::WholeWhenExact;

    #[test]
    fn scaled_pixels_divide_by_the_screen_s_own_scale() {
        assert_eq!(in_unit(300.0, Unit::ScaledPixels, 144), 200.0);
        assert_eq!(in_unit(300.0, Unit::ScreenPixels, 144), 300.0);
        assert_eq!(in_unit(300.0, Unit::ScaledPixels, 96), 300.0);
        assert_eq!(number_text(in_unit(301.0, Unit::ScaledPixels, 120), EXACT, '.'), "240.8");
    }

    #[test]
    fn a_length_shows_whole_or_to_one_decimal_in_the_language_s_mark() {
        assert_eq!(number_text(240.8, EXACT, '.'), "240.8");
        assert_eq!(number_text(240.8, EXACT, ','), "240,8", "the screen's readout in French");
        assert_eq!(number_text(200.0, EXACT, ','), "200", "a whole length has no decimal");
        assert_eq!(number_text(200.666, EXACT, '.'), "200.7");
        assert_eq!(number_text(240.96, EXACT, '.'), "241", "a tenth that rounds whole is shown whole");
        assert_eq!(number_text(0.0, EXACT, '.'), "0");
    }

    #[test]
    fn a_slanted_length_always_shows_one_decimal() {
        assert_eq!(number_text(240.96, Decimals::AlwaysOne, '.'), "241.0");
        assert_eq!(number_text(240.96, Decimals::AlwaysOne, ','), "241,0", "the French readout");
        assert_eq!(number_text(500.0, Decimals::AlwaysOne, '.'), "500.0");
        assert_eq!(number_text(141.42, Decimals::AlwaysOne, '.'), "141.4");
    }

    #[test]
    fn a_screen_s_scale_reads_as_windows_names_it() {
        assert_eq!(scale_percent(96), 100);
        assert_eq!(scale_percent(120), 125);
        assert_eq!(scale_percent(144), 150);
        assert_eq!(scale_percent(168), 175);
        assert_eq!(scale_percent(240), 250);
    }
}
