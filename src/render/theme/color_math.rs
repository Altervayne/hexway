//! Colour maths for the theme: 8-bit sRGB, HSL, WCAG relative luminance and
//! contrast, and hue distance. Pure std, so every guard is testable without a
//! renderer.

// -- Crate Imports --
use crate::render::color::Color;

// ########
// # Rgb8 #
// ########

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

/// WCAG relative luminance of an sRGB colour.
pub fn relative_luminance(color: Rgb8) -> f32 {
    let linear = |channel: u8| {
        let value = f32::from(channel) / 255.0;
        if value <= 0.040_45 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    };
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
