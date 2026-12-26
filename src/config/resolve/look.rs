//! The look as it resolves: `config.ini`'s key, then `settings.ini`'s, then
//! the chosen user preset's, then the base preset's row. The preset itself is
//! layered the same way; a user preset the file no longer holds reads as its
//! built-in base, Corridor when none is named. Thickness is clamped here. The
//! mode is the exception: only the two files set it, so loading a preset
//! never changes the ground.

// -- Crate Imports --
use super::accent::{
    ClampedSeed, RefusedAccent, ThemeGround, ThemeRules, Written, drawn_seed, resolve_accent,
    written_accent,
};
use super::glass::resolve_glass;
use super::{clamp_thickness, layered};
use crate::config::diagnostic::FilePolicy;
use crate::config::look::{
    AccentSeed, BarForm, BarStyle, BarWidth, ColourMode, ColourSeeds, Details, EffectiveGlass, GroundToken, HexColour,
    LightSurfaceSetting, LookLayer, LookPreset, PRESET_PREFIX, PresetRow, SECTION_COLORS, StartButtonLook, SurfaceSetting,
    UserPreset,
};

/// The styles chosen for the bar and for Start, whatever is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OwnStyles {
    pub bar: BarStyle,
    pub start: BarStyle,
}

/// The look every bar and Start draw from.
#[derive(Clone, Debug, PartialEq)]
pub struct EffectiveLook {
    /// The built-in preset whose row fills what is unset: a user preset's
    /// base when one is chosen.
    pub preset: LookPreset,
    /// The person's preset chosen, by id, when the file holds it.
    pub user_preset: Option<String>,
    pub form: BarForm,
    pub bar_style: BarStyle,
    pub start_style: BarStyle,
    /// The two styles as chosen, which wait under glass.
    pub own_styles: OwnStyles,
    /// The glass keys; under glass `bar_style` and `start_style` read premium.
    pub glass: EffectiveGlass,
    pub details: Details,
    pub accent: AccentSeed,
    pub thickness_logical_pixels: f32,
    pub width: BarWidth,
    /// Whether the clock shows seconds: a bar draws them, though no preset
    /// sets them.
    pub clock_seconds: bool,
    /// Whether the bar's far corner is the Show desktop button; no preset
    /// sets it.
    pub show_desktop_button: bool,
    /// The Start button's own look; not a preset column.
    pub start_button: StartButtonLook,
    /// The mode as set, and the ground it draws on: `system` follows
    /// whether Windows' taskbar is light.
    pub mode: ColourMode,
    pub ground: GroundToken,
    /// The surfaces as written; the renderer clamps a custom seed.
    pub surfaces: SurfaceSetting,
    /// The primary text's seed as written; `None` keeps the kept text.
    pub text: Option<HexColour>,
    /// The light ground's surfaces and text seed, as `surfaces` and `text`;
    /// the preset's when nothing names light surfaces.
    pub light_surfaces: LightSurfaceSetting,
    pub light_text: Option<HexColour>,
    /// The person's own object colours, oldest first.
    pub object_colors: Vec<HexColour>,
    /// The accent the files chose, when the guard refused it on these
    /// surfaces and this text and `accent` stands in for it.
    pub accent_refused: Option<RefusedAccent>,
    /// The colours a custom surface seed and the text seed are drawn with,
    /// when the renderer holds them in their range.
    pub surfaces_used: Option<HexColour>,
    pub text_used: Option<HexColour>,
    pub light_surfaces_used: Option<HexColour>,
    pub light_text_used: Option<HexColour>,
}

impl EffectiveLook {
    /// What fills the keys nothing sets.
    pub(super) fn preset_row(&self) -> PresetRow {
        preset_row(self.preset, self.user_preset.is_some())
    }

    /// The surfaces the preset in use brings, over which nothing is set by
    /// hand, the dark ground's then the light one's; the person's own is one
    /// of `presets`.
    pub fn preset_surfaces(&self, presets: &[UserPreset]) -> (SurfaceSetting, LightSurfaceSetting) {
        let row = self.preset_row();
        let own = self.user_preset.as_ref().and_then(|id| presets.iter().find(|preset| preset.id == *id));
        let seeds = own.map(|own| &own.look.colour_seeds);
        (
            seeds.and_then(|seeds| seeds.surfaces).unwrap_or(row.surfaces),
            seeds.and_then(|seeds| seeds.light_surfaces).unwrap_or(row.light_surfaces),
        )
    }
}

