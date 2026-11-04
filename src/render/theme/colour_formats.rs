//! A colour with an alpha, written as HEX, `rgb()`, `rgba()`, `hsl()`,
//! `hsla()`, `hsv()` and `cmyk()`, and read back from any of them (see
//! `colour_parse`). The opaque texts are `Rgb8`'s, so a colour reads the same
//! wherever it is shown. Pure std: no UI, so Start and any converter share it.

// -- Crate Imports --
use super::color_math::Rgb8;

/// Alpha 1, as a byte.
pub const OPAQUE: u8 = 255;

/// The format a text was written in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColourFormat {
    Hex,
    Rgb,
    Hsl,
    Hsv,
    Cmyk,
}

/// An 8-bit sRGB colour and its alpha, `0` clear to `255` opaque.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Colour {
    pub rgb: Rgb8,
    pub alpha: u8,
}

impl Colour {
    /// `#RRGGBB`, or `#RRGGBBAA` when the colour is not opaque.
    pub fn hex_text(self) -> String {
        match self.alpha {
            OPAQUE => self.rgb.hex_text(),
            alpha => format!("{}{alpha:02X}", self.rgb.hex_text()),
        }
    }

    /// `rgb(242, 140, 40)`; alpha is left out.
    pub fn rgb_text(self) -> String {
        self.rgb.rgb_text()
    }

    /// `rgba(242, 140, 40, 0.5)`, alpha always written.
    pub fn rgba_text(self) -> String {
        let Rgb8 { red, green, blue } = self.rgb;
        format!("rgba({red}, {green}, {blue}, {})", alpha_text(self.alpha))
    }

    /// `hsl(30, 89%, 55%)`, or `hsla(30, 89%, 55%, 0.5)` when the colour is
    /// not opaque.
    pub fn hsl_text(self) -> String {
        if self.alpha == OPAQUE {
            return self.rgb.hsl_text();
        }
        let (hue, saturation, lightness) = self.rgb.hsl_parts();
        format!("hsla({hue}, {saturation}%, {lightness}%, {})", alpha_text(self.alpha))
    }

    /// `hsv(30, 83%, 95%)`; HSV has no alpha form.
    pub fn hsv_text(self) -> String {
        self.rgb.hsv_text()
    }

    /// `cmyk(0%, 42%, 83%, 5%)`; CMYK has no alpha form.
    pub fn cmyk_text(self) -> String {
        self.rgb.cmyk_text()
    }
}

/// Alpha as CSS writes it: `0` to `1`, the fewest decimals (two, else three)
/// that read back as the same byte, trailing zeros cut.
pub fn alpha_text(alpha: u8) -> String {
    let byte = i64::from(alpha);
    let shown_at = |scale: i64| (2 * byte * scale + 255) / 510;
    let reads_back = |shown: i64, scale: i64| (2 * shown * 255 + scale) / (2 * scale) == byte;
    let (shown, scale, width) = if reads_back(shown_at(100), 100) {
        (shown_at(100), 100, 2)
    } else {
        (shown_at(1000), 1000, 3)
    };
    let text = format!("{}.{:0width$}", shown / scale, shown % scale);
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}
