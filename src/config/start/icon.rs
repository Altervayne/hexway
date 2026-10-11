//! The icon and colour keys every Start record may carry. They are checked
//! here so a bad value is reported where it is written; the value stays in the
//! file either way, and the record falls back to its automatic icon and plain
//! plate.

// -- Crate Imports --
use super::names::is_id;
use crate::config::diagnostic::Diagnostic;
use crate::config::images::image_reference;
use crate::config::ini::IniSection;
use crate::config::values::read_value;

pub(in crate::config) const ICON_KEYS: [&str; 7] = [
    "icon",
    "icon_mode",
    "icon_shape",
    "image_focus",
    "image_zoom",
    "icon_plate",
    "color",
];

/// The object colours a plate may take by name.
const OBJECT_COLOURS: [&str; 13] = [
    "slate", "indigo", "steel", "graphite", "violet", "dusk", "plum", "moss", "teal", "storm",
    "olive", "sage", "wine",
];

/// Check every icon and colour key a record sets.
pub(in crate::config) fn check_icon_keys(section: &IniSection, diagnostics: &mut Vec<Diagnostic>) {
    read_value(
        section,
        "icon",
        parse_icon,
        "the automatic icon",
        diagnostics,
    );
    read_value(section, "icon_mode", parse_icon_mode, "icon", diagnostics);
    read_value(
        section,
        "icon_shape",
        parse_icon_shape,
        "as_is",
        diagnostics,
    );
    read_value(section, "image_focus", parse_focus, "0.5, 0.5", diagnostics);
    read_value(section, "image_zoom", parse_zoom, "1.0", diagnostics);
    read_value(section, "icon_plate", parse_colour, "no plate", diagnostics);
    read_value(
        section,
        "color",
        parse_colour,
        "the plain plate",
        diagnostics,
    );
}

/// `image:<name>.png` by bare content name, `glyph:<token>`, or `letters:` with
/// one or two characters.
fn parse_icon(value: &str) -> Result<(), &'static str> {
    const EXPECTED: &str = "image:<16 hex>.png, glyph:<name>, or letters:<1 or 2 characters>";
    if image_reference(value).is_some() {
        return Ok(());
    }
    let (kind, rest) = value.split_once(':').ok_or(EXPECTED)?;
    let valid = match kind.to_ascii_lowercase().as_str() {
        "glyph" => is_id(rest),
        "letters" => (1..=2).contains(&rest.chars().count()) && !rest.contains(char::is_whitespace),
        _ => false,
    };
    valid.then_some(()).ok_or(EXPECTED)
}

fn parse_icon_shape(value: &str) -> Result<(), &'static str> {
    ["as_is", "rounded_square", "hexagon", "circle"]
        .iter()
        .any(|shape| value.eq_ignore_ascii_case(shape))
        .then_some(())
        .ok_or("as_is, rounded_square, hexagon, or circle")
}

fn parse_icon_mode(value: &str) -> Result<(), &'static str> {
    (value.eq_ignore_ascii_case("icon") || value.eq_ignore_ascii_case("fill"))
        .then_some(())
        .ok_or("icon or fill")
}

/// Two fractions from 0 to 1: `x, y`.
fn parse_focus(value: &str) -> Result<(), &'static str> {
    const EXPECTED: &str = "two fractions from 0 to 1, such as 0.5, 0.35";
    let fractions: Vec<&str> = value.split(',').map(str::trim).collect();
    let valid = fractions.len() == 2
        && fractions.iter().all(|fraction| {
            fraction
                .parse::<f32>()
                .is_ok_and(|number| (0.0..=1.0).contains(&number))
        });
    valid.then_some(()).ok_or(EXPECTED)
}

fn parse_zoom(value: &str) -> Result<(), &'static str> {
    value
        .parse::<f32>()
        .ok()
        .filter(|zoom| (1.0..=4.0).contains(zoom))
        .map(|_| ())
        .ok_or("a number from 1.0 to 4.0")
}

/// An object colour by name, or `#RRGGBB`.
fn parse_colour(value: &str) -> Result<(), &'static str> {
    let named = OBJECT_COLOURS
        .iter()
        .any(|name| value.eq_ignore_ascii_case(name));
    let hex = value.len() == 7
        && value.starts_with('#')
        && value[1..].bytes().all(|byte| byte.is_ascii_hexdigit());
    (named || hex)
        .then_some(())
        .ok_or("an object colour (slate, teal, wine...) or #RRGGBB")
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{parse_colour, parse_focus, parse_icon};

    #[test]
    fn icon_focus_and_colour_values_are_checked() {
        assert!(parse_icon("glyph:sequence").is_ok());
        assert!(parse_icon("letters:Hx").is_ok());
        assert!(parse_icon("letters:Hex").is_err());
        assert!(parse_icon("resource:x.dll,1").is_err());
        assert!(parse_focus("0.5, 0.35").is_ok());
        assert!(parse_focus("1.5, 0").is_err());
        assert!(parse_colour("Slate").is_ok());
        assert!(parse_colour("#a1B2c3").is_ok());
        assert!(parse_colour("#abc").is_err());
    }
}
