//! A colour typed in any format (`#RGB`, `#RRGGBB`, `#RRGGBBAA`, `rgb()`,
//! `rgba()`, `hsl()`, `hsla()`, `hsv()`, `cmyk()`) answers with the same
//! colour in every other format. The first row is the answer card (RGB for a
//! HEX query, HEX otherwise), the rest are compact lines under it, each
//! copied the way every answer is. The texts are code in every language;
//! only the row's label and the CMYK note are worded. The swatch carries the
//! alpha, drawn over a checkerboard.

// -- Crate Imports --
use super::converter_core::Prefill;
use super::{Answer, ECHO, MAXIMUM_LENGTH};
use crate::locale::{Catalog, TextKey};
use crate::render::theme::{ColourFormat, OPAQUE, parse_colour};

/// What CMYK is without a printer profile.
pub(in crate::ui::start) const CMYK_NOTE: TextKey = TextKey::new("answer.cmyk_note");

/// The answer rows for `query`, empty when it is not a colour: HEX, RGB,
/// RGBA (when alpha is not 1 or was typed), HSL, HSV and CMYK, without the
/// format the query is in. Each row has the note that qualifies its value,
/// if any.
pub(in crate::ui::start) fn colour_answers(query: &str, catalog: &Catalog) -> Vec<(Answer, Option<TextKey>)> {
    let query = query.trim();
    if query.is_empty() || query.len() > MAXIMUM_LENGTH {
        return Vec::new();
    }
    let Some(parsed) = parse_colour(query) else {
        return Vec::new();
    };
    let (colour, typed) = (parsed.colour, parsed.format);
    let swatch = Some((colour.rgb.red, colour.rgb.green, colour.rgb.blue, colour.alpha));
    let alpha_shown = colour.alpha != OPAQUE || parsed.had_alpha;
    let rows = [
        (ColourFormat::Hex, "HEX", colour.hex_text()),
        (ColourFormat::Rgb, "RGB", colour.rgb_text()),
        (ColourFormat::Rgb, "RGBA", colour.rgba_text()),
        (ColourFormat::Hsl, "HSL", colour.hsl_text()),
        (ColourFormat::Hsv, "HSV", colour.hsv_text()),
        (ColourFormat::Cmyk, "CMYK", colour.cmyk_text()),
    ];
    rows.into_iter()
        .filter(|(format, label, _)| *format != typed && (*label != "RGBA" || alpha_shown))
        .map(|(format, label, value)| {
            let note = (format == ColourFormat::Cmyk).then_some(CMYK_NOTE);
            let answer = Answer {
                swatch,
                open_with: Some(Prefill::Colour { rgb: colour.rgb, alpha: colour.alpha }),
                ..Answer::plain(catalog.fill(ECHO, [label]), value)
            };
            (answer, note)
        })
        .collect()
}
