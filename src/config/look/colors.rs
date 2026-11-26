//! The colour seeds beside the accent: the surfaces (a family, or a custom
//! `#RRGGBB` seed), the primary text's seed, and the person's own object
//! colours. Read in either case and written uppercase. `config` names no
//! render type, so a seed is kept as written here; the renderer clamps it
//! into its range at use, and the file keeps the value the person chose.

// -- Crate Imports --
use super::light_colors::{KEY_LIGHT_SURFACES, KEY_LIGHT_TEXT, LightSurfaceSetting};
use super::vocabulary::{parse_token, token_of};
use crate::config::diagnostic::Diagnostic;
use crate::config::ini::IniSection;
use crate::config::values::read_value;

pub(in crate::config) const KEY_SURFACES: &str = "surfaces";
pub(in crate::config) const KEY_TEXT: &str = "text";
pub(in crate::config) const KEY_OBJECT_COLORS: &str = "object_colors";
/// The most custom object colours kept; a new one past them drops the oldest.
pub const MAXIMUM_OBJECT_COLOURS: usize = 8;

/// An opaque `#RRGGBB` colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HexColour {
    pub red: u8,
    pub green: u8,
    pub blue: u8,
}

impl HexColour {
    /// `#RRGGBB` or `RRGGBB`, in either case, padding trimmed.
    pub fn parse(text: &str) -> Option<HexColour> {
        let text = text.trim();
        let digits = text.strip_prefix('#').unwrap_or(text);
        if digits.len() != 6 || !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return None;
        }
        let channel = |index: usize| u8::from_str_radix(digits.get(index..index + 2)?, 16).ok();
        Some(HexColour {
            red: channel(0)?,
            green: channel(2)?,
            blue: channel(4)?,
        })
    }

    /// `#RRGGBB` in uppercase.
    pub fn canonical_text(self) -> String {
        crate::hex_text::hex_text(self.red, self.green, self.blue)
    }
}

/// A curated set of surfaces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SurfaceFamilyToken {
    Warm,
    Graphite,
    Void,
}

impl SurfaceFamilyToken {
    const TOKENS: [(SurfaceFamilyToken, &'static str); 3] = [
        (SurfaceFamilyToken::Warm, "warm"),
        (SurfaceFamilyToken::Graphite, "graphite"),
        (SurfaceFamilyToken::Void, "void"),
    ];
}

/// Where the surfaces come from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SurfaceSetting {
    Family(SurfaceFamilyToken),
    Custom(HexColour),
}

const EXPECTED_SURFACES: &str = "warm, graphite, void, or a #RRGGBB colour";

impl SurfaceSetting {
    pub const WARM: SurfaceSetting = SurfaceSetting::Family(SurfaceFamilyToken::Warm);

    pub(in crate::config) fn parse(raw_value: &str) -> Result<SurfaceSetting, &'static str> {
        if raw_value.starts_with('#') {
            return HexColour::parse(raw_value)
                .map(SurfaceSetting::Custom)
                .ok_or(EXPECTED_SURFACES);
        }
        parse_token(raw_value, &SurfaceFamilyToken::TOKENS, EXPECTED_SURFACES)
            .map(SurfaceSetting::Family)
    }

    /// The canonical text: a family's token, or `#RRGGBB` in uppercase.
    pub fn canonical_text(self) -> String {
        match self {
            SurfaceSetting::Family(family) => {
                token_of(family, &SurfaceFamilyToken::TOKENS).to_owned()
            }
            SurfaceSetting::Custom(colour) => colour.canonical_text(),
        }
    }
}

/// The object colours a value lists: `none`, or `#RRGGBB` entries separated
/// by commas, each once; an entry that is no colour is skipped.
fn parse_object_colours(raw_value: &str) -> Result<Vec<HexColour>, &'static str> {
    if raw_value.trim().eq_ignore_ascii_case("none") {
        return Ok(Vec::new());
    }
    let mut colours: Vec<HexColour> = Vec::new();
    for colour in raw_value.split(',').filter_map(HexColour::parse) {
        if !colours.contains(&colour) {
            colours.push(colour);
        }
    }
    if colours.is_empty() {
        return Err("none, or #RRGGBB colours separated by commas");
    }
    Ok(colours)
}

/// The text `colours` are written as: `none` when there are none.
pub fn object_colours_text(colours: &[HexColour]) -> String {
    if colours.is_empty() {
        return "none".to_owned();
    }
    colours
        .iter()
        .map(|colour| colour.canonical_text())
        .collect::<Vec<_>>()
        .join(", ")
}

