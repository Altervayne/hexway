//! The dock's own settings in a setup file: they leave with the look and come
//! back with it, but for the shortcut of its step, which goes with the others.

use super::ImportMode;
use super::bundle_hostile_tests::{applied, import_with};
use super::{BundlePart, ChordHolder, HeldChord, export_bundle};
use crate::config::{HotkeyChord, SettingKey, store_from_text};

#[test]
fn the_dock_s_settings_travel_with_the_look() {
    let theirs = store_from_text("[dock]\nstart = corner\nmagnification = off\nroom = stays\nshelf = on\napp_menus = on\n");
    let text = export_bundle(&theirs, &[BundlePart::Look], &[], None, "2026-01-01").text;
    assert!(text.contains("start = corner") && text.contains("magnification = off") && text.contains("room = stays"), "{text}");
    let mine = store_from_text("");
    let after = applied(&mine, &import_with(&mine, &text, &[], ImportMode::AddPages));
    assert_eq!(after.setting_text(SettingKey::DockStart).as_deref(), Some("corner"));
    assert_eq!(after.setting_text(SettingKey::Magnification).as_deref(), Some("off"));
    assert_eq!(after.setting_text(SettingKey::DockRoom).as_deref(), Some("stays"));
    assert_eq!(after.setting_text(SettingKey::Shelf).as_deref(), Some("on"));
    assert_eq!(after.setting_text(SettingKey::AppMenus).as_deref(), Some("on"));
}

#[test]
fn the_step_s_shortcut_travels_with_the_keyboard_off_or_not() {
    let arrives = |chord: &str, held: &[HeldChord]| {
        let theirs = store_from_text(&format!("[dock]\nstep_hotkey = {chord}\nshelf = on\n"));
        let text = export_bundle(&theirs, &[BundlePart::Keyboard], &[], None, "2026-01-01").text;
        let mine = store_from_text("");
        let after = applied(&mine, &import_with(&mine, &text, held, ImportMode::AddPages));
        assert_eq!(after.setting_text(SettingKey::Shelf), None, "the shelf goes with the look");
        after.setting_text(SettingKey::StepHotkey)
    };
    assert_eq!(arrives("ctrl+shift+d", &[]).as_deref(), Some("ctrl+shift+d"));
    assert_eq!(arrives("off", &[]).as_deref(), Some("none"));
    let start = HeldChord { holder: ChordHolder::Start, chord: HotkeyChord::DEFAULT };
    assert_eq!(arrives("ctrl+shift+space", &[start]), None, "Start holds it");
}
