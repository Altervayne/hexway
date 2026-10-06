//! The words the look keys are written in: presets, forms, bar styles, vertical
//! widths, details, and accents. Each token matches ASCII case-insensitively and
//! is written lowercase. A custom accent is `#RRGGBB`, read in either case and
//! written uppercase. Pure data: `config` names no render type, so an accent is
//! a seed here and the app maps it onto the renderer's palette.

// ##########
// # Tokens #
// ##########

/// Look a token up in a table of `(value, token)` pairs, ignoring ASCII case.
pub(super) fn parse_token<Value: Copy>(
    raw_value: &str,
    table: &[(Value, &'static str)],
    expected: &'static str,
) -> Result<Value, &'static str> {
    table
        .iter()
        .find(|(_, token)| raw_value.eq_ignore_ascii_case(token))
        .map(|(value, _)| *value)
        .ok_or(expected)
}

/// The token a value is written as.
pub(super) fn token_of<Value: Copy + PartialEq>(
    value: Value,
    table: &[(Value, &'static str)],
) -> &'static str {
    table
        .iter()
        .find(|(candidate, _)| *candidate == value)
        .map(|(_, token)| *token)
        .unwrap_or_default()
}

// ##########
// # Preset #
// ##########

/// A built-in look. Any look key the person did not set takes the preset's
/// value, so a preset is a layer of defaults, never a stored copy of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LookPreset {
    Corridor,
    Bridge,
    Dock,
    NightShift,
    DeepSpace,
    Mono,
}

impl LookPreset {
    pub const ALL: [LookPreset; 6] = [
        LookPreset::Corridor,
        LookPreset::Bridge,
        LookPreset::Dock,
        LookPreset::NightShift,
        LookPreset::DeepSpace,
        LookPreset::Mono,
    ];

    const TOKENS: [(LookPreset, &'static str); 6] = [
        (LookPreset::Corridor, "corridor"),
        (LookPreset::Bridge, "bridge"),
        (LookPreset::Dock, "dock"),
        (LookPreset::NightShift, "night_shift"),
        (LookPreset::DeepSpace, "deep_space"),
        (LookPreset::Mono, "mono"),
    ];

    pub fn token(self) -> &'static str {
        token_of(self, &Self::TOKENS)
    }

    pub(in crate::config) fn parse(raw_value: &str) -> Result<LookPreset, &'static str> {
        parse_token(
            raw_value,
            &Self::TOKENS,
            "corridor, bridge, dock, night_shift, deep_space, or mono",
        )
    }
}

// ########
// # Form #
// ########

/// How a bar sits on its band: one opaque strip, or islands floating on a
/// transparent band. Both reserve the same band.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarForm {
    Docked,
    Islands,
}

impl BarForm {
    const TOKENS: [(BarForm, &'static str); 2] =
        [(BarForm::Docked, "docked"), (BarForm::Islands, "islands")];

    pub fn token(self) -> &'static str {
        token_of(self, &Self::TOKENS)
    }

    pub(in crate::config) fn parse(raw_value: &str) -> Result<BarForm, &'static str> {
        parse_token(raw_value, &Self::TOKENS, "docked or islands")
    }
}

// #############
// # Bar style #
// #############

/// The bar's aesthetic.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarStyle {
    Premium,
    Console,
}

impl BarStyle {
    const TOKENS: [(BarStyle, &'static str); 2] = [
        (BarStyle::Premium, "premium"),
        (BarStyle::Console, "console"),
    ];

    pub fn token(self) -> &'static str {
        token_of(self, &Self::TOKENS)
    }

    pub(in crate::config) fn parse(raw_value: &str) -> Result<BarStyle, &'static str> {
        parse_token(raw_value, &Self::TOKENS, "premium or console")
    }
}

// #############
// # Bar width #
// #############

/// The size class of a left or right bar. A vertical bar never takes a
/// thickness: its band comes from this class, whose sizes the bar layout owns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarWidth {
    Slim,
    Wide,
}

impl BarWidth {
    /// The width of a vertical bar that sets none.
    pub const DEFAULT: BarWidth = BarWidth::Slim;

