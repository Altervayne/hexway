//! The refusal half of the guards: which seed was refused, why, and the
//! accents that would pass instead.

// -- Crate Imports --
use super::super::color_math::{Hsl, Rgb8};
use super::super::derive::{AccentChoice, ThemeChoice, palette_on};
use super::super::palette::Palette;
use super::super::surfaces::with_surfaces;
use super::{CheckKind, check_theme};

// The alert's hue, and how far either side of it the suggested accents sit.
const ALERT_HUE: f32 = 9.0;
const SUGGESTION_HUE_OFFSET: f32 = 16.0;

// ############
// # Refusals #
// ############

/// Which seed a refusal replaced. Surfaces and text are clamped into their
/// ranges, never refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeedKind {
    Accent,
}

/// A seed the guards refused, the rule it broke, and colours that would pass.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ThemeRefusal {
    pub seed: SeedKind,
    pub failed: CheckKind,
    pub suggestions: Vec<Rgb8>,
}

/// Why a custom accent is refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccentRefusalKind {
    /// It does not stand out from the panels.
    TooDark,
    /// Neither the base surface nor the primary text reads on it.
    NoReadableText,
    /// It could be mistaken for the alert colour.
    TooCloseToAlert,
}

/// The accent half of the guards, against the Corridor surfaces.
#[cfg(test)]
pub fn accent_verdict(accent: Rgb8) -> Result<(), AccentRefusalKind> {
    accent_verdict_on(&Palette::CORRIDOR, accent)
}

/// The accent half of the guards for a whole choice: its accent on its own
/// surfaces and text, the verdict the settings resolver takes, so the accent
/// it keeps is the one the palette draws.
pub fn choice_verdict(choice: &ThemeChoice) -> Result<(), AccentRefusalKind> {
    let surfaces = with_surfaces(Palette::CORRIDOR, choice.surfaces, choice.text);
    let accent = match choice.accent {
        AccentChoice::Preset(preset) => preset.ramp().base,
        AccentChoice::Custom(accent) => accent,
    };
    accent_verdict_on(&surfaces, accent)
}

/// The accent half of the guards against the surfaces and text of
/// `surfaces`: the accent a palette drawn on them would keep or refuse.
pub fn accent_verdict_on(surfaces: &Palette, accent: Rgb8) -> Result<(), AccentRefusalKind> {
    match accent_refusal_on(surfaces, accent) {
        None => Ok(()),
        Some(refusal) => Err(match refusal.failed {
            CheckKind::TextOnAccent => AccentRefusalKind::NoReadableText,
            CheckKind::AccentVersusAlert => AccentRefusalKind::TooCloseToAlert,
            _ => AccentRefusalKind::TooDark,
        }),
    }
}

/// Accents of the same lightness and saturation that pass on `surfaces`,
/// for one refused as too close to the alert; none for any other refusal.
pub fn accent_suggestions(surfaces: &Palette, accent: Rgb8) -> Vec<Rgb8> {
    accent_refusal_on(surfaces, accent).map_or_else(Vec::new, |refusal| {
        refusal
            .suggestions
            .into_iter()
            .filter(|suggestion| accent_refusal_on(surfaces, *suggestion).is_none())
            .collect()
    })
}

/// The refusal of `accent`, if the palette it derives on `surfaces` breaks
/// an accent rule.
pub(in crate::render::theme) fn accent_refusal_on(surfaces: &Palette, accent: Rgb8) -> Option<ThemeRefusal> {
    let checks = check_theme(&palette_on(*surfaces, accent, None));
    // A clash with the alert is named first: it is the one with suggestions.
    let failed = [
        CheckKind::AccentVersusAlert,
        CheckKind::AccentOnPanels,
        CheckKind::TextOnAccent,
    ]
    .into_iter()
    .find(|kind| checks.check(*kind).is_some_and(|check| !check.passes))?;
    let suggestions = if failed == CheckKind::AccentVersusAlert {
        let hsl = accent.to_hsl();
        [
            ALERT_HUE + SUGGESTION_HUE_OFFSET,
            ALERT_HUE - SUGGESTION_HUE_OFFSET,
        ]
        .into_iter()
        .map(|hue| {
            Hsl {
                hue: hue.rem_euclid(360.0),
                ..hsl
            }
            .to_rgb8()
        })
        .collect()
    } else {
        Vec::new()
    };
    Some(ThemeRefusal {
        seed: SeedKind::Accent,
        failed,
        suggestions,
    })
}
