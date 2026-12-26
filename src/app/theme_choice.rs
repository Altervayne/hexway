//! From the look as it resolves to what the renderer draws it with: the
//! accent, the surfaces and the text seeds in the theme's own terms, and the
//! palette they resolve to on either ground, with a seed drawn but not yet
//! written standing in for its key, and both grounds as the colours show
//! them. `config` names no render type, so the mapping lives here.

// Submodules.
mod glass_look;
#[cfg(test)]
mod glass_tests;
#[cfg(test)]
mod preset_tests;

// -- Std Imports --
use std::rc::Rc;

// -- Crate Imports --
use self::glass_look::{glass_instruments, glass_look, glass_material, glass_samples, glass_swatch, glass_verdicts};
use crate::config::{
    AccentRefusal, AccentSeed, ClampedSeed, CuratedAccent, EffectiveLook, GroundToken, HexColour,
    LightFamilyToken, LightSurfaceSetting, LookLayer, SurfaceFamilyToken, SurfaceSetting, ThemeGround, ThemeRules, preset_looks,
};
use crate::render::theme::{
    AccentChoice, AccentPreset, AccentRefusalKind, GlassBar, GlassPalettes, GlassPanel, Ground, Palette, Rgb8, SurfaceChoice,
    SurfaceFamily, ThemeChoice, choice_verdict, clamp_surface_seed, clamp_text_seed, glass_accent_verdict, glass_bar, glass_lens,
    glass_palettes, glass_panel, verdicts_both,
};
use crate::ui::{ColoursModel, GroundVerdict, PresetLook, SeedDraft};

/// The curated accents, each shown as the live ground draws it.
const CURATED: [CuratedAccent; 6] = [
    CuratedAccent::Corridor,
    CuratedAccent::Signal,
    CuratedAccent::Ion,
    CuratedAccent::Verdant,
    CuratedAccent::Nebula,
    CuratedAccent::Mono,
];

/// The renderer's colour rules in the resolver's terms.
pub(in crate::app) const THEME_RULES: ThemeRules = ThemeRules {
    accent: accent_verdict,
    seed: seed_drawn,
};

/// What a look is drawn with: the bar's palette, and everything else's. They
/// differ only under glass, where a bar stands on its own tint.
pub(in crate::app) struct DrawnPalettes {
    pub(in crate::app) main: Palette,
    pub(in crate::app) bar: Palette,
    /// What a bar draws with where its window has glass; `None` when the
    /// look is not glass.
    pub(in crate::app) glass: Option<Rc<GlassBar>>,
    /// The same for a menu, a preview and a panel.
    pub(in crate::app) panel_glass: Option<Rc<GlassPanel>>,
}

/// What a look is drawn with on the ground in effect, `draft` drawn in place
/// of its seed. Glass has surfaces and text of its own, so of the seeds only
/// the accent shows there, and on the lens, which marks in its ink and its
/// own colour, in the logo alone.
pub(in crate::app) fn drawn_palettes(look: &EffectiveLook, draft: Option<SeedDraft>) -> DrawnPalettes {
    let ground = live_ground(look);
    let Some(material) = glass_material(&look.glass, draft) else {
        let palette = palette_with_draft(look, draft, ground);
        return DrawnPalettes { main: palette, bar: palette, glass: None, panel_glass: None };
    };
    let accent = drafted_choice(look, draft, ground).accent;
    let GlassPalettes { bar, panel } = glass_palettes(material, ground, accent);
    DrawnPalettes {
        main: panel,
        bar,
        glass: Some(Rc::new(glass_bar(material, ground, accent))),
        panel_glass: Some(Rc::new(glass_panel(material, ground, accent))),
    }
}

/// The palette a look resolves to for everything but its bars, on the ground
/// in effect.
pub(in crate::app) fn palette_for(look: &EffectiveLook) -> Palette {
    drawn_palettes(look, None).main
}

/// The palette a look resolves to on `ground`, whichever is in effect.
pub(in crate::app) fn palette_for_ground(look: &EffectiveLook, ground: Ground) -> Palette {
    Palette::resolve(&choice_on(look, ground)).0
}

/// The palette the capture instruments draw with: the look's dark ground,
/// whatever the mode, since they lie over the screen's own content.
pub(in crate::app) fn instrument_palette(look: &EffectiveLook) -> Palette {
    glass_instruments(look).unwrap_or_else(|| palette_for_ground(look, Ground::Dark))
}

