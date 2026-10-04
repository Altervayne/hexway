//! The color the layers above draw with, and the shared palette as role-named
//! constants on it. Pure data with no windows-rs type, so `ui` names colors
//! without reaching past the render boundary; the surface converts to Direct2D.

// #########
// # Color #
// #########

/// A straight-alpha color the layers above pass to drawing calls, so `ui` never
/// names a windows-rs color type. Components are sRGB in `0.0..=1.0`.
#[derive(Clone, Copy)]
pub struct Color {
    pub red: f32,
    pub green: f32,
    pub blue: f32,
    pub alpha: f32,
}

// ###########
// # Palette #
// ###########

impl Color {
    /// Warm charcoal `#15120E`: the bar background every frame clears to.
    pub const BACKGROUND: Color = Color {
        red: 0.082_352_94,
        green: 0.070_588_24,
        blue: 0.054_901_96,
        alpha: 1.0,
    };

    /// Warm off-white `#E8E6E2`: bar labels and hub text, so both read as one
    /// family.
    pub const TEXT: Color = Color {
        red: 0.909_803_9,
        green: 0.901_960_8,
        blue: 0.886_274_5,
        alpha: 1.0,
    };

    /// Corridor brand orange `#F28C28`: reserved for interactive feedback and the
    /// hub's selection.
    pub const ACCENT: Color = Color {
        red: 0.949_019_6,
        green: 0.549_019_6,
        blue: 0.156_862_75,
        alpha: 1.0,
    };

    /// The same color at a different opacity.
    pub const fn with_alpha(self, alpha: f32) -> Color {
        Color { alpha, ..self }
    }
}
