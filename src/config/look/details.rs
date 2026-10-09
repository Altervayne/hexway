//! The look's details: the optional premium touches a person can switch on
//! one by one, read as a comma list and written in table order. A token this
//! build cannot read is kept where a list edit leaves it.

// -- Crate Imports --
use super::vocabulary::{parse_token, token_of};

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
    pub const ALL: [Detail; 5] = [
        Detail::HexagonIsland,
        Detail::TodayHexagon,
        Detail::HexBars,
        Detail::CapsLabels,
        Detail::QueryTime,
    ];

    pub fn token(self) -> &'static str {
        token_of(self, &Self::TOKENS)
    }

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

    pub fn contains(self, detail: Detail) -> bool {
        self.bits & detail.bit() != 0
    }

    pub const fn without(self, detail: Detail) -> Details {
        Details {
            bits: self.bits & !detail.bit(),
        }
    }

    /// The set as written: its details in table order, then `unread`, the
    /// tokens this build cannot read, kept where a list edit leaves them;
    /// `none` when that is nothing.
    pub fn text(self, unread: &[String]) -> String {
        let tokens: Vec<&str> = Detail::ALL
            .into_iter()
            .filter(|detail| self.contains(*detail))
            .map(|detail| -> &str { detail.token() })
            .chain(unread.iter().map(String::as_str))
            .collect();
        if tokens.is_empty() {
            "none".to_owned()
        } else {
            tokens.join(", ")
        }
    }

    /// The tokens of a written `details` value this build cannot read.
    pub fn unread_tokens(raw_value: &str) -> Vec<String> {
        Details::parse(raw_value).unknown_tokens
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
    use super::{Detail, Details};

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
