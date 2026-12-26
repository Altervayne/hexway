//! What a look of glass is drawn with, and that every other look is drawn as
//! if there were no glass at all.

// -- Crate Imports --
use super::{THEME_RULES, colours_model, drawn_palettes, instrument_palette, palette_for, preset_samples, theme_choice};
use crate::config::{AccentRefusal, AccentSeed, ConfigFile, EffectiveLook, Resolved, resolve, store_from_text};
use crate::render::Color;
use crate::render::theme::{Palette, Rgb8, contrast_ratio};
use crate::ui::SeedDraft;

fn resolved_of(text: &str) -> Resolved {
    resolve(store_from_text(text).look(), &ConfigFile::default(), &[], THEME_RULES)
}

fn look_of(text: &str) -> EffectiveLook {
    resolved_of(text).settings.look
}

const PRESETS: [&str; 7] = ["corridor", "bridge", "dock", "hangar", "night_shift", "deep_space", "mono"];
const COLOURS: [&str; 5] = [
    "",
    "mode = light",
    "accent = nebula\nsurfaces = graphite\ntext = #E0E4E8",
    "mode = light\naccent = #3CC4D8\nlight_surfaces = fog\nlight_text = #101010",
    "accent = #202020\nsurfaces = #241E17",
];
const MATERIALS: [&str; 5] = [
    "material = frosted",
    "material = smoked",
    "material = lens",
    "material = lens\nlens_colour = #1546FF",
    "material = lens\nlens_colour = #808080",
];

/// A standard look draws the palette its colours resolve to on every surface,
/// the bars among them, whatever is written about glass.
#[test]
fn a_look_without_glass_is_drawn_as_before() {
    for preset in PRESETS {
        for styles in ["", "bar_style = console\nstart_style = premium\n", "bar_style = premium\nstart_style = console\n"] {
            for colours in COLOURS {
                let look = look_of(&format!("[look]\npreset = {preset}\n{styles}[colors]\n{colours}\n"));
                let palettes = drawn_palettes(&look, None);
                let resolved = Palette::resolve(&theme_choice(&look)).0;
                assert_eq!((palettes.main, palettes.bar), (resolved, resolved), "{preset}, {styles}, {colours}");
                for material in MATERIALS {
                    let waiting = look_of(&format!("[look]\npreset = {preset}\n{styles}style = standard\n{material}\n[colors]\n{colours}\n"));
                    assert_eq!((waiting.bar_style, waiting.start_style), (look.bar_style, look.start_style));
                    let palettes = drawn_palettes(&waiting, None);
                    assert_eq!((palettes.main, palettes.bar), (resolved, resolved), "{preset}, {material}, {colours}");
                    assert_eq!(instrument_palette(&waiting), instrument_palette(&look));
                }
            }
        }
    }
}

#[test]
fn a_look_of_glass_reads_in_every_material_whatever_the_colours_say() {
    let ratio = |ink: Color, ground: Color| contrast_ratio(Rgb8::from_color(ink), Rgb8::from_color(ground));
    for preset in PRESETS {
        for material in MATERIALS {
            for colours in COLOURS {
                let name = format!("{preset}, {material}, {colours}");
                let look = look_of(&format!("[look]\npreset = {preset}\nstyle = glass\n{material}\n[colors]\n{colours}\n"));
                let palettes = drawn_palettes(&look, None);
                assert_eq!(palettes.main, palette_for(&look));
                assert_eq!(palettes.main.is_light(), colours.contains("mode = light"), "{name}");
                for palette in [palettes.main, palettes.bar] {
                    let opaque = [palette.surface_base, palette.surface_raised, palette.surface_control];
                    assert!(opaque.iter().all(|surface| surface.alpha == 1.0), "{name}: nothing shows through");
                    for surface in opaque {
                        assert!(ratio(palette.text_primary, surface) >= 4.5, "{name}: text");
                        assert!(ratio(palette.text_secondary, surface) >= 4.5, "{name}: second text");
                    }
                    assert!(ratio(palette.accent, palette.surface_raised) >= 4.5, "{name}: accent");
                }
            }
        }
    }
}

#[test]
fn an_accent_tried_out_shows_on_glass_and_leaves_with_the_draft() {
    let look = look_of("[look]\nstyle = glass\nmaterial = frosted\n");
    let ion = Rgb8::new(0x3C, 0xC4, 0xD8);
    let tried = drawn_palettes(&look, Some(SeedDraft::Accent(ion)));
    assert_eq!((tried.main.accent, tried.bar.accent), (ion.to_color(), ion.to_color()));
    let surfaces = drawn_palettes(&look, Some(SeedDraft::Surfaces(Rgb8::new(0x20, 0x10, 0x10))));
    assert_eq!(surfaces.main, palette_for(&look), "glass keeps its own surfaces");
    assert_eq!(drawn_palettes(&look, None).main, palette_for(&look));
}

