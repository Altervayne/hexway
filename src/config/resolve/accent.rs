//! The colours as they resolve: each ground's surfaces and text seed first,
//! each from `config.ini`, then `settings.ini`, then the chosen user preset,
//! then the preset row, with a line when the renderer draws a seed with
//! another value than the one written; then the accent, the first that passes
//! the renderer's guard on the surfaces and text of the ground in effect, so
//! the accent the settings keep is the one the palette draws. A refused
//! accent is reported in its file and kept in the look, so the settings can
//! say so.

// -- Crate Imports --
use crate::config::diagnostic::{AccentRefusal, Diagnostic, DiagnosticKind, FilePolicy, report_lines};
use crate::config::look::{
    AccentSeed, AccentSetting, CuratedAccent, EffectiveGlass, GroundToken, HexColour, LightSurfaceSetting, SECTION_COLORS,
    SettingKey, SurfaceSetting,
};

/// The surfaces and the text an accent is drawn on: both grounds' own, and
/// the ground in effect, whose surfaces and text the accent is judged on, or
/// the glass, which has its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ThemeGround {
    pub ground: GroundToken,
    pub surfaces: SurfaceSetting,
    pub text: Option<HexColour>,
    pub light_surfaces: LightSurfaceSetting,
    pub light_text: Option<HexColour>,
    pub glass: EffectiveGlass,
}

/// A seed the renderer holds in a range.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClampedSeed {
    Surfaces,
    Text,
    LightSurfaces,
    LightText,
    /// The lens's colour.
    Lens,
}

/// The renderer's colour rules, injected by the app so `config` names no
/// render type: its verdict on an accent over a ground, and the colour it
/// draws a seed with.
#[derive(Clone, Copy, Debug)]
pub struct ThemeRules {
    pub accent: fn(AccentSeed, &ThemeGround) -> Result<(), AccentRefusal>,
    pub seed: fn(ClampedSeed, HexColour) -> HexColour,
}

impl ThemeRules {
    /// Rules that pass every accent and draw every seed as written, for
    /// resolving what never draws a colour.
    pub const UNCHECKED: ThemeRules = ThemeRules {
        accent: |_, _| Ok(()),
        seed: |_, colour| colour,
    };
}

/// The accent the files chose, refused on the ground it would be drawn on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RefusedAccent {
    pub asked: AccentSeed,
    pub reason: AccentRefusal,
}

/// One layer's value for a colour key: which file, which section, and the
/// line it is written on.
pub(super) struct Written<Value> {
    pub(super) policy: FilePolicy,
    pub(super) section: String,
    pub(super) value: Value,
    pub(super) line_number: usize,
}

/// A seed as written and the colour it is drawn with when that differs,
/// with the line saying so.
pub(super) fn drawn_seed(
    written: Option<&Written<HexColour>>,
    seed: ClampedSeed,
    rules: ThemeRules,
) -> (Option<HexColour>, Vec<String>) {
    let Some(written) = written else {
        return (None, Vec::new());
    };
    let used = (rules.seed)(seed, written.value);
    if used == written.value {
        return (None, Vec::new());
    }
    let key = match seed {
        ClampedSeed::Surfaces => SettingKey::Surfaces,
        ClampedSeed::Text => SettingKey::Text,
        ClampedSeed::LightSurfaces => SettingKey::LightSurfaces,
        ClampedSeed::LightText => SettingKey::LightText,
        ClampedSeed::Lens => SettingKey::LensColour,
    };
    let diagnostic = Diagnostic::new(
        written.line_number,
        DiagnosticKind::SeedClamped {
            section: written.section.clone(),
            key: key.name().to_owned(),
            value: written.value.canonical_text(),
            used: used.canonical_text(),
        },
    );
    (Some(used), report_lines(file_name(written.policy), written.policy, vec![diagnostic]))
}

/// The first accent that passes the guard on `ground`, from `config.ini`,
/// then `settings.ini`, then the user preset, then the preset row, else
/// Corridor's; the first the files wrote that was refused, and a line for
/// each refused.
pub(super) fn resolve_accent(
    written: [Option<Written<AccentSeed>>; 3],
    row_accent: AccentSeed,
    ground: &ThemeGround,
    rules: ThemeRules,
) -> (AccentSeed, Option<RefusedAccent>, Vec<String>) {
    let passes = |seed: AccentSeed| (rules.accent)(seed, ground);
    let mut refused: Vec<(Written<AccentSeed>, AccentRefusal)> = Vec::new();
    let mut chosen = None;
    for layer in written.into_iter().flatten() {
        match passes(layer.value) {
            Ok(()) => {
                chosen = Some(layer.value);
                break;
            }
            Err(reason) => refused.push((layer, reason)),
        }
    }
    let corridor = AccentSeed::Curated(CuratedAccent::Corridor);
    let chosen = chosen.unwrap_or(if passes(row_accent).is_ok() { row_accent } else { corridor });
    let first_refused = refused.first().map(|(layer, reason)| RefusedAccent {
        asked: layer.value,
        reason: *reason,
    });
    let used = chosen.canonical_text();
    let reports = refused
        .into_iter()
        .flat_map(|(layer, reason)| {
            let diagnostic = Diagnostic::new(
                layer.line_number,
                DiagnosticKind::AccentRefused {
                    section: layer.section,
                    key: SettingKey::Accent.name().to_owned(),
                    value: layer.value.canonical_text(),
                    reason,
                    used: used.clone(),
                },
            );
            report_lines(file_name(layer.policy), layer.policy, vec![diagnostic])
        })
        .collect();
    (chosen, first_refused, reports)
}

/// An accent setting as one layer writes it in `[colors]`.
pub(super) fn written_accent(policy: FilePolicy, setting: Option<AccentSetting>) -> Option<Written<AccentSeed>> {
    setting.map(|setting| Written {
        policy,
        section: SECTION_COLORS.to_owned(),
        value: setting.seed,
        line_number: setting.line_number,
    })
}

fn file_name(policy: FilePolicy) -> &'static str {
    match policy {
        FilePolicy::ConfigFile => "config.ini",
        FilePolicy::SettingsFile => "settings.ini",
    }
}
