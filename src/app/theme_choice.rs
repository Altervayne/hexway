//! From the look as it resolves to what the renderer draws it with: the
//! accent, the surfaces and the text seeds in the theme's own terms, and the
//! palette they resolve to, with a seed drawn but not yet written standing
//! in for its key. `config` names no render type, so the mapping lives here.

// -- Crate Imports --
use crate::config::{
    AccentRefusal, AccentSeed, ClampedSeed, CuratedAccent, EffectiveLook, HexColour,
    SurfaceFamilyToken, SurfaceSetting, ThemeGround, ThemeRules,
};
use crate::render::theme::{
    AccentChoice, AccentPreset, AccentRefusalKind, Ground, Palette, Rgb8, SurfaceChoice,
    SurfaceFamily, ThemeChoice, choice_verdict, clamp_surface_seed, clamp_text_seed,
};
use crate::ui::SeedDraft;

/// The renderer's colour rules in the resolver's terms.
pub(in crate::app) const THEME_RULES: ThemeRules = ThemeRules {
    accent: accent_verdict,
    seed: seed_drawn,
};

/// The palette a look resolves to.
pub(in crate::app) fn palette_for(look: &EffectiveLook) -> Palette {
    Palette::resolve(&theme_choice(look)).0
}

/// The palette a look resolves to with `draft` drawn in place of its seed.
pub(in crate::app) fn palette_with_draft(look: &EffectiveLook, draft: Option<SeedDraft>) -> Palette {
    let mut choice = theme_choice(look);
    match draft {
        Some(SeedDraft::Accent(colour)) => choice.accent = AccentChoice::Custom(colour),
        Some(SeedDraft::Surfaces(colour)) => choice.surfaces = SurfaceChoice::Seed(colour),
        Some(SeedDraft::Text(colour)) => choice.text = Some(colour),
        None => {}
    }
    Palette::resolve(&choice).0
}

/// What the renderer resolves a look's palette from.
pub(in crate::app) fn theme_choice(look: &EffectiveLook) -> ThemeChoice {
    ThemeChoice {
        accent: accent_choice(look.accent),
        ground: Ground::Dark,
        surfaces: surface_choice(look.surfaces),
        text: look.text.map(rgb),
    }
}

fn rgb(colour: HexColour) -> Rgb8 {
    Rgb8::new(colour.red, colour.green, colour.blue)
}

/// The renderer's surfaces for a surfaces setting.
fn surface_choice(surfaces: SurfaceSetting) -> SurfaceChoice {
    match surfaces {
        SurfaceSetting::Family(SurfaceFamilyToken::Warm) => SurfaceChoice::Family(SurfaceFamily::Warm),
        SurfaceSetting::Family(SurfaceFamilyToken::Graphite) => {
            SurfaceChoice::Family(SurfaceFamily::Graphite)
        }
        SurfaceSetting::Family(SurfaceFamilyToken::Void) => SurfaceChoice::Family(SurfaceFamily::Void),
        SurfaceSetting::Custom(colour) => SurfaceChoice::Seed(rgb(colour)),
    }
}

/// The renderer's verdict on `accent` drawn on `ground`.
fn accent_verdict(accent: AccentSeed, ground: &ThemeGround) -> Result<(), AccentRefusal> {
    let choice = ThemeChoice {
        accent: accent_choice(accent),
        ground: Ground::Dark,
        surfaces: surface_choice(ground.surfaces),
        text: ground.text.map(rgb),
    };
    choice_verdict(&choice).map_err(|refusal| match refusal {
        AccentRefusalKind::TooFaint => AccentRefusal::TooFaint,
        AccentRefusalKind::NoReadableText => AccentRefusal::NoReadableText,
        AccentRefusalKind::TooCloseToAlert => AccentRefusal::TooCloseToAlert,
    })
}

/// The colour the renderer draws a surface or text seed with.
fn seed_drawn(seed: ClampedSeed, colour: HexColour) -> HexColour {
    let drawn = match seed {
        ClampedSeed::Surfaces => clamp_surface_seed(rgb(colour), Ground::Dark),
        ClampedSeed::Text => clamp_text_seed(rgb(colour), Ground::Dark),
    };
    HexColour {
        red: drawn.red,
        green: drawn.green,
        blue: drawn.blue,
    }
}

