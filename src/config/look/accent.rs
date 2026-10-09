//! The accent a look is drawn with: one of the curated accents, or a custom
//! `#RRGGBB` colour, read in either case and written uppercase. `config` names
//! no render type, so an accent is a seed here; the app maps it onto the
//! renderer's palette and its guard.

// -- Crate Imports --
use super::vocabulary::{parse_token, token_of};

// ##########
// # Accent #
// ##########

/// A curated accent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CuratedAccent {
    Corridor,
    Signal,
    Ion,
    Verdant,
    Nebula,
    Mono,
}

impl CuratedAccent {
    const TOKENS: [(CuratedAccent, &'static str); 6] = [
        (CuratedAccent::Corridor, "corridor"),
        (CuratedAccent::Signal, "signal"),
        (CuratedAccent::Ion, "ion"),
        (CuratedAccent::Verdant, "verdant"),
        (CuratedAccent::Nebula, "nebula"),
        (CuratedAccent::Mono, "mono"),
    ];

    pub fn token(self) -> &'static str {
        token_of(self, &Self::TOKENS)
    }
}

/// What an accent is seeded from: a curated accent, or a custom sRGB colour the
/// renderer derives the rest from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccentSeed {
    Curated(CuratedAccent),
    Custom { red: u8, green: u8, blue: u8 },
}

const EXPECTED_ACCENT: &str = "corridor, signal, ion, verdant, nebula, mono, or a #RRGGBB colour";

impl AccentSeed {
    pub(in crate::config) fn parse(raw_value: &str) -> Result<AccentSeed, &'static str> {
        if let Some(digits) = raw_value.strip_prefix('#') {
            return parse_hex_colour(digits).ok_or(EXPECTED_ACCENT);
        }
        parse_token(raw_value, &CuratedAccent::TOKENS, EXPECTED_ACCENT).map(AccentSeed::Curated)
    }

    /// A custom colour typed as `#RRGGBB` or `RRGGBB`, in either case.
    pub fn parse_custom(text: &str) -> Option<AccentSeed> {
        let text = text.trim();
        parse_hex_colour(text.strip_prefix('#').unwrap_or(text))
    }

    /// The canonical text: a curated token, or `#RRGGBB` in uppercase.
    pub fn canonical_text(self) -> String {
        match self {
            AccentSeed::Curated(accent) => accent.token().to_owned(),
            AccentSeed::Custom { red, green, blue } => format!("#{red:02X}{green:02X}{blue:02X}"),
        }
    }
}

/// Six hex digits, any case. Shorter, longer, and alpha forms are refused.
fn parse_hex_colour(digits: &str) -> Option<AccentSeed> {
    if digits.len() != 6 || !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let channel = |index: usize| u8::from_str_radix(digits.get(index..index + 2)?, 16).ok();
    Some(AccentSeed::Custom {
        red: channel(0)?,
        green: channel(2)?,
        blue: channel(4)?,
    })
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{AccentSeed, CuratedAccent};

    #[test]
    fn accents_parse_tokens_and_six_digit_hex_in_either_case() {
        assert_eq!(
            AccentSeed::parse("Ion"),
            Ok(AccentSeed::Curated(CuratedAccent::Ion))
        );
        let custom = AccentSeed::Custom {
            red: 0x3C,
            green: 0xC4,
            blue: 0xD8,
        };
        assert_eq!(AccentSeed::parse("#3cc4d8"), Ok(custom));
        assert_eq!(AccentSeed::parse("#3CC4D8"), Ok(custom));
        assert_eq!(custom.canonical_text(), "#3CC4D8");
        for invalid in [
            "#RGB",
            "#3CC",
            "#3CC4D8FF",
            "#GGGGGGG",
            "#ZZZZZZ",
            "3CC4D8",
            "system",
            "#3C\u{E9}4D",
        ] {
            assert!(AccentSeed::parse(invalid).is_err(), "{invalid:?}");
        }
    }
}