fn preset_row(preset: LookPreset, saved: bool) -> PresetRow {
    if saved { preset.row_under_saved() } else { preset.row() }
}

/// Resolve the look, with a line for each accent the guard refused and
/// each seed drawn held in its range; `system_uses_light` settles the ground
/// of `mode = system`.
pub(super) fn resolve_look(
    config_look: &LookLayer,
    settings_look: &LookLayer,
    rules: ThemeRules,
    system_uses_light: bool,
) -> (EffectiveLook, Vec<String>) {
    let (built_in, chosen_id) = if config_look.preset.is_some() || config_look.user_preset.is_some() {
        (config_look.preset, config_look.user_preset.as_deref())
    } else {
        (settings_look.preset, settings_look.user_preset.as_deref())
    };
    let user: Option<&UserPreset> = chosen_id.and_then(|id| {
        settings_look
            .user_presets
            .iter()
            .find(|preset| preset.id == id)
    });
    let preset = user
        .map(|user| user.base)
        .or(built_in)
        .unwrap_or(LookPreset::DEFAULT);
    let row = preset_row(preset, user.is_some());
    let empty = LookLayer::default();
    let own = user.map_or(&empty, |user| &user.look);
    let own_section = user.map_or_else(String::new, |user| format!("{PRESET_PREFIX}{}", user.id));
    let layers = [
        (FilePolicy::ConfigFile, SECTION_COLORS.to_owned(), config_look),
        (FilePolicy::SettingsFile, SECTION_COLORS.to_owned(), settings_look),
        (FilePolicy::SettingsFile, own_section.clone(), own),
    ];
    let surfaces_written = first_written(&layers, |seeds| {
        seeds.surfaces.map(|surfaces| (surfaces, seeds.surfaces_line))
    });
    let text_written = first_written(&layers, |seeds| seeds.text.map(|text| (text, seeds.text_line)));
    let light_surfaces_written = first_written(&layers, |seeds| {
        seeds.light_surfaces.map(|surfaces| (surfaces, seeds.light_surfaces_line))
    });
    let light_text_written =
        first_written(&layers, |seeds| seeds.light_text.map(|text| (text, seeds.light_text_line)));
    let surfaces = surfaces_written.as_ref().map_or(row.surfaces, |written| written.value);
    let light_surfaces = light_surfaces_written
        .as_ref()
        .map_or(row.light_surfaces, |written| written.value);
    let custom_surfaces = custom_seed(surfaces_written, |surfaces| match surfaces {
        SurfaceSetting::Custom(colour) => Some(colour),
        SurfaceSetting::Family(_) => None,
    });
    let custom_light_surfaces = custom_seed(light_surfaces_written, |surfaces| match surfaces {
        LightSurfaceSetting::Custom(colour) => Some(colour),
        LightSurfaceSetting::Family(_) => None,
    });
    let (glass, mut reports) = resolve_glass([config_look, settings_look, own], &own_section, rules);
    let mut drawn = |written: Option<&Written<HexColour>>, seed: ClampedSeed| {
        let (used, lines) = drawn_seed(written, seed, rules);
        // Glass has surfaces and text of its own: the look shows none of these.
        reports.extend(lines.into_iter().filter(|_| !glass.is_on()));
        used
    };
    let surfaces_used = drawn(custom_surfaces.as_ref(), ClampedSeed::Surfaces);
    let text_used = drawn(text_written.as_ref(), ClampedSeed::Text);
    let light_surfaces_used = drawn(custom_light_surfaces.as_ref(), ClampedSeed::LightSurfaces);
    let light_text_used = drawn(light_text_written.as_ref(), ClampedSeed::LightText);
    // Only the two files set the mode: a preset never moves it.
    let mode = layered(config_look.colour_mode, settings_look.colour_mode, ColourMode::DEFAULT);
    let ground = ThemeGround {
        ground: mode.ground(system_uses_light),
        surfaces,
        text: text_written.as_ref().map(|written| written.value),
        light_surfaces,
        light_text: light_text_written.as_ref().map(|written| written.value),
        glass,
    };
    let own_accent = own.accent.map(|setting| Written {
        policy: FilePolicy::SettingsFile,
        section: own_section,
        value: setting.seed,
        line_number: setting.line_number,
    });
    let (accent, accent_refused, accent_reports) = resolve_accent(
        [
            written_accent(FilePolicy::ConfigFile, config_look.accent),
            written_accent(FilePolicy::SettingsFile, settings_look.accent),
            own_accent,
        ],
        row.accent,
        &ground,
        rules,
    );
    reports.extend(accent_reports);
    let seeds = |layer: &LookLayer| layer.colour_seeds.clone();
    let (config_seeds, settings_seeds, own_seeds) =
        (seeds(config_look), seeds(settings_look), seeds(own));
    let own_styles = OwnStyles {
        bar: layered(config_look.bar_style, settings_look.bar_style.or(own.bar_style), row.bar_style),
        start: layered(config_look.start_style, settings_look.start_style.or(own.start_style), row.start_style),
    };
    let drawn_style = |own: BarStyle| if glass.is_on() { BarStyle::Premium } else { own };
    let look = EffectiveLook {
        preset,
        user_preset: user.map(|user| user.id.clone()),
        form: layered(config_look.form, settings_look.form.or(own.form), row.form),
        bar_style: drawn_style(own_styles.bar),
        start_style: drawn_style(own_styles.start),
        own_styles,
        glass,
        details: layered(
            config_look.details,
            settings_look.details.or(own.details),
            row.details,
        ),
        accent,
        thickness_logical_pixels: clamp_thickness(layered(
            config_look.thickness_logical_pixels,
            settings_look.thickness_logical_pixels.or(own.thickness_logical_pixels),
            row.thickness_logical_pixels,
        )),
        width: layered(
            config_look.width,
            settings_look.width.or(own.width),
            BarWidth::DEFAULT,
        ),
        clock_seconds: layered(config_look.clock_seconds, settings_look.clock_seconds, false),
        show_desktop_button: layered(config_look.show_desktop_button, settings_look.show_desktop_button, true),
        start_button: StartButtonLook::layered(
            &config_look.start_button,
            &settings_look.start_button.under(&own.start_button),
        ),
        mode,
        ground: ground.ground,
        surfaces,
        text: ground.text,
        light_surfaces,
        light_text: ground.light_text,
        object_colors: config_seeds
            .object_colors
            .or(settings_seeds.object_colors)
            .or(own_seeds.object_colors)
            .unwrap_or_default(),
        accent_refused,
        surfaces_used,
        text_used,
        light_surfaces_used,
        light_text_used,
    };
    (look, reports)
}

