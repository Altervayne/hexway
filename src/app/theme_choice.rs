//! From the look as it resolves to what the renderer draws it with: the
//! accent, the surfaces and the text seeds in the theme's own terms, and the
//! palette they resolve to, with a seed drawn but not yet written standing
//! in for its key. `config` names no render type, so the mapping lives here.

// -- Crate Imports --
use crate::config::{
    AccentRefusal, AccentSeed, ClampedSeed, CuratedAccent, EffectiveLook, GroundToken, HexColour,
    LightFamilyToken, LightSurfaceSetting, SurfaceFamilyToken, SurfaceSetting, ThemeGround, ThemeRules,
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

/// The palette a look resolves to, on the ground in effect.
pub(in crate::app) fn palette_for(look: &EffectiveLook) -> Palette {
    Palette::resolve(&theme_choice(look)).0
}

/// The palette a look resolves to on `ground`, whichever is in effect.
pub(in crate::app) fn palette_for_ground(look: &EffectiveLook, ground: Ground) -> Palette {
    Palette::resolve(&choice_on(look, ground)).0
}

/// The palette the capture instruments draw with: the look's dark ground,
/// whatever the mode, since they lie over the screen's own content.
pub(in crate::app) fn instrument_palette(look: &EffectiveLook) -> Palette {
    palette_for_ground(look, Ground::Dark)
}

/// The palette a look resolves to with `draft` drawn in place of its seed.
/// A surfaces or text draft is a dark seed, so it is drawn on the dark
/// ground; an accent draft on the ground in effect.
pub(in crate::app) fn palette_with_draft(look: &EffectiveLook, draft: Option<SeedDraft>) -> Palette {
    let ground = match draft {
        Some(SeedDraft::Surfaces(_) | SeedDraft::Text(_)) => Ground::Dark,
        _ => ground_of(look.ground),
    };
    let mut choice = choice_on(look, ground);
    match draft {
        Some(SeedDraft::Accent(colour)) => choice.accent = AccentChoice::Custom(colour),
        Some(SeedDraft::Surfaces(colour)) => choice.surfaces = SurfaceChoice::Seed(colour),
        Some(SeedDraft::Text(colour)) => choice.text = Some(colour),
        None => {}
    }
    Palette::resolve(&choice).0
}

/// What the renderer resolves a look's palette from, on the ground in
/// effect.
pub(in crate::app) fn theme_choice(look: &EffectiveLook) -> ThemeChoice {
    choice_on(look, ground_of(look.ground))
}

/// What the renderer resolves a look's palette from on `ground`: that
/// ground's own surfaces and text.
fn choice_on(look: &EffectiveLook, ground: Ground) -> ThemeChoice {
    ground_choice(
        accent_choice(look.accent),
        ground,
        &ThemeGround {
            ground: look.ground,
            surfaces: look.surfaces,
            text: look.text,
            light_surfaces: look.light_surfaces,
            light_text: look.light_text,
        },
    )
}

/// `accent` on `ground`'s surfaces and text of `seeds`.
fn ground_choice(accent: AccentChoice, ground: Ground, seeds: &ThemeGround) -> ThemeChoice {
    let (surfaces, text) = match ground {
        Ground::Dark => (surface_choice(seeds.surfaces), seeds.text),
        Ground::Light => (light_surface_choice(seeds.light_surfaces), seeds.light_text),
    };
    ThemeChoice {
        accent,
        ground,
        surfaces,
        text: text.map(rgb),
    }
}

fn ground_of(ground: GroundToken) -> Ground {
    match ground {
        GroundToken::Dark => Ground::Dark,
        GroundToken::Light => Ground::Light,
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

/// The renderer's surfaces for a light surfaces setting.
fn light_surface_choice(surfaces: LightSurfaceSetting) -> SurfaceChoice {
    match surfaces {
        LightSurfaceSetting::Family(LightFamilyToken::Parchment) => {
            SurfaceChoice::Family(SurfaceFamily::Parchment)
        }
        LightSurfaceSetting::Family(LightFamilyToken::Fog) => SurfaceChoice::Family(SurfaceFamily::Fog),
        LightSurfaceSetting::Family(LightFamilyToken::Daylight) => {
            SurfaceChoice::Family(SurfaceFamily::Daylight)
        }
        LightSurfaceSetting::Custom(colour) => SurfaceChoice::Seed(rgb(colour)),
    }
}

/// The renderer's verdict on `accent` drawn on the ground in effect.
fn accent_verdict(accent: AccentSeed, ground: &ThemeGround) -> Result<(), AccentRefusal> {
    let choice = ground_choice(accent_choice(accent), ground_of(ground.ground), ground);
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
        ClampedSeed::LightSurfaces => clamp_surface_seed(rgb(colour), Ground::Light),
        ClampedSeed::LightText => clamp_text_seed(rgb(colour), Ground::Light),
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
    use super::{THEME_RULES, instrument_palette, palette_for, palette_with_draft, theme_choice};
    use crate::config::{
        AccentRefusal, AccentSeed, ConfigFile, GroundToken, HexColour, LightSurfaceSetting, LookLayer,
        LookPreset, ScreenFacts, SurfaceSetting, ThemeGround, resolve, store_from_text,
    };
    use crate::render::theme::{Ground, Palette, Rgb8};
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
            ground: GroundToken::Dark,
            surfaces: SurfaceSetting::WARM,
            text: None,
            light_surfaces: LightSurfaceSetting::PARCHMENT,
            light_text: None,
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

    #[test]
    fn light_mode_with_defaults_is_the_light_brand_palette_and_instruments_stay_dark() {
        let look = look_of("[colors]\nmode = light\n");
        assert_eq!(look.ground, GroundToken::Light);
        assert_eq!(palette_for(&look), Palette::CORRIDOR_LIGHT);
        assert_eq!(Ground::of(&palette_for(&look)), Ground::Light);
        assert_eq!(instrument_palette(&look), Palette::CORRIDOR);
        let fog = palette_for(&look_of("[colors]\nmode = light\nlight_surfaces = fog\n"));
        assert_eq!(Ground::of(&fog), Ground::Light);
        assert_ne!(fog, Palette::CORRIDOR_LIGHT);
    }

    #[test]
    fn a_light_seed_out_of_range_names_the_value_drawn() {
        let resolved = resolved_of("[colors]\nmode = light\nlight_surfaces = #404040\nlight_text = #1F1B16\n");
        let look = &resolved.settings.look;
        let used = look.light_surfaces_used.expect("a clamped light surface");
        assert_ne!(used.canonical_text(), "#404040");
        assert_eq!(look.light_text_used, None);
        assert_eq!(resolved.colour_reports.len(), 1, "{:?}", resolved.colour_reports);
        assert!(resolved.colour_reports[0].contains("light_surfaces '#404040'"), "{:?}", resolved.colour_reports);
        assert!(resolved.colour_reports[0].ends_with(&format!("drawn as {}", used.canonical_text())));
        let in_range = look_of("[colors]\nlight_surfaces = #F4F1EA\n");
        assert_eq!(in_range.light_surfaces_used, None);
    }

    #[test]
    fn an_accent_refused_on_dark_but_readable_on_light_is_kept_on_light() {
        let dark = look_of("[colors]\naccent = #202020\n");
        assert_eq!(dark.accent_refused.map(|refused| refused.reason), Some(AccentRefusal::TooFaint));
        let light = look_of("[colors]\nmode = light\naccent = #202020\n");
        let written = AccentSeed::Custom { red: 0x20, green: 0x20, blue: 0x20 };
        assert_eq!(light.accent, written);
        assert_eq!(light.accent_refused, None);
        assert!(Palette::resolve(&theme_choice(&light)).1.is_empty());
    }
}