/// The renderer's accent for an accent seed.
fn accent_choice(accent: AccentSeed) -> AccentChoice {
    match accent {
        AccentSeed::Curated(curated) => AccentChoice::Preset(match curated {
            CuratedAccent::Corridor => AccentPreset::Corridor,
            CuratedAccent::Signal => AccentPreset::Signal,
            CuratedAccent::Ion => AccentPreset::Ion,
            CuratedAccent::Verdant => AccentPreset::Verdant,
            CuratedAccent::Nebula => AccentPreset::Nebula,
            CuratedAccent::Mono => AccentPreset::Mono,
        }),
        AccentSeed::Custom { red, green, blue } => {
            AccentChoice::Custom(Rgb8::new(red, green, blue))
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{THEME_RULES, palette_for, palette_with_draft, theme_choice};
    use crate::config::{
        AccentRefusal, AccentSeed, ConfigFile, HexColour, LookLayer, LookPreset, ScreenFacts,
        SurfaceSetting, ThemeGround, resolve, store_from_text,
    };
    use crate::render::theme::{Palette, Rgb8};
    use crate::ui::SeedDraft;

    fn resolved_of(text: &str) -> crate::config::Resolved {
        let screens = [ScreenFacts {
            device_name: r"\\.\DISPLAY1",
            is_main: true,
            is_primary: true,
            bar: None,
        }];
        let store = store_from_text(text);
        resolve(store.look(), &ConfigFile::default(), &screens, THEME_RULES)
    }

    fn look_of(text: &str) -> crate::config::EffectiveLook {
        resolved_of(text).settings.look
    }

    #[test]
    fn the_guard_passes_a_readable_accent_and_names_why_it_refuses_one() {
        let warm = ThemeGround {
            surfaces: SurfaceSetting::WARM,
            text: None,
        };
        let custom = |red, green, blue| AccentSeed::Custom { red, green, blue };
        assert_eq!((THEME_RULES.accent)(custom(0x3C, 0xC4, 0xD8), &warm), Ok(()));
        assert_eq!(
            (THEME_RULES.accent)(custom(0x20, 0x20, 0x20), &warm),
            Err(AccentRefusal::TooFaint)
        );
        assert_eq!(
            (THEME_RULES.accent)(custom(0xE0, 0x53, 0x3B), &warm),
            Err(AccentRefusal::TooCloseToAlert)
        );
    }

    #[test]
    fn an_accent_refused_on_custom_surfaces_is_kept_as_refused_and_the_palette_agrees() {
        // Readable on Warm, too dark on the lightest surfaces a seed allows.
        let on_light = |accent: &str| format!("[colors]\naccent = {accent}\nsurfaces = #241E17\n");
        let accent = (40..80)
            .map(|step| {
                let hsl = crate::render::theme::Hsl {
                    hue: 265.0,
                    saturation: 0.6,
                    lightness: step as f32 / 100.0,
                };
                let rgb = hsl.to_rgb8();
                format!("#{:02X}{:02X}{:02X}", rgb.red, rgb.green, rgb.blue)
            })
            .find(|accent| {
                look_of(&format!("[colors]\naccent = {accent}\n")).accent_refused.is_none()
                    && look_of(&on_light(accent)).accent_refused.is_some()
            })
            .expect("an accent readable on Warm and not on the lightest surfaces");
        let resolved = resolved_of(&on_light(&accent));
        let look = &resolved.settings.look;
        let refused = look.accent_refused.expect("refused on these surfaces");
        assert_eq!(refused.reason, AccentRefusal::TooFaint);
        assert_eq!(look.accent, LookPreset::Corridor.row().accent);
        assert!(Palette::resolve(&theme_choice(look)).1.is_empty());
        assert!(
            resolved.colour_reports[0].contains(&format!("accent '{accent}'")),
            "{:?}",
            resolved.colour_reports
        );
    }

    #[test]
    fn a_seed_out_of_range_names_the_value_drawn_and_one_in_range_says_nothing() {
        let resolved = resolved_of("[colors]\nsurfaces = #FF8000\ntext = #E0E4E8\n");
        let look = &resolved.settings.look;
        let used = look.surfaces_used.expect("a clamped surface");
        let written = HexColour {
            red: 0xFF,
            green: 0x80,
            blue: 0x00,
        };
        assert_ne!(used, written);
        assert_eq!(look.text_used, None);
        assert_eq!(resolved.colour_reports.len(), 1);
        let ending = format!("drawn as {}", used.canonical_text());
        assert!(resolved.colour_reports[0].ends_with(&ending));
        assert_eq!(look_of("[colors]\nsurfaces = #15120E\n").surfaces_used, None);
    }

    #[test]
    fn the_corridor_look_resolves_to_the_brand_palette_and_seeds_change_it() {
        assert_eq!(palette_for(&look_of("")), Palette::CORRIDOR);
        let void = palette_for(&look_of("[colors]\nsurfaces = void\n"));
        assert_eq!(Rgb8::from_color(void.surface_base), Rgb8::new(0, 0, 0));
        let drafted = palette_with_draft(
            &look_of(""),
            Some(SeedDraft::Surfaces(Rgb8::new(0x10, 0x12, 0x16))),
        );
        assert_eq!(Rgb8::from_color(drafted.surface_base), Rgb8::new(0x10, 0x12, 0x16));
        let _ = LookLayer::default();
    }
}