/// A surfaces setting as written, as its custom seed where it is one.
fn custom_seed<Setting>(
    written: Option<Written<Setting>>,
    custom: impl Fn(Setting) -> Option<HexColour>,
) -> Option<Written<HexColour>> {
    let written = written?;
    Some(Written {
        value: custom(written.value)?,
        policy: written.policy,
        section: written.section,
        line_number: written.line_number,
    })
}

/// The first layer that writes a colour key, with where it is written.
fn first_written<Value>(
    layers: &[(FilePolicy, String, &LookLayer); 3],
    read: impl Fn(&ColourSeeds) -> Option<(Value, usize)>,
) -> Option<Written<Value>> {
    layers.iter().find_map(|(policy, section, layer)| {
        read(&layer.colour_seeds).map(|(value, line_number)| Written {
            policy: *policy,
            section: section.clone(),
            value,
            line_number,
        })
    })
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::resolve_look;
    use crate::config::look::{
        BarForm, ColourMode, GroundToken, HexColour, LightFamilyToken, LightSurfaceSetting, LookPreset, SettingKey,
        SurfaceFamilyToken, SurfaceSetting,
    };
    use crate::config::resolve::{ScreenFacts, ThemeRules, resolve};
    use crate::config::{ConfigFile, LookLayer, store_from_text};

    const PASSES: ThemeRules = ThemeRules::UNCHECKED;

    #[test]
    fn a_user_preset_fills_under_the_files_and_over_its_base() {
        let store = store_from_text(
            "[look]\npreset = preset.0a1b2c3d\nthickness = 32\n\n[preset.0a1b2c3d]\nname = Mine\n\
             base = deep_space\nform = docked\nthickness = 40\nsurfaces = void\n",
        );
        let (look, _) = resolve_look(&LookLayer::default(), store.look(), PASSES, false);
        assert_eq!(look.preset, LookPreset::DeepSpace);
        assert_eq!(look.user_preset.as_deref(), Some("0a1b2c3d"));
        assert_eq!(look.form, BarForm::Docked);
        assert_eq!(look.thickness_logical_pixels, 32.0);
        assert_eq!(
            look.surfaces,
            SurfaceSetting::Family(SurfaceFamilyToken::Void)
        );
        // Deep space's own accent fills what the preset leaves out.
        assert_eq!(look.accent, LookPreset::DeepSpace.row().accent);
    }

    #[test]
    fn a_missing_user_preset_reads_as_corridor_and_config_ini_chooses_first() {
        let dangling = store_from_text("[look]\npreset = preset.0a1b2c3d\n");
        let (look, _) = resolve_look(&LookLayer::default(), dangling.look(), PASSES, false);
        assert_eq!(look.preset, LookPreset::Corridor);
        assert_eq!(look.user_preset, None);
        let config = LookLayer {
            preset: Some(LookPreset::Mono),
            ..LookLayer::default()
        };
        let chosen = store_from_text(
            "[look]\npreset = preset.0a1b2c3d\n\n[preset.0a1b2c3d]\nbase = dock\n",
        );
        let (look, _) = resolve_look(&config, chosen.look(), PASSES, false);
        assert_eq!(look.preset, LookPreset::Mono);
        assert_eq!(
            look.surfaces,
            SurfaceSetting::Family(SurfaceFamilyToken::Void)
        );
    }

    #[test]
    fn system_follows_the_fact_both_ways_and_dark_is_the_default() {
        let system = store_from_text("[colors]\nmode = system\n");
        let (light, _) = resolve_look(&LookLayer::default(), system.look(), PASSES, true);
        assert_eq!((light.mode, light.ground), (ColourMode::System, GroundToken::Light));
        let (dark, _) = resolve_look(&LookLayer::default(), system.look(), PASSES, false);
        assert_eq!((dark.mode, dark.ground), (ColourMode::System, GroundToken::Dark));
        let (unset, _) = resolve_look(&LookLayer::default(), &LookLayer::default(), PASSES, true);
        assert_eq!((unset.mode, unset.ground), (ColourMode::Dark, GroundToken::Dark));
    }

    #[test]
    fn missing_light_surfaces_resolve_to_parchment_and_a_preset_fills_them() {
        let none = store_from_text("[colors]\nmode = light\n");
        let (look, reports) = resolve_look(&LookLayer::default(), none.look(), PASSES, false);
        assert_eq!(look.light_surfaces, LightSurfaceSetting::PARCHMENT);
        assert_eq!(look.light_text, None);
        assert!(reports.is_empty(), "{reports:?}");
        let preset = store_from_text(
            "[look]\npreset = preset.0a1b2c3d\n\n[preset.0a1b2c3d]\nlight_surfaces = daylight\n\
             light_text = #101010\n",
        );
        let (look, _) = resolve_look(&LookLayer::default(), preset.look(), PASSES, false);
        assert_eq!(look.light_surfaces, LightSurfaceSetting::Family(LightFamilyToken::Daylight));
        assert_eq!(look.light_text.map(HexColour::canonical_text).as_deref(), Some("#101010"));
    }

    #[test]
    fn a_preset_carrying_a_mode_does_not_move_it_and_config_ini_wins() {
        let preset = store_from_text(
            "[look]\npreset = preset.0a1b2c3d\n\n[preset.0a1b2c3d]\nmode = light\naccent = ion\n",
        );
        let chosen = &preset.look().user_presets[0];
        assert_eq!(chosen.look.colour_mode, None);
        let (look, _) = resolve_look(&LookLayer::default(), preset.look(), PASSES, false);
        assert_eq!((look.mode, look.ground), (ColourMode::Dark, GroundToken::Dark));
        let settings = store_from_text("[colors]\nmode = dark\n");
        let config = LookLayer {
            colour_mode: Some(ColourMode::Light),
            ..LookLayer::default()
        };
        let (look, _) = resolve_look(&config, settings.look(), PASSES, false);
        assert_eq!(look.mode, ColourMode::Light);
        let screens = [ScreenFacts {
            device_name: r"\\.\DISPLAY1",
            is_main: true,
            is_primary: true,
            bar: None,
        }];
        let config_file = ConfigFile { look: config, ..ConfigFile::default() };
        let resolved = resolve(settings.look(), &config_file, &screens, PASSES).settings;
        assert_eq!(resolved.look.ground, GroundToken::Light);
        assert!(resolved.is_locked(SettingKey::Mode));
        assert!(!resolved.is_locked(SettingKey::LightSurfaces));
    }
}
