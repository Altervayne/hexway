//! Other apps' tray icons keep their own colours, but an app on a light
//! Windows theme often sends a near-black glyph that vanishes on a dark bar,
//! and one on a dark theme a near-white glyph that vanishes on a light bar.
//! Such an icon is judged once per picture from its own pixels: when nine in
//! ten of its opaque pixels (alpha half or more) are grey (chroma under
//! 0.08), and their mean relative luminance gives under 2:1 contrast against
//! the bar's surface, either way round, it is drawn as its own alpha filled
//! with the text colour. A colourful icon, or a grey one that already reads
//! on the bar, is left exactly as sent. Pixels are premultiplied BGRA, as the
//! imagery path makes them.

/// The share of opaque pixels that must be grey, in tenths.
const GREY_TENTHS: usize = 9;
/// The chroma under which a pixel is grey, and the contrast under which an
/// icon is too dark to read.
const GREY_CHROMA: f32 = 0.08;
const READABLE_CONTRAST: f32 = 2.0;

/// The relative luminance of a straight sRGB colour, each channel 0 to 1.
pub(crate) fn relative_luminance(red: f32, green: f32, blue: f32) -> f32 {
    let linear = |channel: f32| {
        if channel <= 0.040_45 { channel / 12.92 } else { ((channel + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * linear(red) + 0.7152 * linear(green) + 0.0722 * linear(blue)
}

/// Whether the icon in `bytes` is a dark grey glyph against a surface of
/// relative luminance `surface`.
pub(crate) fn wants_reink(bytes: &[u8], surface: f32) -> bool {
    let mut opaque = 0usize;
    let mut grey = 0usize;
    let mut luminance = 0.0f32;
    for pixel in bytes.chunks_exact(4) {
        let alpha = pixel[3];
        if alpha < 128 {
            continue;
        }
        opaque += 1;
        let straight = |channel: u8| (f32::from(channel) / f32::from(alpha)).min(1.0);
        let (blue, green, red) = (straight(pixel[0]), straight(pixel[1]), straight(pixel[2]));
        if red.max(green).max(blue) - red.min(green).min(blue) < GREY_CHROMA {
            grey += 1;
        }
        luminance += relative_luminance(red, green, blue);
    }
    if opaque == 0 || grey * 10 < opaque * GREY_TENTHS {
        return false;
    }
    let mean = luminance / opaque as f32;
    (mean.max(surface) + 0.05) / (mean.min(surface) + 0.05) < READABLE_CONTRAST
}

/// `bytes` drawn as their own alpha filled with `ink`, a straight RGB
/// colour, premultiplied.
pub(crate) fn reinked(bytes: &[u8], (red, green, blue): (u8, u8, u8)) -> Vec<u8> {
    let scaled = |channel: u8, alpha: u8| ((u16::from(channel) * u16::from(alpha) + 127) / 255) as u8;
    bytes
        .chunks_exact(4)
        .flat_map(|pixel| {
            let alpha = pixel[3];
            [scaled(blue, alpha), scaled(green, alpha), scaled(red, alpha), alpha]
        })
        .collect()
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{relative_luminance, reinked, wants_reink};
    use crate::render::theme::Palette;

    /// Corridor's charcoal surface.
    fn charcoal() -> f32 {
        relative_luminance(21.0 / 255.0, 18.0 / 255.0, 14.0 / 255.0)
    }

    /// The light ground's base surface.
    fn parchment() -> f32 {
        let base = Palette::CORRIDOR_LIGHT.surface_base;
        relative_luminance(base.red, base.green, base.blue)
    }

    /// A 4 x 4 icon of one straight colour at `alpha`, premultiplied.
    fn icon(red: u8, green: u8, blue: u8, alpha: u8) -> Vec<u8> {
        reinked(&[0, 0, 0, alpha].repeat(16), (red, green, blue))
    }

    #[test]
    fn a_near_black_glyph_is_reinked_and_a_light_or_colourful_one_is_not() {
        assert!(wants_reink(&icon(10, 10, 12, 255), charcoal()));
        assert!(wants_reink(&icon(40, 40, 40, 200), charcoal()));
        assert!(!wants_reink(&icon(230, 230, 230, 255), charcoal()), "a light glyph reads");
        assert!(!wants_reink(&icon(20, 20, 120, 255), charcoal()), "a dark blue is a colour the app chose");
    }

    #[test]
    fn on_a_light_bar_a_near_white_glyph_is_reinked_and_a_dark_or_colourful_one_is_not() {
        assert!(wants_reink(&icon(240, 240, 240, 255), parchment()));
        assert!(wants_reink(&icon(215, 215, 215, 200), parchment()));
        assert!(!wants_reink(&icon(10, 10, 12, 255), parchment()), "a dark glyph reads");
        assert!(!wants_reink(&icon(230, 120, 20, 255), parchment()), "an orange is a colour the app chose");
        assert!(!wants_reink(&icon(20, 20, 120, 255), parchment()), "a dark blue is a colour the app chose");
    }

    #[test]
    fn a_colourful_icon_is_kept_on_both_grounds() {
        let green = icon(40, 170, 80, 255);
        assert!(!wants_reink(&green, charcoal()));
        assert!(!wants_reink(&green, parchment()));
    }

    #[test]
    fn grey_must_be_nine_tenths_of_the_opaque_pixels() {
        let mut mixed = icon(10, 10, 10, 255);
        let red = icon(200, 0, 0, 255);
        mixed[..4].copy_from_slice(&red[..4]);
        assert!(wants_reink(&mixed, charcoal()), "one coloured pixel in sixteen");
        mixed[4..8].copy_from_slice(&red[..4]);
        assert!(!wants_reink(&mixed, charcoal()), "two in sixteen is a coloured icon");
    }

    #[test]
    fn faint_pixels_do_not_count_and_an_empty_icon_is_left_alone() {
        let mut faint = icon(10, 10, 10, 255);
        let coloured = icon(0, 200, 0, 100);
        for pixel in 0..8 {
            faint[pixel * 4..pixel * 4 + 4].copy_from_slice(&coloured[..4]);
        }
        assert!(wants_reink(&faint, charcoal()), "pixels under half alpha are not judged");
        assert!(!wants_reink(&[0; 64], charcoal()));
    }

    #[test]
    fn reinking_keeps_the_shape_and_fills_it_with_the_ink() {
        let glyph = [0, 0, 0, 255, 0, 0, 0, 0, 5, 5, 5, 128];
        let inked = reinked(&glyph, (232, 230, 226));
        assert_eq!(inked, [226, 230, 232, 255, 0, 0, 0, 0, 113, 115, 116, 128]);
    }
}
