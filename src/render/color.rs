//! The color the layers above draw with. Pure data with no windows-rs type, so
//! `ui` names colors without reaching past the render boundary; the surface
//! converts to Direct2D. The roles colors are chosen by live in `theme`.

// #########
// # Color #
// #########

/// A straight-alpha color the layers above pass to drawing calls, so `ui` never
/// names a windows-rs color type. Components are sRGB in `0.0..=1.0`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color {
    pub red: f32,
    pub green: f32,
    pub blue: f32,
    pub alpha: f32,
}

impl Color {
    /// Nothing at all: the clear of a translucent surface.
    pub const TRANSPARENT: Color = Color {
        red: 0.0,
        green: 0.0,
        blue: 0.0,
        alpha: 0.0,
    };

    /// An opaque color from 8-bit sRGB channels, exact on an 8-bit target.
    pub const fn from_rgb8(red: u8, green: u8, blue: u8) -> Color {
        Color {
            red: red as f32 / 255.0,
            green: green as f32 / 255.0,
            blue: blue as f32 / 255.0,
            alpha: 1.0,
        }
    }

    /// The same color at a different opacity.
    pub const fn with_alpha(self, alpha: f32) -> Color {
        Color { alpha, ..self }
    }
}
