//! The Settings window under the settings a test writes, its pictures in the
//! palettes the application would hand over.

// -- Crate Imports --
use super::super::test_model::{SCREEN, model_on_screens};
use super::super::{SettingsPainter, SettingsView};
use super::PresetLook;
use crate::config::{
    AccentSeed, BarStyle, ConfigFile, CuratedAccent, EffectiveLook, GroundToken, HexColour, LightFamilyToken, LightSurfaceSetting,
    ScreenFacts, SurfaceFamilyToken, SurfaceSetting, ThemeRules, preset_looks, reload_config_file, resolve, set_by_hand,
    store_from_text,
};
use crate::locale::Catalog;
use crate::platform::ImagePixels;
use crate::render::theme::{
    AccentChoice, AccentPreset, GlassMaterial, Ground, Palette, Rgb8, SurfaceChoice, SurfaceFamily, ThemeChoice, glass_bar,
    glass_palettes,
};
use crate::render::{LayerPainter, LogicalSize, RenderDevice};
use crate::ui::GlassLook;

fn rgb(colour: HexColour) -> Rgb8 {
    Rgb8::new(colour.red, colour.green, colour.blue)
}

fn accent_of(look: &EffectiveLook) -> AccentChoice {
    match look.accent {
        AccentSeed::Curated(accent) => AccentChoice::Preset(match accent {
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

/// The palette of `look` on `ground`.
fn palette_of(look: &EffectiveLook, ground: Ground) -> Palette {
    let surfaces = match (ground, look.surfaces, look.light_surfaces) {
        (Ground::Dark, SurfaceSetting::Custom(colour), _) | (Ground::Light, _, LightSurfaceSetting::Custom(colour)) => {
            SurfaceChoice::Seed(rgb(colour))
        }
        (Ground::Dark, SurfaceSetting::Family(family), _) => SurfaceChoice::Family(match family {
            SurfaceFamilyToken::Warm => SurfaceFamily::Warm,
            SurfaceFamilyToken::Graphite => SurfaceFamily::Graphite,
            SurfaceFamilyToken::Void => SurfaceFamily::Void,
        }),
        (Ground::Light, _, LightSurfaceSetting::Family(family)) => SurfaceChoice::Family(match family {
            LightFamilyToken::Parchment => SurfaceFamily::Parchment,
            LightFamilyToken::Fog => SurfaceFamily::Fog,
            LightFamilyToken::Daylight => SurfaceFamily::Daylight,
        }),
    };
    Palette::resolve(&ThemeChoice { accent: accent_of(look), ground, surfaces, text: None }).0
}

/// The window over `settings` and `config`, and the palette it is drawn in.
pub(super) fn view_in(settings: &str, config: &str, catalog: &'static Catalog) -> (SettingsView, Palette) {
    let store = store_from_text(settings);
    let config: ConfigFile = reload_config_file(Some(config.as_bytes())).expect("the file reads");
    let mut model = model_on_screens(&config, 1);
    let facts = [ScreenFacts { device_name: SCREEN, is_main: true, is_primary: true, bar: None }];
    model.settings = resolve(store.look(), &config, &facts, ThemeRules::UNCHECKED).settings;
    model.screens[0].bar = model.settings.screen_bars[0];
    let look = &model.settings.look;
    let ground = if look.ground == GroundToken::Light { Ground::Light } else { Ground::Dark };
    model.user_presets = store.look().user_presets.clone();
    model.preset_looks = preset_looks(&config.look, store.look(), ThemeRules::UNCHECKED, false)
        .into_iter()
        .map(|look| {
            let (palette, bar) = match look.glass.is_on() {
                true => {
                    let glass = glass_palettes(GlassMaterial::Smoked, ground, accent_of(&look));
                    (glass.panel, glass.bar)
                }
                false => (palette_of(&look, ground), palette_of(&look, ground)),
            };
            PresetLook { palette, bar, look }
        })
        .collect();
    model.set_by_hand = set_by_hand(&config.look, store.look(), look);
    (model.colours.dark, model.colours.light) = (palette_of(look, Ground::Dark), palette_of(look, Ground::Light));
    let mut palette = palette_of(look, ground);
    if look.glass.is_on() {
        let materials = [GlassMaterial::Frosted, GlassMaterial::Smoked, GlassMaterial::Lens(rgb(look.glass.lens_colour))];
        let samples = materials.map(|material| glass_bar(material, ground, accent_of(look)));
        let [dark, light] = [Ground::Dark, Ground::Light].map(|ground| glass_palettes(materials[1], ground, accent_of(look)));
        let grounds = [dark.panel, light.panel];
        palette = grounds[usize::from(ground == Ground::Light)];
        model.colours.glass = Some(GlassLook { material: materials[1], live: ground, grounds, bars: [dark.bar, light.bar], samples });
    }
    let style = if look.glass.is_on() { BarStyle::Premium } else { look.start_style };
    (SettingsView::new(model, style, catalog), palette)
}

pub(super) fn view(settings: &str, config: &str) -> SettingsView {
    view_in(settings, config, Catalog::english()).0
}

/// Draw `view` once at `size` and `percent`.
pub(super) fn frame(device: &RenderDevice, view: &mut SettingsView, (size, percent): (LogicalSize, u32), palette: &Palette) -> ImagePixels {
    view.set_size(size);
    let pixels = (size.width as u32 * percent / 100, size.height as u32 * percent / 100);
    let painted = device.draw_pixels_at(pixels, 96 * percent / 100, |context| SettingsPainter { view, palette }.paint_base(context));
    painted.expect("drawn")
}
