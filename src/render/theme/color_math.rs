//! Colour maths for the theme: 8-bit sRGB, HSL, WCAG relative luminance and
//! contrast, and hue distance. Pure std, so every guard is testable without a
//! renderer.

// -- Crate Imports --
use crate::render::color::Color;

// ########
// # Rgb8 #
// ########

/// `numerator` over `denominator` (both positive) rounded half up.
fn rounded(numerator: i64, denominator: i64) -> i64 {
    (2 * numerator + denominator) / (2 * denominator)
}

/// An opaque 8-bit sRGB colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgb8 {
    pub red: u8,
    pub green: u8,
    pub blue: u8,
}

impl Rgb8 {
    pub const fn new(red: u8, green: u8, blue: u8) -> Rgb8 {
        Rgb8 { red, green, blue }
    }

    /// The same colour as a drawing colour, opaque.
    pub const fn to_color(self) -> Color {
        Color::from_rgb8(self.red, self.green, self.blue)
    }

    /// The nearest 8-bit colour to an opaque drawing colour.
    pub fn from_color(color: Color) -> Rgb8 {
        let channel = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
        Rgb8::new(
            channel(color.red),
            channel(color.green),
            channel(color.blue),
        )
    }

    /// `#RRGGBB`, upper case: the one stored and copied HEX form.
    pub fn hex_text(self) -> String {
        crate::hex_text::hex_text(self.red, self.green, self.blue)
    }

    /// `rgb(242, 140, 40)`.
    pub fn rgb_text(self) -> String {
        format!("rgb({}, {}, {})", self.red, self.green, self.blue)
    }

    /// `hsl(30, 89%, 55%)`: each part rounded half up, the hue a whole turn
    /// short of 360. Worked in integers, so a part exactly between two
    /// whole numbers always rounds up, as a hand count does.
    pub fn hsl_text(self) -> String {
        let (hue, saturation, lightness) = self.hsl_parts();
        format!("hsl({hue}, {saturation}%, {lightness}%)")
    }

    /// `hsv(30, 83%, 95%)`, rounded as `hsl_text` is.
    pub fn hsv_text(self) -> String {
        let (hue, saturation, value) = self.hsv_parts();
        format!("hsv({hue}, {saturation}%, {value}%)")
    }

    /// `cmyk(0%, 42%, 83%, 5%)`: the naive device-independent formula, each
    /// part a whole percent, half up. Black is `cmyk(0%, 0%, 0%, 100%)`.
    pub fn cmyk_text(self) -> String {
        let (cyan, magenta, yellow, key) = self.cmyk_parts();
        format!("cmyk({cyan}%, {magenta}%, {yellow}%, {key}%)")
    }

    /// The channels widened, and the highest and lowest of them.
    fn wide(self) -> (i64, i64, i64, i64, i64) {
        let (red, green, blue) = (i64::from(self.red), i64::from(self.green), i64::from(self.blue));
        (red, green, blue, red.max(green).max(blue), red.min(green).min(blue))
    }

    /// The hue in whole degrees below 360, 0 for a grey.
    fn hue_degrees(self) -> i64 {
        let (red, green, blue, high, low) = self.wide();
        let spread = high - low;
        if spread == 0 {
            return 0;
        }
        let (toward, turn) = if high == red {
            (green - blue, 0)
        } else if high == green {
            (blue - red, 120)
        } else {
            (red - green, 240)
        };
        rounded((60 * toward + turn * spread).rem_euclid(360 * spread), spread) % 360
    }

    /// Hue in degrees, saturation and lightness in percent.
    pub(super) fn hsl_parts(self) -> (i64, i64, i64) {
        let (_, _, _, high, low) = self.wide();
        let (spread, sum) = (high - low, high + low);
        let lightness = rounded(100 * sum, 510);
        if spread == 0 {
            return (0, 0, lightness);
        }
        let room = if sum <= 255 { sum } else { 510 - sum };
        (self.hue_degrees(), rounded(100 * spread, room), lightness)
    }