#[test]
fn a_lens_colour_no_text_reads_on_names_the_one_drawn_and_only_while_it_shows() {
    let grey = resolved_of("[look]\nstyle = glass\nmaterial = lens\nlens_colour = #808080\n");
    let glass = grey.settings.look.glass;
    assert_eq!(glass.lens_colour.canonical_text(), "#808080", "kept as written");
    let used = glass.lens_colour_used.expect("another shade").canonical_text();
    assert_eq!(drawn_palettes(&grey.settings.look, None).bar.surface_base, Rgb8::new(0x92, 0x92, 0x92).to_color());
    assert_eq!(used, "#929292");
    assert_eq!(grey.colour_reports.len(), 1, "{:?}", grey.colour_reports);
    assert!(grey.colour_reports[0].contains("line 4") && grey.colour_reports[0].ends_with("drawn as #929292"), "{:?}", grey.colour_reports);
    for quiet in ["style = glass\nmaterial = lens\n", "style = glass\nlens_colour = #808080\n", "material = lens\nlens_colour = #808080\n"] {
        assert!(resolved_of(&format!("[look]\n{quiet}")).colour_reports.is_empty(), "{quiet}");
    }
}

#[test]
fn the_accent_is_judged_on_the_glass_drawn_and_named_only_where_it_shows() {
    let refused = |text: &str| {
        let resolved = resolved_of(text);
        let look = resolved.settings.look;
        (look.accent, look.accent_refused.map(|refused| refused.reason), resolved.colour_reports.iter().filter(|line| line.contains("accent '")).count())
    };
    let faint = AccentSeed::Custom { red: 0x20, green: 0x20, blue: 0x20 };
    let alert = AccentSeed::Custom { red: 0xE0, green: 0x40, blue: 0x30 };
    assert_eq!(refused("[colors]\naccent = #202020\n").1, Some(AccentRefusal::TooFaint));
    for material in MATERIALS {
        let glass = |colours: &str| refused(&format!("[look]\nstyle = glass\n{material}\n[colors]\n{colours}\n"));
        assert_eq!(glass("accent = #202020"), (faint, None, 0), "{material}: drawn in a shade that reads");
        let clash = glass("accent = #E04030");
        if material.contains("lens") {
            assert_eq!(clash, (alert, None, 0), "{material}: in the logo alone");
        } else {
            assert_eq!((clash.1, clash.2), (Some(AccentRefusal::TooCloseToAlert), 1), "{material}");
        }
        for accent in ["corridor", "signal", "ion", "verdant", "nebula", "mono"] {
            for mode in ["dark", "light"] {
                assert_eq!(glass(&format!("mode = {mode}\naccent = {accent}")).1, None, "{material}, {mode}, {accent}");
            }
        }
    }
}

#[test]
fn surfaces_and_text_that_wait_under_glass_are_not_reported() {
    let colours = "[colors]\nsurfaces = #FFFFFF\ntext = #000000\nlight_surfaces = #404040\nlight_text = #FFFFFF\n";
    assert_eq!(resolved_of(colours).colour_reports.len(), 4);
    let waiting = resolved_of(&format!("[look]\nstyle = glass\n{colours}"));
    assert_eq!(waiting.colour_reports, Vec::<String>::new());
}

#[test]
fn a_sample_of_the_bar_takes_the_bar_s_palette() {
    for material in MATERIALS {
        let look = look_of(&format!("[look]\nstyle = glass\n{material}\n"));
        assert_eq!(colours_model(&look, None).bar, drawn_palettes(&look, None).bar, "{material}");
    }
    let teal = Some(SeedDraft::Accent(Rgb8::new(0x3C, 0xC4, 0xD8)));
    let look = look_of("");
    assert_eq!(colours_model(&look, teal).bar, drawn_palettes(&look, teal).main, "without glass, the window's own");
}

/// What the cards show of glass is what the bars and the menus are drawn in,
/// the same surfaces under every preset.
#[test]
fn every_preset_under_glass_has_the_surfaces_of_the_material() {
    for material in MATERIALS {
        for (on, mode) in ["dark", "light"].into_iter().enumerate() {
            let text = format!("[look]\nstyle = glass\n{material}\n[colors]\nmode = {mode}\n");
            let drawn = drawn_palettes(&look_of(&text), None);
            let samples = preset_samples(&Default::default(), store_from_text(&text).look(), false);
            assert_eq!(samples.len(), 6);
            for sample in samples {
                let own = drawn_palettes(&sample.look, None);
                assert_eq!((sample.bar, sample.palette), (own.bar, own.main), "{material} {mode}");
                let surfaces = |palette: &Palette| [palette.surface_base, palette.surface_raised, palette.stroke_strong, palette.text_primary];
                assert_eq!(surfaces(&sample.bar), surfaces(&drawn.bar), "{material} {mode}");
                assert_eq!(surfaces(&sample.palette), surfaces(&drawn.main), "{material} {mode}");
            }
            let glass = colours_model(&look_of(&text), None).glass.expect("glass");
            assert_eq!((glass.bars[on], glass.grounds[on]), (drawn.bar, drawn.main), "{material} {mode}");
        }
    }
}

#[test]
fn the_capture_tools_take_the_material_on_its_dark_ground_whatever_the_mode() {
    for material in MATERIALS {
        let look = |mode: &str| look_of(&format!("[look]\nstyle = glass\n{material}\n[colors]\nmode = {mode}\n"));
        let tools = instrument_palette(&look("light"));
        assert_eq!(tools, instrument_palette(&look("dark")));
        assert_eq!(tools, palette_for(&look("dark")), "{material}");
        assert!(!tools.is_light());
        assert_ne!(tools, instrument_palette(&look_of("")), "{material}");
    }
}