/// `colours` with `colour` added last: once, and past the most kept the
/// oldest goes.
pub fn with_object_colour(colours: &[HexColour], colour: HexColour) -> Vec<HexColour> {
    let mut list: Vec<HexColour> = colours
        .iter()
        .copied()
        .filter(|kept| *kept != colour)
        .collect();
    list.push(colour);
    let excess = list.len().saturating_sub(MAXIMUM_OBJECT_COLOURS);
    list.drain(..excess);
    list
}

/// What one file says about the colour seeds beside the accent.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ColourSeeds {
    pub surfaces: Option<SurfaceSetting>,
    pub text: Option<HexColour>,
    pub object_colors: Option<Vec<HexColour>>,
    /// The light ground's surfaces and text seed.
    pub light_surfaces: Option<LightSurfaceSetting>,
    pub light_text: Option<HexColour>,
    /// The lines the surfaces and the text seeds are written on, for the
    /// line naming the value a clamped seed is drawn with.
    pub surfaces_line: usize,
    pub text_line: usize,
    pub light_surfaces_line: usize,
    pub light_text_line: usize,
}

/// Read the seed keys of a `[colors]` section, or a preset record, into
/// `seeds`.
pub(in crate::config) fn read_colour_seeds(
    section: &IniSection,
    fallback: &str,
    seeds: &mut ColourSeeds,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let read_text = |text: &str| HexColour::parse(text).ok_or("a #RRGGBB colour");
    let surfaces = read_value(section, KEY_SURFACES, SurfaceSetting::parse, fallback, diagnostics);
    seeds.surfaces_line = surfaces.as_ref().map_or(0, |(_, entry)| entry.line_number);
    seeds.surfaces = surfaces.map(|(surfaces, _)| surfaces);
    let text = read_value(section, KEY_TEXT, read_text, "#E8E6E2", diagnostics);
    seeds.text_line = text.as_ref().map_or(0, |(_, entry)| entry.line_number);
    seeds.text = text.map(|(text, _)| text);
    let light_surfaces =
        read_value(section, KEY_LIGHT_SURFACES, LightSurfaceSetting::parse, fallback, diagnostics);
    seeds.light_surfaces_line = light_surfaces.as_ref().map_or(0, |(_, entry)| entry.line_number);
    seeds.light_surfaces = light_surfaces.map(|(surfaces, _)| surfaces);
    let light_text = read_value(section, KEY_LIGHT_TEXT, read_text, "#1F1B16", diagnostics);
    seeds.light_text_line = light_text.as_ref().map_or(0, |(_, entry)| entry.line_number);
    seeds.light_text = light_text.map(|(text, _)| text);
    seeds.object_colors =
        read_value(section, KEY_OBJECT_COLORS, parse_object_colours, "none", diagnostics)
            .map(|(colours, _)| colours);
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{
        HexColour, MAXIMUM_OBJECT_COLOURS, SurfaceFamilyToken, SurfaceSetting, object_colours_text,
        with_object_colour,
    };
    use crate::config::store_from_text;

    #[test]
    fn the_seeds_read_in_either_case_and_write_uppercase() {
        let store = store_from_text(
            "[colors]\nsurfaces = Graphite\ntext = #e0e4e8\nobject_colors = #3cc4d8, nope, #3CC4D8, #112233\n",
        );
        let seeds = &store.look().colour_seeds;
        assert_eq!(
            seeds.surfaces,
            Some(SurfaceSetting::Family(SurfaceFamilyToken::Graphite))
        );
        let text = seeds.text.expect("a text seed");
        assert_eq!(text.canonical_text(), "#E0E4E8");
        let colours = seeds.object_colors.clone().expect("colours");
        assert_eq!(object_colours_text(&colours), "#3CC4D8, #112233");
        let custom = store_from_text("[colors]\nsurfaces = #1a1612\n");
        assert_eq!(
            custom.look().colour_seeds.surfaces.map(SurfaceSetting::canonical_text),
            Some("#1A1612".to_owned())
        );
        let bad = store_from_text("[colors]\nsurfaces = beige\ntext = white\n");
        assert_eq!(bad.look().colour_seeds.surfaces, None);
        assert_eq!(bad.look().colour_seeds.text, None);
    }

    #[test]
    fn a_new_object_colour_goes_last_once_and_the_oldest_goes_past_the_cap() {
        let colour = |value: u8| HexColour {
            red: value,
            green: value,
            blue: value,
        };
        let mut list = Vec::new();
        for value in 0..10 {
            list = with_object_colour(&list, colour(value));
        }
        assert_eq!(list.len(), MAXIMUM_OBJECT_COLOURS);
        assert_eq!(list[0], colour(2));
        let again = with_object_colour(&list, colour(4));
        assert_eq!(again.last(), Some(&colour(4)));
        assert_eq!(again.len(), MAXIMUM_OBJECT_COLOURS);
        assert_eq!(object_colours_text(&[]), "none");
    }
}
