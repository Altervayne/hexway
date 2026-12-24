//! The glass keys of `[look]`: whether the look is glass, what the glass is
//! made of, and the lens's colour. Under glass `bar_style` and `start_style`
//! wait, and every surface takes the premium shapes in the material's colours.

// -- Crate Imports --
use super::colors::HexColour;
use super::vocabulary::{parse_token, token_of};
use crate::config::diagnostic::Diagnostic;
use crate::config::ini::IniSection;
use crate::config::values::read_value;

pub(in crate::config) const KEY_STYLE: &str = "style";
pub(in crate::config) const KEY_MATERIAL: &str = "material";
pub(in crate::config) const KEY_LENS_COLOUR: &str = "lens_colour";

// ##########
// # Values #
// ##########

/// The style of the whole look.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LookStyle {
    /// The bar and Start each take their own style.
    #[default]
    Standard,
    /// Everything stands on glass.
    Glass,
}

impl LookStyle {
    const TOKENS: [(LookStyle, &'static str); 2] = [(LookStyle::Standard, "standard"), (LookStyle::Glass, "glass")];

    pub fn token(self) -> &'static str {
        token_of(self, &Self::TOKENS)
    }

    fn parse(raw_value: &str) -> Result<LookStyle, &'static str> {
        parse_token(raw_value, &Self::TOKENS, "standard or glass")
    }
}

/// What the glass is made of.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MaterialToken {
    Frosted,
    #[default]
    Smoked,
    /// Coloured glass, in `lens_colour`.
    Lens,
}

impl MaterialToken {
    const TOKENS: [(MaterialToken, &'static str); 3] =
        [(MaterialToken::Frosted, "frosted"), (MaterialToken::Smoked, "smoked"), (MaterialToken::Lens, "lens")];

    pub fn token(self) -> &'static str {
        token_of(self, &Self::TOKENS)
    }

    fn parse(raw_value: &str) -> Result<MaterialToken, &'static str> {
        parse_token(raw_value, &Self::TOKENS, "frosted, smoked, or lens")
    }
}

/// What one file, or one preset, says about glass.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GlassLayer {
    pub style: Option<LookStyle>,
    pub material: Option<MaterialToken>,
    pub lens_colour: Option<HexColour>,
    /// The line the lens's colour is written on, for the line naming the
    /// colour it is drawn with.
    pub lens_colour_line: usize,
}

/// The glass keys as they apply.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EffectiveGlass {
    pub style: LookStyle,
    pub material: MaterialToken,
    /// The lens's colour as written.
    pub lens_colour: HexColour,
    /// The colour the lens is drawn in, when no text reads on the one written.
    pub lens_colour_used: Option<HexColour>,
}

impl EffectiveGlass {
    pub const DEFAULT: EffectiveGlass = EffectiveGlass {
        style: LookStyle::Standard,
        material: MaterialToken::Smoked,
        lens_colour: HexColour { red: 0xF2, green: 0x8C, blue: 0x28 },
        lens_colour_used: None,
    };

    pub fn is_on(&self) -> bool {
        self.style == LookStyle::Glass
    }

    /// Whether the lens's colour is drawn.
    pub fn shows_lens(&self) -> bool {
        self.is_on() && self.material == MaterialToken::Lens
    }

    /// `config.ini`'s keys over `settings.ini`'s over the preset's over the
    /// defaults, the lens's colour as written.
    pub(in crate::config) fn layered(layers: [&GlassLayer; 3]) -> EffectiveGlass {
        let default = Self::DEFAULT;
        EffectiveGlass {
            style: layers.iter().find_map(|layer| layer.style).unwrap_or(default.style),
            material: layers.iter().find_map(|layer| layer.material).unwrap_or(default.material),
            lens_colour: layers.iter().find_map(|layer| layer.lens_colour).unwrap_or(default.lens_colour),
            lens_colour_used: None,
        }
    }
}

// ##########
// # Reader #
// ##########

