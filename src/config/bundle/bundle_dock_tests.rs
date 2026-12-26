//! The dock's own settings in a setup file: they leave with the look and come
//! back with it.

use super::ImportMode;
use super::bundle_hostile_tests::{applied, import_with};
use super::{BundlePart, export_bundle};
use crate::config::{SettingKey, store_from_text};

#[test]
fn the_dock_s_settings_travel_with_the_look() {
    let theirs = store_from_text("[dock]\nstart = corner\nmagnification = off\nroom = stays\nshelf = on\n");
    let text = export_bundle(&theirs, &[BundlePart::Look], &[], None, "2026-01-01").text;
    assert!(text.contains("start = corner") && text.contains("magnification = off") && text.contains("room = stays"), "{text}");
    let mine = store_from_text("");
    let after = applied(&mine, &import_with(&mine, &text, &[], ImportMode::AddPages));
    assert_eq!(after.setting_text(SettingKey::DockStart).as_deref(), Some("corner"));
    assert_eq!(after.setting_text(SettingKey::Magnification).as_deref(), Some("off"));
    assert_eq!(after.setting_text(SettingKey::DockRoom).as_deref(), Some("stays"));
    assert_eq!(after.setting_text(SettingKey::Shelf).as_deref(), Some("on"));
}