    /// Hue in degrees, saturation and value in percent.
    pub(super) fn hsv_parts(self) -> (i64, i64, i64) {
        let (_, _, _, high, low) = self.wide();
        let saturation = if high == 0 { 0 } else { rounded(100 * (high - low), high) };
        (self.hue_degrees(), saturation, rounded(100 * high, 255))
    }

    /// Cyan, magenta, yellow and key in percent.
    pub(super) fn cmyk_parts(self) -> (i64, i64, i64, i64) {
        let (red, green, blue, high, _) = self.wide();
        if high == 0 {
            return (0, 0, 0, 100);
        }
        let ink = |channel: i64| rounded(100 * (high - channel), high);
        (ink(red), ink(green), ink(blue), rounded(100 * (255 - high), 255))
    }

    /// The colour with the share `kept` of its colourfulness and the
    /// luminance it has, so its contrast with any other stays.
    pub(super) fn faded(self, kept: f32) -> Rgb8 {
        let grey = relative_luminance(self);
        let [red, green, blue] = [self.red, self.green, self.blue].map(|channel| {
            let value = grey + (linear(channel) - grey) * kept;
            let coded = if value <= 0.003_130_8 { value * 12.92 } else { 1.055 * value.powf(1.0 / 2.4) - 0.055 };
            (coded * 255.0).round() as u8
        });
        Rgb8::new(red, green, blue)
    }

    pub fn to_hsl(self) -> Hsl {
        let red = f32::from(self.red) / 255.0;
        let green = f32::from(self.green) / 255.0;
        let blue = f32::from(self.blue) / 255.0;
        let maximum = red.max(green).max(blue);
        let minimum = red.min(green).min(blue);
        let lightness = (maximum + minimum) / 2.0;
        let chroma = maximum - minimum;
        if chroma == 0.0 {
            return Hsl {
                hue: 0.0,
                saturation: 0.0,
                lightness,
            };
        }
        let saturation = chroma / (1.0 - (2.0 * lightness - 1.0).abs());
        let sector = if maximum == red {
            ((green - blue) / chroma).rem_euclid(6.0)
        } else if maximum == green {
            (blue - red) / chroma + 2.0
        } else {
            (red - green) / chroma + 4.0
        };
        Hsl {
            hue: sector * 60.0,
            saturation,
            lightness,
        }
    }
}

// #######
// # Hsl #
// #######

/// Hue in degrees (`0.0..360.0`), saturation and lightness in `0.0..=1.0`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hsl {
    pub hue: f32,
    pub saturation: f32,
    pub lightness: f32,
}

impl Hsl {
    /// The same hue and saturation at a lightness moved by `step`, kept in range.
    pub fn shifted_lightness(self, step: f32) -> Hsl {
        Hsl {
            lightness: (self.lightness + step).clamp(0.0, 1.0),
            ..self
        }
    }

    pub fn to_rgb8(self) -> Rgb8 {
        let chroma = (1.0 - (2.0 * self.lightness - 1.0).abs()) * self.saturation;
        let sector = self.hue.rem_euclid(360.0) / 60.0;
        let second = chroma * (1.0 - (sector.rem_euclid(2.0) - 1.0).abs());
        let (red, green, blue) = match sector as u32 {
            0 => (chroma, second, 0.0),
            1 => (second, chroma, 0.0),
            2 => (0.0, chroma, second),
            3 => (0.0, second, chroma),
            4 => (second, 0.0, chroma),
            _ => (chroma, 0.0, second),
        };
        let offset = self.lightness - chroma / 2.0;
        let channel = |value: f32| ((value + offset).clamp(0.0, 1.0) * 255.0).round() as u8;
        Rgb8::new(channel(red), channel(green), channel(blue))
    }
}

// ############
// # Contrast #
// ############

