//! A picked colour as text, in the copy format the person chose. The text
//! is code and reads the same in every language; it is the text Start's
//! colour answers write for the same colour.

// -- Crate Imports --
use crate::config::CopyFormat;
use crate::render::theme::Rgb8;
use crate::screen_tools::Pixel;

/// `colour` as `format` writes it: `#F28C28`, `rgb(242, 140, 40)` or
/// `hsl(30, 89%, 55%)`.
pub fn colour_text(format: CopyFormat, colour: Pixel) -> String {
    let colour = Rgb8::new(colour.red, colour.green, colour.blue);
    match format {
        CopyFormat::Hex => colour.hex_text(),
        CopyFormat::Rgb => colour.rgb_text(),
        CopyFormat::Hsl => colour.hsl_text(),
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::colour_text;
    use crate::config::{CopyFormat, HexColour};
    use crate::screen_tools::Pixel;

    const ORANGE: Pixel = Pixel { red: 242, green: 140, blue: 40 };

    #[test]
    fn each_copy_format_writes_a_colour_as_code() {
        assert_eq!(colour_text(CopyFormat::Hex, ORANGE), "#F28C28");
        assert_eq!(colour_text(CopyFormat::Rgb, ORANGE), "rgb(242, 140, 40)");
        assert_eq!(colour_text(CopyFormat::Hsl, ORANGE), "hsl(30, 89%, 55%)");
    }

    #[test]
    fn the_copied_text_is_plain_ascii_code_that_reads_back_as_the_colour() {
        for (red, green, blue) in [(0, 5, 255), (242, 140, 40), (255, 255, 255), (7, 7, 7), (18, 200, 99)] {
            let colour = Pixel { red, green, blue };
            let hex = colour_text(CopyFormat::Hex, colour);
            assert_eq!(HexColour::parse(&hex), Some(HexColour { red, green, blue }), "{hex} reads back");
            let rgb = colour_text(CopyFormat::Rgb, colour);
            assert_eq!(rgb, format!("rgb({red}, {green}, {blue})"));
            let hsl = colour_text(CopyFormat::Hsl, colour);
            assert!(hsl.starts_with("hsl(") && hsl.ends_with("%)") && hsl.matches('%').count() == 2, "{hsl}");
            for text in [&hex, &rgb, &hsl] {
                assert!(text.is_ascii() && !text.contains('.'), "{text}: no decimal mark a language could change");
            }
        }
    }
}
