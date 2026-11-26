//! The colours of the light ground: the mode that picks the ground, the light
//! surfaces (a light family, or a custom `#RRGGBB` seed) and the light text
//! seed. The light family tokens are a closed set of their own, so a dark
//! family's token in `light_surfaces` is reported, never read as a light one.
//! Tokens read in either case and are written lowercase.

// -- Crate Imports --
use super::colors::HexColour;
use super::vocabulary::{parse_token, token_of};

pub(in crate::config) const KEY_MODE: &str = "mode";
pub(in crate::config) const KEY_LIGHT_SURFACES: &str = "light_surfaces";
pub(in crate::config) const KEY_LIGHT_TEXT: &str = "light_text";

// ########
// # Mode #
// ########

/// The ground Hexway draws on: dark, light, or the one Windows uses for its
/// taskbar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColourMode {
    Dark,
    Light,
    System,
}

impl ColourMode {
    pub const DEFAULT: ColourMode = ColourMode::Dark;

    pub const ALL: [ColourMode; 3] = [ColourMode::Dark, ColourMode::Light, ColourMode::System];

    const TOKENS: [(ColourMode, &'static str); 3] = [
        (ColourMode::Dark, "dark"),
        (ColourMode::Light, "light"),
        (ColourMode::System, "system"),
    ];

    #[cfg_attr(not(test), expect(dead_code, reason = "no settings row writes the mode"))]
    pub fn token(self) -> &'static str {
        token_of(self, &Self::TOKENS)
    }

    pub(in crate::config) fn parse(raw_value: &str) -> Result<ColourMode, &'static str> {
        parse_token(raw_value, &Self::TOKENS, "dark, light, or system")
    }

    /// The ground drawn: `system` takes light when Windows' taskbar is light.
    pub fn ground(self, system_uses_light: bool) -> GroundToken {
        match self {
            ColourMode::Dark => GroundToken::Dark,
            ColourMode::Light => GroundToken::Light,
            ColourMode::System if system_uses_light => GroundToken::Light,
            ColourMode::System => GroundToken::Dark,
        }
    }
}

/// The ground a look is drawn on, once the mode is settled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GroundToken {
    Dark,
    Light,
}

// ##################
// # Light surfaces #
// ##################

/// A curated set of light surfaces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LightFamilyToken {
    Parchment,
    Fog,
    Daylight,
}

impl LightFamilyToken {
    const TOKENS: [(LightFamilyToken, &'static str); 3] = [
        (LightFamilyToken::Parchment, "parchment"),
        (LightFamilyToken::Fog, "fog"),
        (LightFamilyToken::Daylight, "daylight"),
    ];
}

/// Where the light surfaces come from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LightSurfaceSetting {
    Family(LightFamilyToken),
    Custom(HexColour),
}

const EXPECTED_LIGHT_SURFACES: &str = "parchment, fog, daylight, or a #RRGGBB colour";

impl LightSurfaceSetting {
    /// The light surfaces when no file and no preset names any.
    pub const PARCHMENT: LightSurfaceSetting = LightSurfaceSetting::Family(LightFamilyToken::Parchment);

    pub(in crate::config) fn parse(raw_value: &str) -> Result<LightSurfaceSetting, &'static str> {
        if raw_value.starts_with('#') {
            return HexColour::parse(raw_value)
                .map(LightSurfaceSetting::Custom)
                .ok_or(EXPECTED_LIGHT_SURFACES);
        }
        parse_token(raw_value, &LightFamilyToken::TOKENS, EXPECTED_LIGHT_SURFACES)
            .map(LightSurfaceSetting::Family)
    }

    /// The canonical text: a family's token, or `#RRGGBB` in uppercase.
    pub fn canonical_text(self) -> String {
        match self {
            LightSurfaceSetting::Family(family) => {
                token_of(family, &LightFamilyToken::TOKENS).to_owned()
            }
            LightSurfaceSetting::Custom(colour) => colour.canonical_text(),
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{ColourMode, GroundToken, LightFamilyToken, LightSurfaceSetting};
    use crate::config::look::HexColour;
    use crate::config::settings::SettingsStore;
    use crate::config::store_from_text;

    /// What `settings.ini` holding `text` reports.
    fn reports(text: &str) -> Vec<String> {
        let mut diagnostics = Vec::new();
        SettingsStore::from_bytes(Some(text.as_bytes()), &mut diagnostics).expect("decodes");
        diagnostics.iter().map(ToString::to_string).collect()
    }

    #[test]
    fn the_light_keys_read_in_either_case_and_write_lowercase() {
        let store = store_from_text(
            "[colors]\nmode = LIGHT\nlight_surfaces = Fog\nlight_text = #1f1b16\n",
        );
        let look = store.look();
        assert_eq!(look.colour_mode, Some(ColourMode::Light));
        let surfaces = look.colour_seeds.light_surfaces.expect("light surfaces");
        assert_eq!(surfaces, LightSurfaceSetting::Family(LightFamilyToken::Fog));
        assert_eq!(surfaces.canonical_text(), "fog");
        let text = look.colour_seeds.light_text.expect("a light text seed");
        assert_eq!(text.canonical_text(), "#1F1B16");
        for mode in ColourMode::ALL {
            assert_eq!(ColourMode::parse(&mode.token().to_ascii_uppercase()), Ok(mode));
        }
        let custom = LightSurfaceSetting::parse("#f4f1ea").expect("a custom seed");
        let colour = HexColour { red: 0xF4, green: 0xF1, blue: 0xEA };
        assert_eq!(custom, LightSurfaceSetting::Custom(colour));
        assert_eq!(custom.canonical_text(), "#F4F1EA");
    }

    #[test]
    fn a_dark_family_in_light_surfaces_is_reported_with_the_light_tokens() {
        let text = "[colors]\nlight_surfaces = warm\n";
        assert_eq!(store_from_text(text).look().colour_seeds.light_surfaces, None);
        let problems = reports(text);
        assert!(
            problems.iter().any(|line| line.contains("parchment, fog, daylight, or a #RRGGBB colour")),
            "{problems:?}"
        );
    }

    #[test]
    fn an_unknown_mode_reads_as_dark_and_is_reported_naming_dark() {
        let text = "[colors]\nmode = sepia\n";
        assert_eq!(store_from_text(text).look().colour_mode, None);
        let problems = reports(text);
        assert!(problems.iter().any(|line| line.contains("'sepia'") && line.ends_with("using dark")), "{problems:?}");
    }

    #[test]
    fn system_follows_the_fact_and_the_others_ignore_it() {
        assert_eq!(ColourMode::System.ground(true), GroundToken::Light);
        assert_eq!(ColourMode::System.ground(false), GroundToken::Dark);
        for fact in [false, true] {
            assert_eq!(ColourMode::Dark.ground(fact), GroundToken::Dark);
            assert_eq!(ColourMode::Light.ground(fact), GroundToken::Light);
        }
    }
}
