//! The words Hexpick's keys take, each a closed set written as an English
//! token in every language: the copy format, the ruler's mode and unit, and
//! the picker's sample size. A token reads ignoring ASCII case and is
//! written in lower case.

/// How a picked colour is copied: code, the same in every language.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CopyFormat {
    Hex,
    Rgb,
    Hsl,
}

/// What the ruler measures.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RulerMode {
    Spacing,
    Line,
    Box,
}

/// The ruler's unit: the screen's physical pixels, or pixels at 100 percent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RulerUnit {
    Px,
    Dip,
}

pub(super) const COPY_FORMATS: [(CopyFormat, &str); 3] =
    [(CopyFormat::Hex, "hex"), (CopyFormat::Rgb, "rgb"), (CopyFormat::Hsl, "hsl")];
pub(super) const RULER_MODES: [(RulerMode, &str); 3] =
    [(RulerMode::Spacing, "spacing"), (RulerMode::Line, "line"), (RulerMode::Box, "box")];
pub(super) const RULER_UNITS: [(RulerUnit, &str); 2] = [(RulerUnit::Px, "px"), (RulerUnit::Dip, "dip")];
/// The sides of the squares of pixels a pick may average.
pub(super) const SAMPLE_SIZES: [(u8, &str); 3] = [(1, "1"), (3, "3"), (5, "5")];

/// The value a token names, ignoring ASCII case, or what a valid one is.
pub(super) fn parse_token<Value: Copy>(
    tokens: &[(Value, &'static str)],
    expected: &'static str,
) -> impl Fn(&str) -> Result<Value, &'static str> {
    move |raw_value| {
        tokens
            .iter()
            .find(|(_, token)| raw_value.eq_ignore_ascii_case(token))
            .map(|(value, _)| *value)
            .ok_or(expected)
    }
}

/// The token a value is written as.
#[cfg_attr(not(test), expect(dead_code, reason = "nothing in the app writes Hexpick's keys yet"))]
fn token_of<Value: PartialEq>(tokens: &[(Value, &'static str)], value: &Value) -> &'static str {
    tokens
        .iter()
        .find(|(candidate, _)| candidate == value)
        .map_or("", |(_, token)| token)
}

#[cfg_attr(not(test), expect(dead_code, reason = "nothing in the app writes Hexpick's keys yet"))]
impl CopyFormat {
    pub fn token(self) -> &'static str {
        token_of(&COPY_FORMATS, &self)
    }
}

#[cfg_attr(not(test), expect(dead_code, reason = "nothing in the app writes Hexpick's keys yet"))]
impl RulerMode {
    pub fn token(self) -> &'static str {
        token_of(&RULER_MODES, &self)
    }
}

#[cfg_attr(not(test), expect(dead_code, reason = "nothing in the app writes Hexpick's keys yet"))]
impl RulerUnit {
    pub fn token(self) -> &'static str {
        token_of(&RULER_UNITS, &self)
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{COPY_FORMATS, CopyFormat, RULER_MODES, RULER_UNITS, RulerMode, RulerUnit, parse_token};

    #[test]
    fn every_token_reads_back_as_its_value_in_any_case() {
        for (format, token) in COPY_FORMATS {
            assert_eq!(format.token(), token);
            assert_eq!(parse_token(&COPY_FORMATS, "")(&token.to_ascii_uppercase()), Ok(format));
        }
        for (mode, token) in RULER_MODES {
            assert_eq!((mode.token(), parse_token(&RULER_MODES, "")(token)), (token, Ok(mode)));
        }
        for (unit, token) in RULER_UNITS {
            assert_eq!((unit.token(), parse_token(&RULER_UNITS, "")(token)), (token, Ok(unit)));
        }
        assert_eq!(parse_token(&COPY_FORMATS, "hex, rgb, or hsl")("oklch"), Err("hex, rgb, or hsl"));
        assert_eq!(
            [CopyFormat::Hsl.token(), RulerMode::Box.token(), RulerUnit::Dip.token()],
            ["hsl", "box", "dip"]
        );
    }
}