/// The palette a look resolves to on `ground` with `draft` drawn in place of
/// its seed: the accent's on either ground, a surfaces or text draft on its
/// own ground only.
pub(in crate::app) fn palette_with_draft(look: &EffectiveLook, draft: Option<SeedDraft>, ground: Ground) -> Palette {
    Palette::resolve(&drafted_choice(look, draft, ground)).0
}

/// The ground a look is drawn on now.
pub(in crate::app) fn live_ground(look: &EffectiveLook) -> Ground {
    ground_of(look.ground)
}

/// What the colours show of both grounds, with `draft` drawn in place of
/// its seed: each ground's palette, the bar's on the live one, the accent's verdict on each, the
/// curated accents as the live ground draws them, and the glass.
pub(in crate::app) fn colours_model(look: &EffectiveLook, draft: Option<SeedDraft>) -> ColoursModel {
    let [dark, light] = [Ground::Dark, Ground::Light].map(|ground| drafted_choice(look, draft, ground));
    let [dark_palette, light_palette] = [dark, light].map(|choice| Palette::resolve(&choice).0);
    let raised = |ground: Ground| match ground {
        Ground::Dark => Rgb8::from_color(dark_palette.surface_raised),
        Ground::Light => Rgb8::from_color(light_palette.surface_raised),
    };
    let verdicts = verdicts_both(&dark, &light).map(|(ground, drawn, ratio, verdict)| GroundVerdict {
        drawn,
        raised: raised(ground),
        ratio,
        passes: verdict.is_ok(),
    });
    let ground = live_ground(look);
    let glass = glass_material(&look.glass, draft).map(|material| {
        let samples = glass_samples(&look.glass, draft, ground, dark.accent);
        glass_look(material, samples, ground, dark.accent)
    });
    let accents = CURATED
        .into_iter()
        .map(|curated| {
            let accent = accent_choice(AccentSeed::Curated(curated));
            if let Some(drawn) = glass.as_ref().and_then(|glass| glass_swatch(glass, accent)) {
                return (curated, drawn);
            }
            let measured = verdicts_both(&ThemeChoice { accent, ..dark }, &ThemeChoice { accent, ..light });
            (curated, measured[usize::from(ground == Ground::Light)].1)
        })
        .collect();
    ColoursModel {
        dark: dark_palette,
        light: light_palette,
        bar: glass.as_ref().map_or_else(|| drawn_palettes(look, draft).bar, |glass| glass_palettes(glass.material, ground, dark.accent).bar),
        verdicts: glass.as_ref().map_or(verdicts, |glass| glass_verdicts(glass, dark.accent)),
        accents,
        previewing: None,
        glass,
    }
}

/// The look choosing each preset gives, with what it is drawn in on the
/// ground in effect.
pub(in crate::app) fn preset_samples(config_look: &LookLayer, settings_look: &LookLayer, system_uses_light: bool) -> Vec<PresetLook> {
    let sample = |look: EffectiveLook| {
        let DrawnPalettes { main: palette, bar, .. } = drawn_palettes(&look, None);
        PresetLook { palette, bar, look }
    };
    preset_looks(config_look, settings_look, THEME_RULES, system_uses_light).into_iter().map(sample).collect()
}

/// `look`'s choice on `ground` with `draft` in place of its seed, when the
/// draft is that ground's or the accent.
fn drafted_choice(look: &EffectiveLook, draft: Option<SeedDraft>, ground: Ground) -> ThemeChoice {
    let mut choice = choice_on(look, ground);
    match (draft, ground) {
        (Some(SeedDraft::Accent(colour)), _) => choice.accent = AccentChoice::Custom(colour),
        (Some(SeedDraft::Surfaces(colour)), Ground::Dark) | (Some(SeedDraft::LightSurfaces(colour)), Ground::Light) => {
            choice.surfaces = SurfaceChoice::Seed(colour);
        }
        (Some(SeedDraft::Text(colour)), Ground::Dark) | (Some(SeedDraft::LightText(colour)), Ground::Light) => {
            choice.text = Some(colour);
        }
        _ => {}
    }
    choice
}

/// What the renderer resolves a look's palette from, on the ground in
/// effect.
#[cfg(test)]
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
            glass: look.glass,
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
        SurfaceSetting::Family(SurfaceFamilyToken::Graphite) => SurfaceChoice::Family(SurfaceFamily::Graphite),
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

