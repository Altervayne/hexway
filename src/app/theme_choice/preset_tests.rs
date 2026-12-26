//! The built-in presets as they are drawn: each in its own surfaces on either
//! ground, the text reading on every one, and what a person already had when
//! a preset gained surfaces and a form of its own.

// -- Crate Imports --
use super::{THEME_RULES, palette_for_ground};
use crate::config::{
    BarForm, ConfigFile, EffectiveLook, LookPreset, Resolved, SettingKey, reload_config_file, resolve, store_from_text,
};
use crate::render::Color;
use crate::render::theme::{Ground, Palette, Rgb8, contrast_ratio};

fn resolved(settings: &str, config: &str) -> Resolved {
    let config: ConfigFile = reload_config_file(Some(config.as_bytes())).expect("the file reads");
    resolve(store_from_text(settings).look(), &config, &[], THEME_RULES)
}

fn look_of(settings: &str) -> EffectiveLook {
    resolved(settings, "").settings.look
}

fn ratio(ink: Color, surface: Color) -> f32 {
    contrast_ratio(Rgb8::from_color(ink), Rgb8::from_color(surface))
}

fn over(wash: Color, surface: Color) -> Color {
    let mix = |under: f32, over: f32| under + (over - under) * wash.alpha;
    Rgb8::from_color(Color {
        red: mix(surface.red, wash.red),
        green: mix(surface.green, wash.green),
        blue: mix(surface.blue, wash.blue),
        alpha: 1.0,
    })
    .to_color()
}

/// Every surface a text lies on.
fn surfaces(palette: &Palette) -> [Color; 7] {
    [
        palette.surface_base,
        palette.surface_raised,
        palette.surface_control,
        palette.surface_pressed,
        palette.plate_rest,
        palette.plate_hover,
        palette.plate_pressed,
    ]
}

#[test]
fn every_text_of_every_preset_reads_on_every_surface_in_both_modes() {
    for preset in LookPreset::ALL.into_iter().chain([LookPreset::Dock]) {
        let resolved = resolved(&format!("[look]\npreset = {}\n", preset.token()), "");
        let look = resolved.settings.look;
        assert!(resolved.colour_reports.is_empty(), "{preset:?}: {:?}", resolved.colour_reports);
        assert_eq!((look.accent_refused, look.surfaces_used, look.light_surfaces_used), (None, None, None), "{preset:?}");
        for ground in Ground::ALL {
            let palette = palette_for_ground(&look, ground);
            for surface in surfaces(&palette) {
                for (ink, least) in [(palette.text_primary, 9.0), (palette.text_secondary, 5.1), (palette.text_tertiary, 4.5)] {
                    let read = ratio(ink, surface);
                    assert!(read >= least, "{preset:?} {ground:?}: {read:.2} under {least}");
                }
            }
            assert!(ratio(palette.text_secondary, palette.surface_raised) >= 7.0, "{preset:?} {ground:?}");
            assert!(ratio(palette.accent, palette.surface_raised) >= 4.5, "{preset:?} {ground:?}");
            assert!(ratio(palette.on_accent, palette.accent) >= 4.5, "{preset:?} {ground:?}");
            assert!(ratio(palette.status_critical, palette.surface_raised) >= 4.5, "{preset:?} {ground:?}");
            let selected = over(palette.accent_wash_strong, palette.surface_raised);
            assert!(ratio(palette.text_secondary, selected) >= 4.5, "{preset:?} {ground:?}: a selected row's second text");
        }
    }
}

#[test]
fn every_written_ink_reads_in_every_preset_in_both_modes() {
    for preset in LookPreset::ALL.into_iter().chain([LookPreset::Dock]) {
        let look = look_of(&format!("[look]\npreset = {}\n", preset.token()));
        for ground in Ground::ALL {
            let palette = palette_for_ground(&look, ground);
            let least = |ink: Color, grounds: [Color; 3]| grounds.map(|surface| ratio(ink, surface));
            let buttons = [palette.surface_control, palette.plate_hover, palette.surface_pressed];
            let bar = [palette.surface_raised, palette.raised_top, palette.raised_bottom];
            let washed = bar.map(|surface| over(palette.accent_wash, surface));
            for (what, ink, grounds) in [
                ("an alert", palette.written.critical, buttons),
                ("a pause", palette.written.recording_paused, bar),
                ("the accent on its wash", palette.written.accent, washed),
                ("words on an alert", palette.written.on_critical, [palette.status_critical; 3]),
            ] {
                let read = least(ink, grounds);
                assert!(read.iter().all(|read| *read >= 4.5), "{preset:?} {ground:?}: {what} {read:.2?}");
            }
            let [role, written] = [palette.accent, palette.written.accent].map(|ink| Rgb8::from_color(ink).to_hsl().hue);
            assert!((role - written).abs() < 2.0, "{preset:?} {ground:?}: the accent keeps its hue, {role:.1} to {written:.1}");
        }
    }
}

#[test]
fn a_preset_alone_leaves_none_of_its_keys_away_from_their_default() {
    for preset in LookPreset::ALL.into_iter().chain([LookPreset::Dock]).skip(1) {
        let settings = resolved(&format!("[look]\npreset = {}\n", preset.token()), "").settings;
        assert_eq!(settings.away_from_default(), [SettingKey::Preset], "{preset:?}");
    }
}

