//! The look key table: every `[look]` and `[colors]` key, defined once, and the
//! one reader both files go through, so `config.ini` and `settings.ini` can never
//! disagree on a key's spelling, type, or range. A value that does not parse is
//! reported and left unset, so the next layer applies.

// -- Crate Imports --
use super::accent::AccentSeed;
use super::vocabulary::{BarForm, BarStyle, BarWidth, Details, LookPreset};
use crate::config::diagnostic::{Diagnostic, DiagnosticKind};
use crate::config::ini::IniSection;
use crate::config::start::HotkeySetting;
use crate::config::resolve::{MAXIMUM_THICKNESS_LOGICAL_PIXELS, MINIMUM_THICKNESS_LOGICAL_PIXELS};
use crate::config::values::{clamp_reported, parse_thickness, read_value, report_unknown_keys};

// ########
// # Keys #
// ########

pub(in crate::config) const SECTION_LOOK: &str = "look";
pub(in crate::config) const SECTION_COLORS: &str = "colors";

pub(in crate::config) const KEY_PRESET: &str = "preset";
pub(in crate::config) const KEY_FORM: &str = "form";
pub(in crate::config) const KEY_BAR_STYLE: &str = "bar_style";
pub(in crate::config) const KEY_DETAILS: &str = "details";
pub(in crate::config) const KEY_THICKNESS: &str = "thickness";
pub(in crate::config) const KEY_WIDTH: &str = "width";
pub(in crate::config) const KEY_ACCENT: &str = "accent";
pub(in crate::config) const KEY_START_STYLE: &str = "start_style";

pub(in crate::config) const SECTION_START: &str = "start";
pub(in crate::config) const KEY_HOTKEY: &str = "hotkey";

const LOOK_KEYS: &[&str] = &[
    KEY_PRESET,
    KEY_FORM,
    KEY_BAR_STYLE,
    KEY_DETAILS,
    KEY_THICKNESS,
    KEY_WIDTH,
    KEY_START_STYLE,
];
const COLORS_KEYS: &[&str] = &[KEY_ACCENT];
const START_KEYS: &[&str] = &[KEY_HOTKEY];

/// One look key, named for locks and edits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LookKey {
    Preset,
    Form,
    BarStyle,
    Details,
    Thickness,
    Width,
    Accent,
    StartStyle,
    StartHotkey,
}

impl LookKey {
    /// The section the key lives in.
    pub(in crate::config) fn section(self) -> &'static str {
        match self {
            LookKey::Accent => SECTION_COLORS,
            LookKey::StartHotkey => SECTION_START,
            _ => SECTION_LOOK,
        }
    }

    /// The key as Hexway writes it.
    pub(in crate::config) fn name(self) -> &'static str {
        match self {
            LookKey::Preset => KEY_PRESET,
            LookKey::Form => KEY_FORM,
            LookKey::BarStyle => KEY_BAR_STYLE,
            LookKey::Details => KEY_DETAILS,
            LookKey::Thickness => KEY_THICKNESS,
            LookKey::Width => KEY_WIDTH,
            LookKey::Accent => KEY_ACCENT,
            LookKey::StartStyle => KEY_START_STYLE,
            LookKey::StartHotkey => KEY_HOTKEY,
        }
    }
}

// ##############
// # Look layer #
// ##############

/// A custom or curated accent with the line it was read from, so a refusal by
/// the renderer's guard can cite it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AccentSetting {
    pub seed: AccentSeed,
    pub line_number: usize,
}

/// What one file says about the look. Every key is optional: an absent or
/// invalid key leaves its field `None`, and the resolver takes the next layer.
/// The thickness is kept as written; only the resolver clamps it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LookLayer {
    pub preset: Option<LookPreset>,
    pub form: Option<BarForm>,
    pub bar_style: Option<BarStyle>,
    pub details: Option<Details>,
    pub thickness_logical_pixels: Option<f32>,
    pub width: Option<BarWidth>,
    pub accent: Option<AccentSetting>,
    /// The look of Start, independent of the bar's.
    pub start_style: Option<BarStyle>,
    pub start_hotkey: Option<HotkeySetting>,
}

impl LookLayer {
    /// Whether this layer sets a key with a valid value.
    pub fn sets(&self, key: LookKey) -> bool {
        match key {
            LookKey::Preset => self.preset.is_some(),
            LookKey::Form => self.form.is_some(),
            LookKey::BarStyle => self.bar_style.is_some(),
            LookKey::Details => self.details.is_some(),
            LookKey::Thickness => self.thickness_logical_pixels.is_some(),
            LookKey::Width => self.width.is_some(),
            LookKey::Accent => self.accent.is_some(),
            LookKey::StartStyle => self.start_style.is_some(),
            LookKey::StartHotkey => self.start_hotkey.is_some(),
        }
    }
}

/// Which file a layer is read from, for naming what applies instead of a value
/// that does not parse.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::config) enum LayerSource {
    ConfigFile,
    SettingsFile,
}

impl LayerSource {
    /// What applies in place of an invalid look key.
    fn look_fallback(self) -> &'static str {
        match self {
            LayerSource::ConfigFile => "settings.ini or the preset",
            LayerSource::SettingsFile => "the preset",
        }
    }

    /// What applies in place of an invalid preset.
    fn preset_fallback(self) -> &'static str {
        match self {
            LayerSource::ConfigFile => "settings.ini or corridor",
            LayerSource::SettingsFile => "corridor",
        }
    }
}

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
    let fallback = source.look_fallback();
    layer.preset = read_value(
        section,
        KEY_PRESET,
        LookPreset::parse,
        source.preset_fallback(),
        diagnostics,
    )
    .map(|(preset, _)| preset);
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
}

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
    layer.accent = read_value(
        section,
        KEY_ACCENT,
        AccentSeed::parse,
        source.look_fallback(),
        diagnostics,
    )
    .map(|(seed, entry)| AccentSetting {
        seed,
        line_number: entry.line_number,
    });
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
