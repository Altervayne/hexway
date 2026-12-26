//! The preset table: one row per built-in look, and the single source of every
//! look default. A key the person set explicitly keeps winning over the row, so
//! choosing a preset never discards a hand-set value.

// -- Crate Imports --
use super::accent::{AccentSeed, CuratedAccent};
use super::colors::{HexColour, SurfaceFamilyToken, SurfaceSetting};
use super::details::{Detail, Details};
use super::light_colors::LightSurfaceSetting;
use super::vocabulary::{BarForm, BarStyle, LookPreset};

// ##############
// # Preset row #
// ##############

/// The look a preset supplies for every key the person left unset.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PresetRow {
    pub form: BarForm,
    pub bar_style: BarStyle,
    /// The look of Start: each preset dresses Start as it dresses its bars.
    pub start_style: BarStyle,
    pub details: Details,
    pub accent: AccentSeed,
    /// The cross-axis size of a top or bottom bar, in DIPs.
    pub thickness_logical_pixels: f32,
    pub surfaces: SurfaceSetting,
    /// The light ground's, tinted for each preset but Corridor.
    pub light_surfaces: LightSurfaceSetting,
}

const fn dark(red: u8, green: u8, blue: u8) -> SurfaceSetting {
    SurfaceSetting::Custom(HexColour { red, green, blue })
}

const fn light(red: u8, green: u8, blue: u8) -> LightSurfaceSetting {
    LightSurfaceSetting::Custom(HexColour { red, green, blue })
}

const VOID: SurfaceSetting = SurfaceSetting::Family(SurfaceFamilyToken::Void);
const GRAPHITE: SurfaceSetting = SurfaceSetting::Family(SurfaceFamilyToken::Graphite);

// Corridor is docked: islands reserve their band like a docked bar and are
// always visible, so docked stays the default until islands can pop out.
const CORRIDOR: PresetRow = PresetRow {
    form: BarForm::Docked,
    bar_style: BarStyle::Premium,
    start_style: BarStyle::Premium,
    details: Details::ALL,
    accent: AccentSeed::Curated(CuratedAccent::Corridor),
    thickness_logical_pixels: 48.0,
    surfaces: SurfaceSetting::WARM,
    light_surfaces: LightSurfaceSetting::PARCHMENT,
};

const BRIDGE: PresetRow = PresetRow {
    form: BarForm::Islands,
    bar_style: BarStyle::Console,
    start_style: BarStyle::Console,
    details: Details::ALL,
    accent: AccentSeed::Curated(CuratedAccent::Corridor),
    thickness_logical_pixels: 48.0,
    surfaces: dark(0x0D, 0x13, 0x1E),
    light_surfaces: light(0xDC, 0xE6, 0xF5),
};

const DOCK: PresetRow = PresetRow {
    form: BarForm::Docked,
    bar_style: BarStyle::Premium,
    start_style: BarStyle::Premium,
    details: Details::NONE,
    accent: AccentSeed::Curated(CuratedAccent::Corridor),
    thickness_logical_pixels: 40.0,
    surfaces: dark(0x14, 0x17, 0x0F),
    light_surfaces: light(0xE3, 0xEA, 0xD7),
};

const HANGAR: PresetRow = PresetRow { form: BarForm::Dock, ..DOCK };

// Its dark surfaces stay true black, which an OLED screen leaves unlit.
const NIGHT_SHIFT: PresetRow = PresetRow {
    form: BarForm::Docked,
    bar_style: BarStyle::Premium,
    start_style: BarStyle::Premium,
    details: Details::NONE.with(Detail::HexagonIsland),
    accent: AccentSeed::Curated(CuratedAccent::Corridor),
    thickness_logical_pixels: 40.0,
    surfaces: VOID,
    light_surfaces: light(0xEB, 0xE2, 0xF3),
};

const DEEP_SPACE: PresetRow = PresetRow {
    form: BarForm::Islands,
    bar_style: BarStyle::Console,
    start_style: BarStyle::Console,
    details: Details::ALL,
    accent: AccentSeed::Curated(CuratedAccent::Ion),
    thickness_logical_pixels: 48.0,
    surfaces: GRAPHITE,
    light_surfaces: light(0xD9, 0xEF, 0xEE),
};

const MONO: PresetRow = PresetRow {
    form: BarForm::Docked,
    bar_style: BarStyle::Premium,
    start_style: BarStyle::Premium,
    details: Details::NONE,
    accent: AccentSeed::Curated(CuratedAccent::Mono),
    thickness_logical_pixels: 32.0,
    surfaces: VOID,
    light_surfaces: light(0xF4, 0xF4, 0xF4),
};

impl LookPreset {
    /// The preset every layer falls back to.
    pub const DEFAULT: LookPreset = LookPreset::Corridor;

    /// This preset's row of defaults.
    pub fn row(self) -> PresetRow {
        match self {
            LookPreset::Corridor => CORRIDOR,
            LookPreset::Bridge => BRIDGE,
            LookPreset::Dock => DOCK,
            LookPreset::Hangar => HANGAR,
            LookPreset::NightShift => NIGHT_SHIFT,
            LookPreset::DeepSpace => DEEP_SPACE,
            LookPreset::Mono => MONO,
        }
    }

    /// The row under a person's preset that starts from this one: the
    /// surfaces the preset had before it brought any of its own, so one saved
    /// without a colour looks as it was saved.
    pub fn row_under_saved(self) -> PresetRow {
        let row = self.row();
        let own = matches!(self, LookPreset::Bridge | LookPreset::Dock);
        PresetRow {
            surfaces: if own { SurfaceSetting::WARM } else { row.surfaces },
            light_surfaces: if self == LookPreset::Hangar { row.light_surfaces } else { LightSurfaceSetting::PARCHMENT },
            ..row
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::super::accent::{AccentSeed, CuratedAccent};
    use super::super::details::Details;
    use super::super::vocabulary::{BarForm, BarStyle, LookPreset};
    use crate::config::resolve::{
        MAXIMUM_THICKNESS_LOGICAL_PIXELS, MINIMUM_THICKNESS_LOGICAL_PIXELS,
    };

    #[test]
    fn the_corridor_row_holds_the_documented_defaults() {
        let row = LookPreset::DEFAULT.row();
        assert_eq!(LookPreset::DEFAULT, LookPreset::Corridor);
        assert_eq!(row.form, BarForm::Docked);
        assert_eq!(row.bar_style, BarStyle::Premium);
        assert_eq!(row.details, Details::ALL);
        assert_eq!(row.accent, AccentSeed::Curated(CuratedAccent::Corridor));
        assert_eq!(row.thickness_logical_pixels, 48.0);
    }

    #[test]
    fn every_row_is_within_the_effective_ranges() {
        for preset in LookPreset::ALL {
            let thickness = preset.row().thickness_logical_pixels;
            assert!(
                (MINIMUM_THICKNESS_LOGICAL_PIXELS..=MAXIMUM_THICKNESS_LOGICAL_PIXELS)
                    .contains(&thickness),
                "{preset:?}"
            );
            assert_eq!(LookPreset::parse(preset.token()), Ok(preset));
        }
    }
}