#[test]
fn the_presets_are_told_apart_by_their_surfaces() {
    let base = |preset: LookPreset, ground| {
        let palette = palette_for_ground(&look_of(&format!("[look]\npreset = {}\n", preset.token())), ground);
        let Rgb8 { red, green, blue } = Rgb8::from_color(palette.surface_base);
        format!("#{red:02X}{green:02X}{blue:02X}")
    };
    let all = |ground| LookPreset::ALL.map(|preset| base(preset, ground));
    assert_eq!(all(Ground::Light), ["#EFEBE5", "#DCE6F5", "#E3EAD7", "#EBE2F3", "#D9EFEE", "#F4F4F4"]);
    assert_eq!(all(Ground::Dark), ["#15120E", "#0D131E", "#14170F", "#000000", "#101216", "#000000"]);
}

#[test]
fn hangar_turns_the_dock_on_when_it_is_chosen_and_never_for_who_had_it() {
    let form = |settings: &str, config: &str| resolved(settings, config).settings.look.form;
    assert_eq!(form("[look]\npreset = hangar\n", ""), BarForm::Dock);
    assert_eq!(form("[look]\npreset = hangar\nform = islands\n", ""), BarForm::Islands, "set by hand");
    assert_eq!(form("[look]\npreset = dock\n", ""), BarForm::Docked, "chosen before");
    assert_eq!(form("", "[look]\npreset = dock\n"), BarForm::Docked, "and in config.ini");
    let (before, now) = (look_of("[look]\npreset = dock\n"), look_of("[look]\npreset = hangar\n"));
    assert_eq!(EffectiveLook { preset: before.preset, form: before.form, ..now }, before, "but for the form they are one");
    assert_eq!(before.preset.offered(), now.preset);
}

#[test]
fn a_saved_preset_without_colours_keeps_those_its_base_had() {
    let saved = |base: &str| look_of(&format!("[look]\npreset = preset.0a1b2c3d\n[preset.0a1b2c3d]\nbase = {base}\n"));
    for (base, dark) in [("bridge", "#15120E"), ("dock", "#15120E"), ("night_shift", "#000000"), ("deep_space", "#101216")] {
        let look = saved(base);
        let base_of = |ground| Rgb8::from_color(palette_for_ground(&look, ground).surface_base);
        let Rgb8 { red, green, blue } = base_of(Ground::Dark);
        assert_eq!(format!("#{red:02X}{green:02X}{blue:02X}"), dark, "{base}");
        assert_eq!(base_of(Ground::Light), Rgb8::new(0xEF, 0xEB, 0xE5), "{base}");
    }
    assert_eq!(saved("dock").form, BarForm::Docked);
}

/// The two lines of each light preset that has colours of its own: softened,
/// and as far from the surfaces as the vivid ones they stand in for. Corridor
/// and Mono keep theirs.
#[test]
fn a_light_preset_s_lines_are_soft_and_keep_their_contrast() {
    let text = |color: Color| Rgb8::from_color(color).hex_text();
    let lines = [
        ("corridor", ["#D3CABD", "#A89C8C"], [Rgb8::new(0xD3, 0xCA, 0xBD), Rgb8::new(0xA8, 0x9C, 0x8C)]),
        ("bridge", ["#B9C0CC", "#828DA6"], [Rgb8::new(0xA8, 0xC1, 0xE6), Rgb8::new(0x61, 0x8E, 0xD2)]),
        ("hangar", ["#CBCFC4", "#A6AE9C"], [Rgb8::new(0xC5, 0xD3, 0xAC), Rgb8::new(0x9A, 0xB4, 0x6F)]),
        ("night_shift", ["#C1B9C8", "#8D7F9C"], [Rgb8::new(0xCB, 0xB3, 0xE0), Rgb8::new(0x9E, 0x72, 0xC5)]),
        ("deep_space", ["#C7D5D4", "#A1B6B5"], [Rgb8::new(0xAA, 0xDB, 0xD9), Rgb8::new(0x6A, 0xC0, 0xBC)]),
        ("mono", ["#D3D3D3", "#A5A5A5"], [Rgb8::new(0xD3, 0xD3, 0xD3), Rgb8::new(0xA5, 0xA5, 0xA5)]),
    ];
    for (preset, softened, vivid) in lines {
        let palette = palette_for_ground(&look_of(&format!("[look]\npreset = {preset}\n")), Ground::Light);
        let drawn = [palette.stroke_subtle, palette.stroke_strong];
        assert_eq!(drawn.map(text), softened, "{preset}");
        for (drawn, vivid) in drawn.into_iter().zip(vivid) {
            for surface in [palette.surface_base, palette.surface_raised, palette.surface_control] {
                let apart = ratio(drawn, surface) - ratio(vivid.to_color(), surface);
                assert!(apart.abs() < 0.03, "{preset}: {apart}");
            }
        }
    }
}

/// The lines that say something: the focus ring and a chosen card's in the
/// accent, a focused card's in the text's ink, the edge of a field being
/// typed in, and a refused one's.
#[test]
fn the_lines_that_carry_meaning_reach_three_to_one_in_every_preset_and_mode() {
    for preset in LookPreset::ALL.into_iter().chain([LookPreset::Dock]) {
        let look = look_of(&format!("[look]\npreset = {}\n", preset.token()));
        for ground in Ground::ALL {
            let palette = palette_for_ground(&look, ground);
            for surface in [palette.surface_base, palette.surface_raised, palette.surface_control] {
                for line in [palette.accent, palette.text_primary, palette.status_critical] {
                    let read = ratio(line, surface);
                    assert!(read >= 3.0, "{preset:?} {ground:?}: {read:.2}");
                }
            }
        }
    }
}
