//! The words the look keys are written in: presets, forms, bar styles, vertical
//! widths, details, and accents. Each token matches ASCII case-insensitively and
//! is written lowercase. A custom accent is `#RRGGBB`, read in either case and
//! written uppercase. Pure data: `config` names no render type, so an accent is
//! a seed here and the app maps it onto the renderer's palette.

// ##########
// # Tokens #
// ##########

/// Look a token up in a table of `(value, token)` pairs, ignoring ASCII case.
pub(in crate::config) fn parse_token<Value: Copy>(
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
pub(in crate::config) fn token_of<Value: Copy + PartialEq>(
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
    /// Hangar as files name it from before it turned the dock on: the same
    /// look on the bar it had. Read, and never offered.
    Dock,
    Hangar,
    NightShift,
    DeepSpace,
    Mono,
}

impl LookPreset {
    /// Those offered, in order.
    pub const ALL: [LookPreset; 6] = [
        LookPreset::Corridor,
        LookPreset::Bridge,
        LookPreset::Hangar,
        LookPreset::NightShift,
        LookPreset::DeepSpace,
        LookPreset::Mono,
    ];

    const TOKENS: [(LookPreset, &'static str); 7] = [
        (LookPreset::Corridor, "corridor"),
        (LookPreset::Bridge, "bridge"),
        (LookPreset::Dock, "dock"),
        (LookPreset::Hangar, "hangar"),
        (LookPreset::NightShift, "night_shift"),
        (LookPreset::DeepSpace, "deep_space"),
        (LookPreset::Mono, "mono"),
    ];

    pub fn token(self) -> &'static str {
        token_of(self, &Self::TOKENS)
    }

    /// The preset offered in this one's place: itself, but for the older
    /// Hangar.
    pub fn offered(self) -> LookPreset {
        if self == LookPreset::Dock { LookPreset::Hangar } else { self }
    }

    pub(in crate::config) fn parse(raw_value: &str) -> Result<LookPreset, &'static str> {
        parse_token(
            raw_value,
            &Self::TOKENS,
            "corridor, bridge, hangar, night_shift, deep_space, or mono",
        )
    }
}

// ########
// # Form #
// ########

/// How a screen's bar sits on its band: one opaque strip, or islands floating
/// on a transparent band, both reserving the same band; or a dock, two bars:
/// the apps in a centred row at the bottom, the rest in a strip on top.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarForm {
    Docked,
    Islands,
    Dock,
}

impl BarForm {
    const TOKENS: [(BarForm, &'static str); 3] = [
        (BarForm::Docked, "docked"),
        (BarForm::Islands, "islands"),
        (BarForm::Dock, "dock"),
    ];

    pub fn token(self) -> &'static str {
        token_of(self, &Self::TOKENS)
    }

    pub(in crate::config) fn parse(raw_value: &str) -> Result<BarForm, &'static str> {
        parse_token(raw_value, &Self::TOKENS, "docked, islands, or dock")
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

    /// Whether a clock shows seconds: always in Console, else when the
    /// person turned them on. The bar's clock and the calendar follow this.
    pub fn shows_seconds(self, clock_seconds: bool) -> bool {
        self == BarStyle::Console || clock_seconds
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

    pub fn token(self) -> &'static str {
        token_of(self, &Self::TOKENS)
    }

    pub(in crate::config) fn parse(raw_value: &str) -> Result<BarWidth, &'static str> {
        parse_token(raw_value, &Self::TOKENS, "slim or wide")
    }
}

// ##########
// # Motion #
// ##########

/// How much Hexway animates: as Windows says, at half its durations, or not
/// at all.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MotionSetting {
    FollowWindows,
    Reduced,
    Off,
}

impl MotionSetting {
    pub const DEFAULT: MotionSetting = MotionSetting::FollowWindows;

    const TOKENS: [(MotionSetting, &'static str); 3] = [
        (MotionSetting::FollowWindows, "follow_windows"),
        (MotionSetting::Reduced, "reduced"),
        (MotionSetting::Off, "off"),
    ];

    pub fn token(self) -> &'static str {
        token_of(self, &Self::TOKENS)
    }

    pub(in crate::config) fn parse(raw_value: &str) -> Result<MotionSetting, &'static str> {
        parse_token(raw_value, &Self::TOKENS, "follow_windows, reduced, or off")
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{BarForm, BarStyle, BarWidth, LookPreset};

    #[test]
    fn every_token_parses_in_any_case_and_writes_lowercase() {
        for preset in LookPreset::ALL {
            let shouted = preset.token().to_ascii_uppercase();
            assert_eq!(LookPreset::parse(&shouted), Ok(preset));
        }
        assert_eq!(LookPreset::parse("Night_Shift"), Ok(LookPreset::NightShift));
        assert_eq!(BarForm::parse("ISLANDS"), Ok(BarForm::Islands));
        assert_eq!(BarForm::Docked.token(), "docked");
        assert_eq!(BarForm::parse("Dock"), Ok(BarForm::Dock));
        assert_eq!(BarForm::Dock.token(), "dock");
        assert_eq!(BarStyle::parse("Console"), Ok(BarStyle::Console));
        assert_eq!(BarWidth::parse("WIDE"), Ok(BarWidth::Wide));
        assert!(LookPreset::parse("night shift").is_err());
        assert!(BarForm::parse("island").is_err());
        assert!(BarWidth::parse("").is_err());
    }

    #[test]
    fn console_always_shows_seconds_and_premium_when_asked() {
        assert!(BarStyle::Console.shows_seconds(false));
        assert!(BarStyle::Console.shows_seconds(true));
        assert!(BarStyle::Premium.shows_seconds(true));
        assert!(!BarStyle::Premium.shows_seconds(false));
    }
}