/// An sRGB channel's light, linear from 0 to 1.
fn linear(channel: u8) -> f32 {
    let value = f32::from(channel) / 255.0;
    if value <= 0.040_45 { value / 12.92 } else { ((value + 0.055) / 1.055).powf(2.4) }
}

/// WCAG relative luminance of an sRGB colour.
pub fn relative_luminance(color: Rgb8) -> f32 {
    0.2126 * linear(color.red) + 0.7152 * linear(color.green) + 0.0722 * linear(color.blue)
}

/// WCAG contrast ratio between two colours, from 1 to 21, in either order.
pub fn contrast_ratio(first: Rgb8, second: Rgb8) -> f32 {
    let first = relative_luminance(first);
    let second = relative_luminance(second);
    (first.max(second) + 0.05) / (first.min(second) + 0.05)
}

/// The angle between two hues around the colour wheel, from 0 to 180 degrees.
pub fn hue_distance_degrees(first: f32, second: f32) -> f32 {
    let difference = (first - second).rem_euclid(360.0);
    difference.min(360.0 - difference)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::Rgb8;

    #[test]
    fn a_colour_is_written_as_code_in_each_copy_format() {
        let orange = Rgb8::new(242, 140, 40);
        assert_eq!(orange.hex_text(), "#F28C28");
        assert_eq!(orange.rgb_text(), "rgb(242, 140, 40)");
        assert_eq!(orange.hsl_text(), "hsl(30, 89%, 55%)");
        assert_eq!(Rgb8::new(0, 0, 0).hex_text(), "#000000");
        assert_eq!(Rgb8::new(0, 0, 0).hsl_text(), "hsl(0, 0%, 0%)");
        assert_eq!(Rgb8::new(255, 255, 255).hsl_text(), "hsl(0, 0%, 100%)");
    }

    #[test]
    fn a_part_exactly_between_two_whole_numbers_rounds_up() {
        // Hue 197.5 degrees: a float pass can land either side of it.
        assert_eq!(Rgb8::new(0x00, 0xAA, 0xF0).hsl_text(), "hsl(198, 100%, 47%)");
    }

    /// The textbook formulas over exact whole-number inputs, in `f64`, where a
    /// quotient of small integers is exact at a tie and never within a
    /// thousandth of one otherwise.
    fn reference(red: u32, green: u32, blue: u32) -> String {
        let (r, g, b) = (f64::from(red) / 255.0, f64::from(green) / 255.0, f64::from(blue) / 255.0);
        let (high, low) = (r.max(g).max(b), r.min(g).min(b));
        let lightness = (high + low) / 2.0;
        let chroma = high - low;
        let half_up = |value: f64| (value + 0.5 + 1e-9).floor() as u32;
        if chroma == 0.0 {
            return format!("hsl(0, 0%, {}%)", half_up(lightness * 100.0));
        }
        let saturation = chroma / (1.0 - (2.0 * lightness - 1.0).abs());
        let sector = if high == r { ((g - b) / chroma).rem_euclid(6.0) } else if high == g { (b - r) / chroma + 2.0 } else { (r - g) / chroma + 4.0 };
        format!("hsl({}, {}%, {}%)", half_up(sector * 60.0) % 360, half_up(saturation * 100.0), half_up(lightness * 100.0))
    }

    #[test]
    fn every_fifth_colour_matches_the_exact_maths() {
        for red in (0..=255).step_by(5) {
            for green in (0..=255).step_by(5) {
                for blue in (0..=255).step_by(5) {
                    let colour = Rgb8::new(red as u8, green as u8, blue as u8);
                    assert_eq!(colour.hsl_text(), reference(red, green, blue), "{}", colour.hex_text());
                }
            }
        }
    }

    #[test]
    fn a_hue_that_rounds_to_a_whole_turn_reads_as_zero() {
        // 359.7 degrees of hue: red with a trace of blue.
        assert_eq!(Rgb8::new(255, 0, 1).hsl_text(), "hsl(0, 100%, 50%)");
    }
}