    const TOKENS: [(BarWidth, &'static str); 2] =
        [(BarWidth::Slim, "slim"), (BarWidth::Wide, "wide")];

    pub(in crate::config) fn parse(raw_value: &str) -> Result<BarWidth, &'static str> {
        parse_token(raw_value, &Self::TOKENS, "slim or wide")
    }
}

// ###########
// # Details #
// ###########

/// One optional premium detail.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Detail {
    HexagonIsland,
    TodayHexagon,
    HexBars,
    CapsLabels,
    QueryTime,
}

impl Detail {
    const TOKENS: [(Detail, &'static str); 5] = [
        (Detail::HexagonIsland, "hexagon_island"),
        (Detail::TodayHexagon, "today_hexagon"),
        (Detail::HexBars, "hex_bars"),
        (Detail::CapsLabels, "caps_labels"),
        (Detail::QueryTime, "query_time"),
    ];

    const fn bit(self) -> u8 {
        match self {
            Detail::HexagonIsland => 1 << 0,
            Detail::TodayHexagon => 1 << 1,
            Detail::HexBars => 1 << 2,
            Detail::CapsLabels => 1 << 3,
            Detail::QueryTime => 1 << 4,
        }
    }
}

/// A set of details. `none` in a file is the empty set; an absent key is the
/// preset's set.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Details {
    bits: u8,
}

/// A `details` value read from a file: the known details, and every token that
/// named none of them, so each can be reported.
#[derive(Debug, PartialEq, Eq)]
pub(in crate::config) struct ParsedDetails {
    pub(in crate::config) details: Details,
    pub(in crate::config) unknown_tokens: Vec<String>,
}

impl Details {
    pub const NONE: Details = Details { bits: 0 };
    pub const ALL: Details = Details { bits: 0b1_1111 };

    pub const fn with(self, detail: Detail) -> Details {
        Details {
            bits: self.bits | detail.bit(),
        }
    }

    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "the premium style draws each detail the set holds"
        )
    )]
    pub fn contains(self, detail: Detail) -> bool {
        self.bits & detail.bit() != 0
    }

    /// Parse a comma list. Blank items (a trailing comma) are skipped, repeats
    /// are harmless, and `none` adds nothing.
    pub(in crate::config) fn parse(raw_value: &str) -> ParsedDetails {
        let mut parsed = ParsedDetails {
            details: Details::NONE,
            unknown_tokens: Vec::new(),
        };
        for item in raw_value.split(',').map(str::trim) {
            if item.is_empty() || item.eq_ignore_ascii_case("none") {
                continue;
            }
            match parse_token(item, &Detail::TOKENS, "") {
                Ok(detail) => parsed.details = parsed.details.with(detail),
                Err(_) => parsed.unknown_tokens.push(item.to_owned()),
            }
        }
        parsed
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{BarForm, BarStyle, BarWidth, Detail, Details, LookPreset};

    #[test]
    fn every_token_parses_in_any_case_and_writes_lowercase() {
        for preset in LookPreset::ALL {
            let shouted = preset.token().to_ascii_uppercase();
            assert_eq!(LookPreset::parse(&shouted), Ok(preset));
        }
        assert_eq!(LookPreset::parse("Night_Shift"), Ok(LookPreset::NightShift));
        assert_eq!(BarForm::parse("ISLANDS"), Ok(BarForm::Islands));
        assert_eq!(BarForm::Docked.token(), "docked");
        assert_eq!(BarStyle::parse("Console"), Ok(BarStyle::Console));
        assert_eq!(BarWidth::parse("WIDE"), Ok(BarWidth::Wide));
        assert!(LookPreset::parse("night shift").is_err());
        assert!(BarForm::parse("island").is_err());
        assert!(BarWidth::parse("").is_err());
    }

    #[test]
    fn details_parse_lists_with_none_repeats_and_unknown_tokens() {
        let parsed = Details::parse("caps_labels, Hexagon_Island,caps_labels,");
        assert!(parsed.details.contains(Detail::CapsLabels));
        assert!(parsed.details.contains(Detail::HexagonIsland));
        assert!(!parsed.details.contains(Detail::HexBars));
        assert!(parsed.unknown_tokens.is_empty());
        assert_eq!(Details::parse("none").details, Details::NONE);
        let with_unknown = Details::parse("hexagons, query_time");
        assert_eq!(with_unknown.details, Details::NONE.with(Detail::QueryTime));
        assert_eq!(with_unknown.unknown_tokens, vec!["hexagons".to_owned()]);
    }
}