/// The renderer's verdict on `accent` as drawn on the ground in effect, or on
/// the glass standing there.
fn accent_verdict(accent: AccentSeed, ground: &ThemeGround) -> Result<(), AccentRefusal> {
    let (accent, live) = (accent_choice(accent), ground_of(ground.ground));
    let verdict = match glass_material(&ground.glass, None) {
        Some(material) => glass_accent_verdict(material, live, accent),
        None => choice_verdict(&ground_choice(accent, live, ground)),
    };
    verdict.map_err(|refusal| match refusal {
        AccentRefusalKind::TooFaint => AccentRefusal::TooFaint,
        AccentRefusalKind::NoReadableText => AccentRefusal::NoReadableText,
        AccentRefusalKind::TooCloseToAlert => AccentRefusal::TooCloseToAlert,
    })
}

/// The colour the renderer draws a seed with.
fn seed_drawn(seed: ClampedSeed, colour: HexColour) -> HexColour {
    let drawn = match seed {
        ClampedSeed::Surfaces => clamp_surface_seed(rgb(colour), Ground::Dark),
        ClampedSeed::Text => clamp_text_seed(rgb(colour), Ground::Dark),
        ClampedSeed::LightSurfaces => clamp_surface_seed(rgb(colour), Ground::Light),
        ClampedSeed::LightText => clamp_text_seed(rgb(colour), Ground::Light),
        ClampedSeed::Lens => glass_lens(rgb(colour)),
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
        AccentSeed::Custom { red, green, blue } => AccentChoice::Custom(Rgb8::new(red, green, blue)),
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{THEME_RULES, colours_model, instrument_palette, palette_for, palette_with_draft, theme_choice};
    use crate::config::{
        AccentRefusal, AccentSeed, ConfigFile, CuratedAccent, EffectiveGlass, GroundToken, HexColour, LightSurfaceSetting,
        LookLayer, LookPreset, ScreenFacts, SurfaceSetting, ThemeGround, resolve, store_from_text,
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
            glass: EffectiveGlass::DEFAULT,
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
            Ground::Dark,
        );
        assert_eq!(Rgb8::from_color(drafted.surface_base), Rgb8::new(0x10, 0x12, 0x16));
        let _ = LookLayer::default();
    }

    #[test]
    fn a_draft_is_drawn_on_its_own_ground_and_the_accent_on_both() {
        let look = look_of("");
        let fog = Rgb8::new(0xE9, 0xEC, 0xF0);
        let light = palette_with_draft(&look, Some(SeedDraft::LightSurfaces(fog)), Ground::Light);
        assert_eq!(Rgb8::from_color(light.surface_base), fog);
        let dark = palette_with_draft(&look, Some(SeedDraft::LightSurfaces(fog)), Ground::Dark);
        assert_eq!(dark, Palette::CORRIDOR, "a light seed leaves the dark ground as it is");
        let unchanged = palette_with_draft(&look, Some(SeedDraft::Text(Rgb8::new(0xE0, 0xE4, 0xE8))), Ground::Light);
        assert_eq!(unchanged, Palette::CORRIDOR_LIGHT);
        let teal = Rgb8::new(0x3C, 0xC4, 0xD8);
        let colours = colours_model(&look, Some(SeedDraft::Accent(teal)));
        assert_eq!(Rgb8::from_color(colours.dark.accent), teal);
        assert_eq!(colours.verdicts[0].drawn, teal);
        assert_ne!(colours.verdicts[1].drawn, teal, "deepened on light");
        assert_eq!(colours.verdicts[1].raised, Rgb8::from_color(colours.light.surface_raised));
    }

    #[test]
    fn the_colours_model_measures_both_grounds_and_shows_the_live_ground_s_accents() {
        let dark = colours_model(&look_of(""), None);
        assert_eq!((dark.dark, dark.light), (Palette::CORRIDOR, Palette::CORRIDOR_LIGHT));
        assert!(dark.verdicts.iter().all(|verdict| verdict.passes && verdict.ratio >= 4.5), "{:?}", dark.verdicts);
        assert_eq!(dark.verdicts[1].drawn, Rgb8::new(0xB0, 0x54, 0x0A));
        let corridor = |model: &crate::ui::ColoursModel| {
            model.accents.iter().find(|(accent, _)| *accent == CuratedAccent::Corridor).map(|(_, drawn)| *drawn)
        };
        assert_eq!(dark.accents.len(), 6);
        assert_eq!(corridor(&dark), Some(Rgb8::new(0xF2, 0x8C, 0x28)));
        let light = colours_model(&look_of("[colors]\nmode = light\n"), None);
        assert_eq!(corridor(&light), Some(Rgb8::new(0xB0, 0x54, 0x0A)));
        let refused = colours_model(&look_of("[colors]\naccent = #202020\nmode = light\n"), None);
        assert!(!refused.verdicts[0].passes && refused.verdicts[1].passes, "{:?}", refused.verdicts);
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
