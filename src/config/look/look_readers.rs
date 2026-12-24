//! The one reader both files go through for the `[look]` and `[colors]`
//! sections, and the keys a preset record shares with them. A value that
//! does not parse is reported and left unset, so the next layer applies.

// -- Crate Imports --
use super::accent::AccentSeed;
use super::colors::read_colour_seeds;
use super::details::Details;
use super::glass_keys::read_glass_keys;
use super::light_colors::{ColourMode, KEY_MODE};
use super::look_keys::{
    AccentSetting, COLORS_KEYS, KEY_ACCENT, KEY_BAR_STYLE, KEY_DETAILS, KEY_FORM, KEY_MOTION,
    KEY_PRESET, KEY_SHOW_DESKTOP_BUTTON, KEY_START_STYLE, KEY_THICKNESS, KEY_WIDTH, LOOK_KEYS, LayerSource,
    LookLayer,
};
use super::start_button::read_start_button_keys;
use super::user_preset::chosen_user_preset;
use super::vocabulary::{BarForm, BarStyle, BarWidth, LookPreset, MotionSetting};
use crate::config::diagnostic::{Diagnostic, DiagnosticKind};
use crate::config::ini::IniSection;
use crate::config::resolve::{MAXIMUM_THICKNESS_LOGICAL_PIXELS, MINIMUM_THICKNESS_LOGICAL_PIXELS};
use crate::config::values::{clamp_reported, parse_bool, parse_thickness, read_value, report_unknown_keys};

// ##########
// # Reader #
// ##########

/// Read the `[look]` section into a layer, reporting unknown keys and invalid
/// values.
pub(in crate::config) fn read_look_section(
    section: &IniSection,
    source: LayerSource,
    layer: &mut LookLayer,
    diagnostics: &mut Vec<Diagnostic>,
) {
    report_unknown_keys(section, LOOK_KEYS, diagnostics);
    let preset = read_value(
        section,
        KEY_PRESET,
        parse_preset_choice,
        source.preset_fallback(),
        diagnostics,
    )
    .map(|(preset, _)| preset);
    (layer.preset, layer.user_preset) = match preset {
        Some(PresetChoice::BuiltIn(preset)) => (Some(preset), None),
        Some(PresetChoice::User(id)) => (None, Some(id)),
        None => (None, None),
    };
    read_look_keys(section, source.look_fallback(), layer, diagnostics);
    layer.motion = read_value(
        section,
        KEY_MOTION,
        MotionSetting::parse,
        match source {
            LayerSource::ConfigFile => "settings.ini or follow_windows",
            LayerSource::SettingsFile => "follow_windows",
        },
        diagnostics,
    )
    .map(|(motion, _)| motion);
    let fallback = match source {
        LayerSource::ConfigFile => "settings.ini or true",
        LayerSource::SettingsFile => "true",
    };
    layer.show_desktop_button = read_value(section, KEY_SHOW_DESKTOP_BUTTON, parse_bool, fallback, diagnostics)
        .map(|(shown, _)| shown);
}

/// What `[look] preset` chooses: a built-in, or one of the person's own.
enum PresetChoice {
    BuiltIn(LookPreset),
    User(String),
}

fn parse_preset_choice(raw_value: &str) -> Result<PresetChoice, &'static str> {
    if let Some(id) = chosen_user_preset(raw_value) {
        return Ok(PresetChoice::User(id));
    }
    LookPreset::parse(raw_value).map(PresetChoice::BuiltIn)
}

/// Read the look keys a section and a preset record share, each falling
/// back to `fallback`.
pub(in crate::config) fn read_look_keys(
    section: &IniSection,
    fallback: &str,
    layer: &mut LookLayer,
    diagnostics: &mut Vec<Diagnostic>,
) {
    layer.form =
        read_value(section, KEY_FORM, BarForm::parse, fallback, diagnostics).map(|(form, _)| form);
    layer.bar_style = read_value(
        section,
        KEY_BAR_STYLE,
        BarStyle::parse,
        fallback,
        diagnostics,
    )
    .map(|(style, _)| style);
    layer.details = read_details(section, diagnostics);
    layer.thickness_logical_pixels = read_thickness(section, KEY_THICKNESS, fallback, diagnostics);
    layer.width = read_value(section, KEY_WIDTH, BarWidth::parse, fallback, diagnostics)
        .map(|(width, _)| width);
    layer.start_style = read_value(
        section,
        KEY_START_STYLE,
        BarStyle::parse,
        fallback,
        diagnostics,
    )
    .map(|(style, _)| style);
    read_glass_keys(section, fallback, &mut layer.glass, diagnostics);
    read_start_button_keys(section, &mut layer.start_button, diagnostics);
}

/// Read the `[colors]` section into a layer, reporting unknown keys and invalid
/// values. The renderer's guard runs later, in the resolver.
pub(in crate::config) fn read_colors_section(
    section: &IniSection,
    source: LayerSource,
    layer: &mut LookLayer,
    diagnostics: &mut Vec<Diagnostic>,
) {
    report_unknown_keys(section, COLORS_KEYS, diagnostics);
    layer.colour_mode = read_value(
        section,
        KEY_MODE,
        ColourMode::parse,
        match source {
            LayerSource::ConfigFile => "settings.ini or dark",
            LayerSource::SettingsFile => "dark",
        },
        diagnostics,
    )
    .map(|(mode, _)| mode);
    read_colors_keys(section, source.look_fallback(), layer, diagnostics);
}

/// Read the colour keys a section and a preset record share: every one but
/// the mode, which a preset never holds.
pub(in crate::config) fn read_colors_keys(
    section: &IniSection,
    fallback: &str,
    layer: &mut LookLayer,
    diagnostics: &mut Vec<Diagnostic>,
) {
    layer.accent = read_value(section, KEY_ACCENT, AccentSeed::parse, fallback, diagnostics).map(
        |(seed, entry)| AccentSetting {
            seed,
            line_number: entry.line_number,
        },
    );
    read_colour_seeds(section, fallback, &mut layer.colour_seeds, diagnostics);
}

/// Read a thickness, reporting a value outside the effective range with the
/// value the resolver will use, and keeping the value as written.
pub(in crate::config) fn read_thickness(
    section: &IniSection,
    key: &str,
    fallback: &str,
    diagnostics: &mut Vec<Diagnostic>,
) -> Option<f32> {
    let (thickness, entry) = read_value(section, key, parse_thickness, fallback, diagnostics)?;
    clamp_reported(
        section,
        entry,
        thickness,
        MINIMUM_THICKNESS_LOGICAL_PIXELS,
        MAXIMUM_THICKNESS_LOGICAL_PIXELS,
        diagnostics,
    );
    Some(thickness)
}

/// Read the details list, reporting each token that names no detail. A blank
/// value counts as absent, as for every key.
fn read_details(section: &IniSection, diagnostics: &mut Vec<Diagnostic>) -> Option<Details> {
    let entry = section
        .entry(KEY_DETAILS)
        .filter(|entry| !entry.value.is_empty())?;
    let parsed = Details::parse(&entry.value);
    for token in parsed.unknown_tokens {
        diagnostics.push(Diagnostic::new(
            entry.line_number,
            DiagnosticKind::UnknownToken {
                section: section.name.clone(),
                key: entry.key.clone(),
                token,
            },
        ));
    }
    Some(parsed.details)
}
