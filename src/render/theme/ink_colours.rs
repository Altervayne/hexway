//! The Hexsnap editor's inks: content colours a person marks a picture with,
//! not chrome, so they keep their values under every theme and a mark takes
//! its ink as plain RGB when it is made. Seven fixed inks lead with the brand
//! orange; the highlighter has five of its own and never a dark one.

// -- Crate Imports --
use super::color_math::Rgb8;

pub const ORANGE: Rgb8 = Rgb8::new(0xF2, 0x8C, 0x28);
pub const RED: Rgb8 = Rgb8::new(0xE0, 0x53, 0x3B);
pub const YELLOW: Rgb8 = Rgb8::new(0xF5, 0xC5, 0x18);
pub const GREEN: Rgb8 = Rgb8::new(0x3D, 0xBE, 0x7A);
pub const BLUE: Rgb8 = Rgb8::new(0x3D, 0x8B, 0xF2);
pub const WHITE: Rgb8 = Rgb8::new(0xFF, 0xFF, 0xFF);
pub const BLACK: Rgb8 = Rgb8::new(0x00, 0x00, 0x00);
pub const PINK: Rgb8 = Rgb8::new(0xF0, 0x6B, 0xA8);

/// The seven fixed inks, in the strip's order.
pub const FIXED_INKS: [Rgb8; 7] = [ORANGE, RED, YELLOW, GREEN, BLUE, WHITE, BLACK];

/// The highlighter's five inks, in the strip's order.
pub const HIGHLIGHTER_INKS: [Rgb8; 5] = [YELLOW, GREEN, PINK, ORANGE, BLUE];

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{BLACK, FIXED_INKS, HIGHLIGHTER_INKS, ORANGE, WHITE};
    use crate::render::theme::color_math::{Rgb8, contrast_ratio};

    #[test]
    fn the_brand_orange_leads_and_every_highlighter_ink_is_a_light_one() {
        assert_eq!(FIXED_INKS[0], ORANGE);
        assert_eq!(HIGHLIGHTER_INKS[0], FIXED_INKS[2], "its yellow is the fixed yellow");
        for ink in HIGHLIGHTER_INKS {
            assert!(contrast_ratio(ink, BLACK) > 3.0, "{ink:?} reads under dark text");
        }
    }

    #[test]
    fn no_two_fixed_inks_are_alike() {
        for (index, ink) in FIXED_INKS.iter().enumerate() {
            assert!(!FIXED_INKS[index + 1..].contains(ink), "{ink:?}");
        }
        assert!(contrast_ratio(WHITE, Rgb8::new(0, 0, 0)) > 20.0);
    }
}
