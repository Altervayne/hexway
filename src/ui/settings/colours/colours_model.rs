//! What the colours show of both grounds, as the application hands it over:
//! the look's palette on the dark ground and on the light one (a held
//! slider's draft included), the accent measured on each, the curated accents
//! as the live ground draws them, and the ground the Colours page previews.
//! The preview is the window's own choice: the application never sets it, and
//! a fresh model keeps the one the window holds.

// -- Crate Imports --
use super::super::model::SettingsModel;
use crate::config::{CuratedAccent, GroundToken};
use crate::render::Color;
use crate::render::theme::{
    AccentChoice, AccentRefusalKind, GlassBar, GlassMaterial, Ground, Palette, Rgb8, accent_verdict_on, glass_accent_verdict,
};

/// The accent on one ground: as drawn there, the raised surface it is
/// measured on, its contrast there, and whether the guards keep it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GroundVerdict {
    pub drawn: Rgb8,
    pub raised: Rgb8,
    pub ratio: f32,
    pub passes: bool,
}

/// Both grounds of the look, for the Colours page and Appearance.
#[derive(Clone, Debug, PartialEq)]
pub struct ColoursModel {
    pub dark: Palette,
    pub light: Palette,
    /// What the bar is drawn with on the live ground, for a sample of it.
    pub bar: Palette,
    /// The accent on the dark ground, then on the light one.
    pub verdicts: [GroundVerdict; 2],
    /// Each curated accent as the live ground draws it.
    pub accents: Vec<(CuratedAccent, Rgb8)>,
    /// The ground previewed when it is not the live one; `None` follows the
    /// live ground.
    pub previewing: Option<Ground>,
    /// The glass the look is made of; `None` while it is another style.
    pub glass: Option<GlassLook>,
}

/// The glass a look is made of, and what it draws everything but the bars
/// with on the dark ground, then on the light one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlassLook {
    pub material: GlassMaterial,
    pub live: Ground,
    pub grounds: [Palette; 2],
    /// The same for the bars.
    pub bars: [Palette; 2],
    /// What each material looks like on the live ground: frosted, smoked, and
    /// the lens in its colour.
    pub samples: [GlassBar; 3],
}

impl ColoursModel {
    /// The palette on `ground`.
    pub(in crate::ui) fn palette_on(&self, ground: Ground) -> &Palette {
        let [dark, light] = self.glass.as_ref().map_or([&self.dark, &self.light], |glass| glass.grounds.each_ref());
        match ground {
            Ground::Dark => dark,
            Ground::Light => light,
        }
    }

    /// The palette the bars are drawn with on `ground`.
    pub(in crate::ui) fn bar_on(&self, ground: Ground) -> &Palette {
        let [dark, light] = self.glass.as_ref().map_or([&self.dark, &self.light], |glass| glass.bars.each_ref());
        match ground {
            Ground::Dark => dark,
            Ground::Light => light,
        }
    }

    /// Whether `colour` may be the accent where the look is drawn: on its
    /// glass, which has a rule of its own, else on the surfaces of `drawn`.
    pub(in crate::ui) fn accent_verdict(&self, drawn: &Palette, colour: Rgb8) -> Result<(), AccentRefusalKind> {
        match &self.glass {
            Some(glass) => glass_accent_verdict(glass.material, glass.live, AccentChoice::Custom(colour)),
            None => accent_verdict_on(drawn, colour),
        }
    }

    /// `accent` as the live ground draws it, when the application said.
    pub(in crate::ui) fn drawn_accent(&self, accent: CuratedAccent) -> Option<Color> {
        self.accents
            .iter()
            .find(|(kept, _)| *kept == accent)
            .map(|(_, drawn)| drawn.to_color())
    }
}

/// The ground the look is drawn on now.
pub(in crate::ui) fn live_ground(model: &SettingsModel) -> Ground {
    match model.settings.look.ground {
        GroundToken::Dark => Ground::Dark,
        GroundToken::Light => Ground::Light,
    }
}

/// The ground the colours preview: the one chosen, else the live one.
pub(in crate::ui) fn previewed_ground(model: &SettingsModel) -> Ground {
    model.colours.previewing.unwrap_or_else(|| live_ground(model))
}

/// The preview `ground` asks for: none when it is the live one.
pub(in crate::ui) fn preview_of(model: &SettingsModel, ground: Ground) -> Option<Ground> {
    (ground != live_ground(model)).then_some(ground)
}

#[cfg(test)]
impl Default for ColoursModel {
    /// Corridor on both grounds, previewing the live one.
    fn default() -> ColoursModel {
        use crate::render::theme::{AccentPreset, SurfaceChoice, SurfaceFamily, ThemeChoice, verdicts_both};
        let dark = ThemeChoice::with_accent(AccentChoice::Preset(AccentPreset::Corridor));
        let light = ThemeChoice {
            ground: Ground::Light,
            surfaces: SurfaceChoice::Family(SurfaceFamily::Parchment),
            ..dark
        };
        let verdicts = verdicts_both(&dark, &light).map(|(ground, drawn, ratio, verdict)| {
            let palette = if ground == Ground::Dark { Palette::CORRIDOR } else { Palette::CORRIDOR_LIGHT };
            GroundVerdict { drawn, raised: Rgb8::from_color(palette.surface_raised), ratio, passes: verdict.is_ok() }
        });
        ColoursModel {
            dark: Palette::CORRIDOR,
            light: Palette::CORRIDOR_LIGHT,
            bar: Palette::CORRIDOR,
            verdicts,
            accents: Vec::new(),
            previewing: None,
            glass: None,
        }
    }
}
