//! The object colours: the fills a person gives a tile's plate or an icon's
//! plate, by name or as `#RRGGBB`. They are content a record names, not
//! chrome, so they keep their values under every theme. A plate's label
//! reads in the primary text when that holds 4.5:1 against it, else in the
//! base surface colour; a colour neither reads on is refused and the plain
//! plate shows.

// -- Crate Imports --
use super::color_math::{Rgb8, contrast_ratio};
use super::palette::Palette;
use crate::render::color::Color;

/// The lowest contrast a label on a coloured plate must reach.
const MINIMUM_LABEL_CONTRAST: f32 = 4.5;
/// The lightness of an object colour's tint.
const TINT_LIGHTNESS: f32 = 0.64;

/// Every named object colour, in the picker's order.
pub const OBJECT_COLOURS: [(&str, Rgb8); 13] = [
    ("slate", Rgb8::new(0x4F, 0x5D, 0x75)),
    ("indigo", Rgb8::new(0x4D, 0x4F, 0x7D)),
    ("steel", Rgb8::new(0x3E, 0x66, 0x80)),
    ("graphite", Rgb8::new(0x3C, 0x3F, 0x44)),
    ("violet", Rgb8::new(0x5C, 0x51, 0x85)),
    ("dusk", Rgb8::new(0x4B, 0x5A, 0x86)),
    ("plum", Rgb8::new(0x66, 0x50, 0x6E)),
    ("moss", Rgb8::new(0x4A, 0x6B, 0x4F)),
    ("teal", Rgb8::new(0x3F, 0x6B, 0x66)),
    ("storm", Rgb8::new(0x55, 0x62, 0x70)),
    ("olive", Rgb8::new(0x5F, 0x64, 0x40)),
    ("sage", Rgb8::new(0x4C, 0x55, 0x50)),
    ("wine", Rgb8::new(0x6E, 0x46, 0x50)),
];

/// A colour as a record writes it: a name, matched ignoring case, or
/// `#RRGGBB`.
pub fn object_colour(text: &str) -> Option<Color> {
    if let Some((_, colour)) = OBJECT_COLOURS
        .iter()
        .find(|(name, _)| text.eq_ignore_ascii_case(name))
    {
        return Some(colour.to_color());
    }
    let hex = text.strip_prefix('#').filter(|hex| hex.len() == 6)?;
    let channel = |at: usize| u8::from_str_radix(hex.get(at..at + 2)?, 16).ok();
    Some(Rgb8::new(channel(0)?, channel(2)?, channel(4)?).to_color())
}

/// The lighter shade of an object colour that marks it on the bar: its hue
/// and saturation kept, its lightness raised to 64 percent.
pub fn object_tint(colour: Color) -> Color {
    let mut hsl = Rgb8::from_color(colour).to_hsl();
    hsl.lightness = TINT_LIGHTNESS;
    hsl.to_rgb8().to_color()
}

/// The colour a label takes on `plate`, or `None` when no label reads on it.
pub fn label_colour_on(plate: Color, palette: &Palette) -> Option<Color> {
    let fill = Rgb8::from_color(plate);
    [palette.text_primary, palette.surface_base]
        .into_iter()
        .find(|text| contrast_ratio(fill, Rgb8::from_color(*text)) >= MINIMUM_LABEL_CONTRAST)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{OBJECT_COLOURS, label_colour_on, object_colour};
    use crate::render::theme::Palette;

    #[test]
    fn names_and_hex_read_and_nothing_else_does() {
        assert_eq!(object_colour("Slate"), Some(OBJECT_COLOURS[0].1.to_color()));
        assert!(object_colour("#A1b2C3").is_some());
        for text in ["#abc", "#12345g", "red", "", "#1234567"] {
            assert_eq!(object_colour(text), None, "{text}");
        }
    }

    #[test]
    fn every_named_colour_carries_a_readable_label() {
        for (name, colour) in OBJECT_COLOURS {
            assert!(
                label_colour_on(colour.to_color(), &Palette::CORRIDOR).is_some(),
                "{name}"
            );
        }
    }

    #[test]
    fn every_named_colour_tint_reads_at_three_to_one_on_the_base_surface() {
        use super::object_tint;
        use crate::render::theme::color_math::{Rgb8, contrast_ratio};
        let base = Rgb8::from_color(Palette::CORRIDOR.surface_base);
        for (name, colour) in OBJECT_COLOURS {
            let tint = Rgb8::from_color(object_tint(colour.to_color()));
            assert!(contrast_ratio(tint, base) >= 3.0, "{name}");
        }
    }
}
