//! The Settings window under a look a test names, coloured as its glass is,
//! for the tests of the glass rows.

// -- Crate Imports --
use super::colours::{GlassLook, Seed};
use super::rows::RowId;
use super::test_model::model_with;
use super::{SettingsPainter, SettingsView};
use crate::config::{BarStyle, ConfigFile, HexColour, MaterialToken, reload_config_file, store_from_text};
use crate::locale::Catalog;
use crate::render::theme::{AccentChoice, GlassMaterial, Ground, Palette, Rgb8, glass_bar, glass_palettes};
use crate::render::{LayerPainter, LogicalSize, RenderDevice};

pub(super) const LENS: RowId = RowId::Seed(Seed::Lens);

pub(super) fn config(text: &str) -> ConfigFile {
    reload_config_file(Some(text.as_bytes())).expect("the file reads")
}

/// The window with `look` chosen by the person, nothing locked: its colours
/// are those of the material on `ground`.
pub(super) fn chosen_view(text: &str, ground: Ground) -> SettingsView {
    let mut model = model_with(&ConfigFile::default());
    let look = crate::config::resolve(store_from_text(text).look(), &ConfigFile::default(), &[], crate::config::ThemeRules::UNCHECKED).settings.look;
    let HexColour { red, green, blue } = look.glass.lens_colour;
    let accent = AccentChoice::Custom(Rgb8::new(0xF2, 0x8C, 0x28));
    let lens = GlassMaterial::Lens(Rgb8::new(red, green, blue));
    let materials = [GlassMaterial::Frosted, GlassMaterial::Smoked, lens];
    model.colours.glass = look.glass.is_on().then(|| {
        let material = materials[MATERIALS.iter().position(|token| *token == look.glass.material).expect("a material")];
        let [dark, light] = [Ground::Dark, Ground::Light].map(|ground| glass_palettes(material, ground, accent));
        let samples = materials.map(|material| glass_bar(material, ground, accent));
        GlassLook { material, live: ground, grounds: [dark.panel, light.panel], bars: [dark.bar, light.bar], samples }
    });
    if ground == Ground::Light {
        model.settings.look.ground = crate::config::GroundToken::Light;
    }
    let ground = model.settings.look.ground;
    model.settings.look = crate::config::EffectiveLook { ground, ..look };
    model.user_presets = store_from_text(text).look().user_presets.clone();
    SettingsView::new(model, BarStyle::Premium, Catalog::english())
}

const MATERIALS: [MaterialToken; 3] = [MaterialToken::Frosted, MaterialToken::Smoked, MaterialToken::Lens];

pub(super) fn view(text: &str) -> SettingsView {
    chosen_view(text, Ground::Dark)
}

/// Draw `view` twice at `size` and `percent`, as its layout settles.
pub(super) fn drawn(device: &RenderDevice, view: &mut SettingsView, (size, percent): (LogicalSize, u32), palette: &Palette) -> crate::platform::ImagePixels {
    view.set_size(size);
    let pixels = (size.width as u32 * percent / 100, size.height as u32 * percent / 100);
    let mut frame = || {
        let painted = device.draw_pixels_at(pixels, 96 * percent / 100, |context| SettingsPainter { view, palette }.paint_base(context));
        painted.expect("drawn")
    };
    frame();
    frame()
}