/// Read the glass keys of `[look]`, or of a preset record, into `glass`.
pub(super) fn read_glass_keys(section: &IniSection, fallback: &str, glass: &mut GlassLayer, diagnostics: &mut Vec<Diagnostic>) {
    glass.style = read_value(section, KEY_STYLE, LookStyle::parse, fallback, diagnostics).map(|(style, _)| style);
    glass.material =
        read_value(section, KEY_MATERIAL, MaterialToken::parse, fallback, diagnostics).map(|(material, _)| material);
    let parse_colour = |text: &str| HexColour::parse(text).ok_or("a #RRGGBB colour");
    let colour = read_value(section, KEY_LENS_COLOUR, parse_colour, fallback, diagnostics);
    glass.lens_colour_line = colour.as_ref().map_or(0, |(_, entry)| entry.line_number);
    glass.lens_colour = colour.map(|(colour, _)| colour);
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{EffectiveGlass, LookStyle, MaterialToken};
    use crate::config::{
        BarStyle, ConfigFile, Edit, EffectiveSettings, HexColour, SettingKey, ThemeRules, preset_entries, reload_config_file,
        resolve, store_from_text,
    };

    fn resolved(settings: &str, config: &str) -> EffectiveSettings {
        let store = store_from_text(settings);
        let config: ConfigFile = reload_config_file(Some(config.as_bytes())).expect("the file reads");
        resolve(store.look(), &config, &[], ThemeRules::UNCHECKED).settings
    }

    const COBALT: HexColour = HexColour { red: 0x15, green: 0x46, blue: 0xFF };

    #[test]
    fn the_keys_layer_over_their_defaults_and_config_ini_locks_them() {
        assert_eq!(resolved("", "").look.glass, EffectiveGlass::DEFAULT);
        assert!(!EffectiveGlass::DEFAULT.is_on(), "glass is chosen, never the default");
        assert_eq!(MaterialToken::default(), EffectiveGlass::DEFAULT.material);
        let written = "[look]\nstyle = Glass\nmaterial = LENS\nlens_colour = #1546ff\n";
        let settings = resolved(written, "");
        let glass = settings.look.glass;
        assert_eq!((glass.style, glass.material, glass.lens_colour), (LookStyle::Glass, MaterialToken::Lens, COBALT));
        assert!(!settings.is_locked(SettingKey::Style));
        let settings = resolved(written, "[look]\nstyle = standard\nmaterial = frosted\n");
        assert_eq!((settings.look.glass.style, settings.look.glass.material), (LookStyle::Standard, MaterialToken::Frosted));
        assert_eq!(settings.look.glass.lens_colour, COBALT);
        assert!(settings.is_locked(SettingKey::Style) && settings.is_locked(SettingKey::Material));
        assert!(!settings.is_locked(SettingKey::LensColour));
    }

    #[test]
    fn a_value_that_does_not_read_gives_way_to_the_next_layer() {
        let bad = "[look]\nstyle = glossy\nmaterial = oak\nlens_colour = amber\n";
        assert_eq!(resolved(bad, "").look.glass, EffectiveGlass::DEFAULT);
        let glass = resolved("[look]\nstyle = glass\nmaterial = lens\nlens_colour = #1546FF\n", bad).look.glass;
        assert_eq!((glass.style, glass.material, glass.lens_colour), (LookStyle::Glass, MaterialToken::Lens, COBALT));
    }

    #[test]
    fn under_glass_the_two_styles_wait_and_come_back_with_it_off() {
        let console = "[look]\npreset = bridge\nstart_style = console\n";
        let glass = resolved(&format!("{console}style = glass\n"), "");
        assert_eq!((glass.look.bar_style, glass.look.start_style), (BarStyle::Premium, BarStyle::Premium));
        let away = glass.away_from_default();
        assert_eq!(away, [SettingKey::Preset, SettingKey::Style], "a style that waits offers no reset");
        let off = resolved(&format!("{console}style = standard\nmaterial = lens\n"), "").look;
        assert_eq!((off.bar_style, off.start_style), (BarStyle::Console, BarStyle::Console));
    }

    #[test]
    fn each_edit_writes_its_key_beside_what_is_there_and_reads_back() {
        let edits = [Edit::Style(LookStyle::Glass), Edit::Material(MaterialToken::Lens), Edit::LensColour(COBALT)];
        let mut store = store_from_text("[look]\nform = islands\nlater = kept\n");
        for edit in edits {
            store = store.with_operations(&edit.operations()).expect("applies").0;
        }
        assert_eq!(
            store.line_texts(),
            ["[look]", "form = islands", "later = kept", "style = glass", "material = lens", "lens_colour = #1546FF"]
        );
        let glass = store.look().glass;
        assert_eq!(
            (glass.style, glass.material, glass.lens_colour),
            (Some(LookStyle::Glass), Some(MaterialToken::Lens), Some(COBALT))
        );
        for material in [MaterialToken::Frosted, MaterialToken::Smoked, MaterialToken::Lens] {
            assert_eq!(MaterialToken::parse(material.token()), Ok(material));
        }
    }

    #[test]
    fn a_preset_saved_under_glass_keeps_the_styles_that_wait() {
        let look = resolved("[look]\npreset = bridge\nstyle = glass\n", "").look;
        assert_eq!((look.bar_style, look.start_style), (BarStyle::Premium, BarStyle::Premium));
        let record: String = preset_entries(&look).iter().map(|(key, value)| format!("{} = {value}\n", key.name())).collect();
        // The base has styles of its own, so only the record can say Console.
        let store = store_from_text(&format!("[look]\npreset = preset.0a1b2c3d\n\n[preset.0a1b2c3d]\nname = Mine\nbase = corridor\n{record}"));
        let of = |store: &crate::config::SettingsStore| resolve(store.look(), &ConfigFile::default(), &[], ThemeRules::UNCHECKED).settings.look;
        let chosen = of(&store);
        assert!(chosen.glass.is_on());
        assert_eq!((chosen.bar_style, chosen.own_styles), (BarStyle::Premium, look.own_styles));
        let (back, _) = store.with_operations(&Edit::Style(LookStyle::Standard).operations()).expect("applies");
        let back = of(&back);
        assert_eq!((back.bar_style, back.start_style), (BarStyle::Console, BarStyle::Console));
    }

    #[test]
    fn a_preset_saved_under_glass_brings_it_back_and_another_says_nothing_of_it() {
        let look = resolved("[look]\nstyle = glass\nmaterial = lens\nlens_colour = #1546FF\n", "").look;
        let entries = preset_entries(&look);
        let record: String = entries.iter().map(|(key, value)| format!("{} = {value}\n", key.name())).collect();
        let chosen = format!("[look]\npreset = preset.0a1b2c3d\n\n[preset.0a1b2c3d]\nname = Mine\n{record}");
        assert_eq!(resolved(&chosen, "").look.glass, look.glass);
        let smoked = preset_entries(&resolved("[look]\nstyle = glass\n", "").look);
        assert!(!smoked.iter().any(|(key, _)| *key == SettingKey::LensColour), "a colour that does not show stays out");
        let standard = preset_entries(&resolved("[look]\nmaterial = lens\n", "").look);
        let glass_keys = [SettingKey::Style, SettingKey::Material, SettingKey::LensColour];
        assert!(!standard.iter().any(|(key, _)| glass_keys.contains(key)));
    }
}
