//! The surfaces row under each preset: one entry is ringed on either ground,
//! the preset's own colour stands under its name, and choosing it gives the
//! ground back to the preset.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::surface_row::{entry_ground, surfaces_chosen};
use crate::config::{
    BarStyle, ConfigFile, Edit, HexColour, LightSurfaceSetting, LookPreset, SettingKey, SurfaceSetting, ThemeRules, resolve,
    store_from_text,
};
use crate::locale::Catalog;
use crate::render::theme::{Ground, Palette};
use crate::render::{LayerPainter, RenderDevice};
use crate::ui::settings::outcome::SettingsAction;
use crate::ui::settings::rows::RowId;
use crate::ui::settings::target::Target;
use crate::ui::settings::test_model::model;
use crate::ui::settings::{SettingsPainter, SettingsView};

/// The window over `settings`, its other ground previewed where `light`.
fn view(settings: &str, light: bool) -> SettingsView {
    let store = store_from_text(settings);
    let mut model = model();
    model.settings = resolve(store.look(), &ConfigFile::default(), &[], ThemeRules::UNCHECKED).settings;
    model.user_presets = store.look().user_presets.clone();
    model.colours.previewing = light.then_some(Ground::Light);
    SettingsView::new(model, BarStyle::Premium, Catalog::english())
}

fn choose(view: &mut SettingsView, index: usize) -> Option<(Vec<Edit>, String)> {
    match view.activate(Target::Segment(RowId::Surfaces, index), Instant::now()).action {
        SettingsAction::Commit { edits, label, .. } => Some((edits, label.render(Catalog::english()))),
        _ => None,
    }
}

#[test]
fn every_preset_has_one_entry_ringed_on_either_ground() {
    let saved = "[preset.0a1b2c3d]\nname = Mine\nbase = bridge\nsurfaces = #102030\nlight_surfaces = #E0F0E0\n[preset.1a1b2c3d]\nbase = mono\n";
    let tokens = LookPreset::ALL.iter().map(|preset| preset.token().to_owned());
    for token in tokens.chain(["dock", "preset.0a1b2c3d", "preset.1a1b2c3d"].map(str::to_owned)) {
        for light in [false, true] {
            let view = view(&format!("[look]\npreset = {token}\n{saved}"), light);
            let chosen = surfaces_chosen(&view.model).unwrap_or_else(|| panic!("{token}, light: {light}"));
            assert_eq!(entry_ground(&view.model, chosen) == Ground::Light, light, "{token}");
        }
    }
    let chosen = |settings: &str, light| surfaces_chosen(&view(settings, light).model);
    assert_eq!((chosen("", false), chosen("", true)), (Some(0), Some(3)), "Warm and Parchment");
    assert_eq!((chosen("[look]\npreset = bridge\n", false), chosen("[look]\npreset = bridge\n", true)), (Some(3), Some(7)));
    assert_eq!((chosen("[look]\npreset = mono\n", false), chosen("[look]\npreset = mono\n", true)), (Some(2), Some(6)), "Void is a family");
    assert_eq!(chosen("[look]\npreset = bridge\n[colors]\nsurfaces = #102030\n", false), None, "a colour of the person's own");
}

#[test]
fn choosing_the_preset_s_entry_takes_out_what_was_set_over_it() {
    let bridge = LookPreset::Bridge.row();
    let mut own = view("[look]\npreset = bridge\n[colors]\nsurfaces = graphite\nlight_surfaces = #F0E0E0\n", false);
    assert_eq!(surfaces_chosen(&own.model), Some(1));
    assert_eq!(choose(&mut own, 3), Some((vec![Edit::Unset(SettingKey::Surfaces)], "Surfaces to Bridge".to_owned())));
    assert_eq!(own.model.colours.previewing, None);
    assert_eq!(choose(&mut own, 7), Some((vec![Edit::Unset(SettingKey::LightSurfaces)], "Surfaces to Bridge".to_owned())));
    assert_eq!(own.model.colours.previewing, Some(Ground::Light), "its ground is previewed");
    let mut plain = view("[look]\npreset = bridge\n", false);
    assert_eq!(plain.model.settings.look.surfaces, bridge.surfaces);
    assert_eq!((choose(&mut plain, 3), choose(&mut plain, 7)), (None, None), "drawn on already");
    let mut mine = view("[look]\npreset = preset.0a1b2c3d\n[colors]\nsurfaces = warm\n[preset.0a1b2c3d]\nname = Mine\nsurfaces = #102030\n", false);
    assert_eq!(choose(&mut mine, 3), Some((vec![Edit::Unset(SettingKey::Surfaces)], "Surfaces to Mine".to_owned())));
}

#[test]
fn a_saved_preset_s_own_surfaces_are_read_from_its_record_and_from_what_it_starts_from() {
    let of = |settings: &str| {
        let view = view(settings, false);
        view.model.settings.look.preset_surfaces(&view.model.user_presets)
    };
    let colour = |red, green, blue| HexColour { red, green, blue };
    let hand_set = "[colors]\nsurfaces = warm\nlight_surfaces = fog\n";
    let row = LookPreset::DeepSpace.row();
    assert_eq!(of(&format!("[look]\npreset = deep_space\n{hand_set}")), (row.surfaces, row.light_surfaces));
    let saved = "[preset.0a1b2c3d]\nbase = deep_space\nsurfaces = #102030\n";
    let mine = of(&format!("[look]\npreset = preset.0a1b2c3d\n{hand_set}{saved}"));
    assert_eq!(mine, (SurfaceSetting::Custom(colour(0x10, 0x20, 0x30)), LightSurfaceSetting::PARCHMENT));
}

#[test]
fn every_entry_is_drawn_and_answers_under_its_preset_s_name_however_long() {
    let device = RenderDevice::new().expect("a render device");
    let long = "[preset.0a1b2c3d]\nname = A very long name for a preset of mine\nbase = bridge\nsurfaces = #102030\n";
    for (settings, count) in [("", 6), ("[look]\npreset = bridge\n", 8), ("[look]\npreset = mono\n", 7), ("[look]\npreset = preset.0a1b2c3d\n", 7)] {
        let mut view = view(&format!("{settings}{long}"), false);
        view.pending_row = Some(RowId::Surfaces);
        for _ in 0..2 {
            let painted = device.draw_pixels_at((960, 680), 96, |context| SettingsPainter { view: &mut view, palette: &Palette::CORRIDOR }.paint_base(context));
            painted.expect("drawn");
        }
        let cells: Vec<_> = view.hits.iter().filter(|(_, target)| matches!(target, Target::Segment(RowId::Surfaces, _))).map(|(cell, _)| *cell).collect();
        assert_eq!(cells.len(), count, "{settings}");
        assert!(cells.windows(2).all(|pair| pair[1].left >= pair[0].right || pair[1].top >= pair[0].bottom), "{settings}: apart");
        assert!(cells.iter().all(|cell| cell.width() <= 104.0), "{settings}");
        let light = &cells[(0..count).find(|at| entry_ground(&view.model, *at) == Ground::Light).expect("a light half")..];
        assert!(light.iter().all(|cell| cell.top == light[0].top), "{settings}: no entry alone on a line");
    }
}
