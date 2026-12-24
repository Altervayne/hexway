//! The glass in a setup file: it leaves with the look, a preset's own too, and
//! comes back with it.

use super::ImportMode;
use super::bundle_hostile_tests::{applied, import_with};
use super::{BundlePart, export_bundle};
use crate::config::{LookStyle, MaterialToken, SettingKey, store_from_text};

const GLASS: &str = "style = glass\nmaterial = lens\nlens_colour = #1546FF\n";

#[test]
fn the_glass_travels_with_the_look() {
    let theirs = store_from_text(&format!("[look]\n{GLASS}"));
    let text = export_bundle(&theirs, &[BundlePart::Look], &[], None, "2026-01-01").text;
    let mine = store_from_text("[look]\nmaterial = frosted\n");
    let after = applied(&mine, &import_with(&mine, &text, &[], ImportMode::AddPages));
    let kept = [SettingKey::Style, SettingKey::Material, SettingKey::LensColour].map(|key| after.setting_text(key));
    assert_eq!(kept.map(Option::unwrap_or_default), ["glass", "lens", "#1546FF"], "{text}");
    let other = export_bundle(&theirs, &[BundlePart::Bar], &[], None, "2026-01-01").text;
    assert!(!other.contains("style = glass"), "{other}");
}

#[test]
fn a_preset_of_glass_travels_whole() {
    let theirs = store_from_text(&format!("[look]\npreset = preset.0a1b2c3d\n\n[preset.0a1b2c3d]\nname = Cobalt\n{GLASS}"));
    let text = export_bundle(&theirs, &[BundlePart::Look], &[], None, "2026-01-01").text;
    let mine = store_from_text("");
    let after = applied(&mine, &import_with(&mine, &text, &[], ImportMode::AddPages));
    let glass = after.look().user_presets.first().expect("the preset").look.glass;
    assert_eq!((glass.style, glass.material), (Some(LookStyle::Glass), Some(MaterialToken::Lens)));
    assert_eq!(glass.lens_colour.map(|colour| colour.canonical_text()).as_deref(), Some("#1546FF"));
}
