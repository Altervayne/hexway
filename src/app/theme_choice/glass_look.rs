//! Glass as a look's colours call for it: what it is made of, a lens's colour
//! drawn but not yet written standing in for its key, and what the settings
//! window shows of it.

// -- Crate Imports --
use crate::config::{EffectiveGlass, EffectiveLook, MaterialToken};
use crate::render::theme::{
    AccentChoice, GlassBar, GlassMaterial, Ground, Palette, Rgb8, contrast_ratio, glass_accent, glass_accent_verdict, glass_bar, glass_palettes,
};
use crate::ui::{GlassLook, GroundVerdict, SeedDraft};

/// The lens's colour, or `draft`'s.
fn lens(glass: &EffectiveGlass, draft: Option<SeedDraft>) -> GlassMaterial {
    GlassMaterial::Lens(match draft {
        Some(SeedDraft::Lens(colour)) => colour,
        _ => super::rgb(glass.lens_colour),
    })
}

/// What the look's glass is made of, when it is glass.
pub(super) fn glass_material(glass: &EffectiveGlass, draft: Option<SeedDraft>) -> Option<GlassMaterial> {
    glass.is_on().then(|| match glass.material {
        MaterialToken::Frosted => GlassMaterial::Frosted,
        MaterialToken::Smoked => GlassMaterial::Smoked,
        MaterialToken::Lens => lens(glass, draft),
    })
}

/// What the capture instruments draw with under glass: its dark ground.
pub(super) fn glass_instruments(look: &EffectiveLook) -> Option<Palette> {
    let accent = super::choice_on(look, Ground::Dark).accent;
    glass_material(&look.glass, None).map(|material| glass_palettes(material, Ground::Dark, accent).panel)
}

/// Each material on `ground` with the look's own accent and lens.
pub(super) fn glass_samples(glass: &EffectiveGlass, draft: Option<SeedDraft>, ground: Ground, accent: AccentChoice) -> [GlassBar; 3] {
    [GlassMaterial::Frosted, GlassMaterial::Smoked, lens(glass, draft)].map(|material| glass_bar(material, ground, accent))
}

/// The look's glass on both grounds, `live` being the one in effect, with the
/// `samples` of every material.
pub(super) fn glass_look(material: GlassMaterial, samples: [GlassBar; 3], live: Ground, accent: AccentChoice) -> GlassLook {
    let [dark, light] = [Ground::Dark, Ground::Light].map(|ground| glass_palettes(material, ground, accent));
    GlassLook { material, live, grounds: [dark.panel, light.panel], bars: [dark.bar, light.bar], samples }
}

/// `accent` as the look's glass draws it on the live ground; `None` on the
/// lens, which draws none of it but the logo.
pub(super) fn glass_swatch(look: &GlassLook, accent: AccentChoice) -> Option<Rgb8> {
    (!matches!(look.material, GlassMaterial::Lens(_))).then(|| glass_accent(look.material, look.live, accent))
}

/// The accent as glass draws it on the dark ground, then on the light one.
pub(super) fn glass_verdicts(look: &GlassLook, accent: AccentChoice) -> [GroundVerdict; 2] {
    let [dark, light] = look.grounds;
    [(Ground::Dark, dark), (Ground::Light, light)].map(|(ground, palette)| {
        let (drawn, raised) = (Rgb8::from_color(palette.accent), Rgb8::from_color(palette.surface_raised));
        GroundVerdict {
            drawn,
            raised,
            ratio: contrast_ratio(drawn, raised),
            passes: glass_accent_verdict(look.material, ground, accent).is_ok(),
        }
    })
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::super::{colours_model, palette_for};
    use crate::config::{ConfigFile, CuratedAccent, EffectiveLook, ThemeRules, resolve, store_from_text};
    use crate::render::theme::Rgb8;

    fn look_of(text: &str) -> EffectiveLook {
        resolve(store_from_text(text).look(), &ConfigFile::default(), &[], ThemeRules::UNCHECKED).settings.look
    }

    #[test]
    fn a_swatch_shows_its_accent_as_the_glass_will_draw_it() {
        let accents = [("corridor", CuratedAccent::Corridor), ("nebula", CuratedAccent::Nebula), ("mono", CuratedAccent::Mono)];
        for mode in ["dark", "light"] {
            for material in ["frosted", "smoked"] {
                let keys = format!("[look]\nstyle = glass\nmaterial = {material}\n[colors]\nmode = {mode}\n");
                let shown = colours_model(&look_of(&keys), None).accents;
                for (name, curated) in accents {
                    let chosen = palette_for(&look_of(&format!("{keys}accent = {name}\n")));
                    let swatch = shown.iter().find(|(accent, _)| *accent == curated).expect("offered").1;
                    assert_eq!(swatch, Rgb8::from_color(chosen.accent), "{mode} {material} {name}");
                }
            }
        }
    }
}
