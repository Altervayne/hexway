//! The `[start]` keys of the look layer: the Start hotkey, and whether drags
//! outside edit mode do nothing. Both files read them through here.

// -- Crate Imports --
use super::look_keys::{KEY_HOTKEY, KEY_LOCK_LAYOUT, LayerSource, LookLayer};
use crate::config::diagnostic::Diagnostic;
use crate::config::ini::IniSection;
use crate::config::start::HotkeySetting;
use crate::config::values::{parse_bool, read_value, report_unknown_keys};

const START_KEYS: &[&str] = &[KEY_HOTKEY, KEY_LOCK_LAYOUT];

/// Read the `[start]` section into a layer, reporting unknown keys and invalid
/// values.
pub(in crate::config) fn read_start_section(
    section: &IniSection,
    source: LayerSource,
    layer: &mut LookLayer,
    diagnostics: &mut Vec<Diagnostic>,
) {
    report_unknown_keys(section, START_KEYS, diagnostics);
    let fallback = match source {
        LayerSource::ConfigFile => "settings.ini or ctrl+shift+space",
        LayerSource::SettingsFile => "ctrl+shift+space",
    };
    layer.start_hotkey = read_value(
        section,
        KEY_HOTKEY,
        HotkeySetting::parse,
        fallback,
        diagnostics,
    )
    .map(|(hotkey, _)| hotkey);
    let fallback = match source {
        LayerSource::ConfigFile => "settings.ini or off",
        LayerSource::SettingsFile => "off",
    };
    layer.start_lock_layout =
        read_value(section, KEY_LOCK_LAYOUT, parse_bool, fallback, diagnostics)
            .map(|(locked, _)| locked);
}
