//! The refusal half of the guards: which seed was refused, why, and the
//! accents that would pass instead. An accent is measured as it is drawn on
//! the ground of the surfaces it is checked against, so on a light ground the
//! deepened shade is the one judged.

// -- Crate Imports --
use super::super::color_math::{Hsl, Rgb8, contrast_ratio};
use super::super::derive::{AccentChoice, ThemeChoice, palette_on};
use super::super::ground::Ground;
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
    TooFaint,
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
/// ground, surfaces and text, the verdict the settings resolver takes, so the
/// accent it keeps is the one the palette draws.
pub fn choice_verdict(choice: &ThemeChoice) -> Result<(), AccentRefusalKind> {
    let surfaces = with_surfaces(choice.ground, choice.surfaces, choice.text);
    verdict_of(accent_refusal_on(&surfaces, choice.accent))
}

/// The accent of `dark` and `light` measured on each one's ground: the
/// ground, the accent as drawn there, its contrast on raised, and the verdict.
pub fn verdicts_both(
    dark: &ThemeChoice,
    light: &ThemeChoice,
) -> [(Ground, Rgb8, f32, Result<(), AccentRefusalKind>); 2] {
    debug_assert!(dark.ground == Ground::Dark && light.ground == Ground::Light);
    [dark, light].map(|choice| {
        let surfaces = with_surfaces(choice.ground, choice.surfaces, choice.text);
        let raised = Rgb8::from_color(surfaces.surface_raised);
        let drawn = Rgb8::from_color(palette_on(surfaces, choice.ground, choice.accent).accent);
        let verdict = verdict_of(accent_refusal_on(&surfaces, choice.accent));
        (choice.ground, drawn, contrast_ratio(drawn, raised), verdict)
    })
}

/// The accent half of the guards against the surfaces and text of
/// `surfaces`: the accent a palette drawn on them would keep or refuse.
pub fn accent_verdict_on(surfaces: &Palette, accent: Rgb8) -> Result<(), AccentRefusalKind> {
    verdict_of(accent_refusal_on(surfaces, AccentChoice::Custom(accent)))
}

/// The accent half of the guards on `palette` as it is drawn.
pub fn drawn_accent_verdict(palette: &Palette) -> Result<(), AccentRefusalKind> {
    verdict_for(failed_accent_rule(palette))
}

/// A refusal as the reason it gives.
fn verdict_of(refusal: Option<ThemeRefusal>) -> Result<(), AccentRefusalKind> {
    verdict_for(refusal.map(|refusal| refusal.failed))
}

/// The accent rule broken, as the reason it gives.
fn verdict_for(failed: Option<CheckKind>) -> Result<(), AccentRefusalKind> {
    match failed {
        None => Ok(()),
        Some(failed) => Err(match failed {
            CheckKind::TextOnAccent => AccentRefusalKind::NoReadableText,
            CheckKind::AccentVersusAlert => AccentRefusalKind::TooCloseToAlert,
            _ => AccentRefusalKind::TooFaint,
        }),
    }
}

/// Accents of the same lightness and saturation that pass on `surfaces`,
/// for one refused as too close to the alert; none for any other refusal.
pub fn accent_suggestions(surfaces: &Palette, accent: Rgb8) -> Vec<Rgb8> {
    let custom = AccentChoice::Custom;
    accent_refusal_on(surfaces, custom(accent)).map_or_else(Vec::new, |refusal| {
        refusal
            .suggestions
            .into_iter()
            .filter(|suggestion| accent_refusal_on(surfaces, custom(*suggestion)).is_none())
            .collect()
    })
}

/// The accent rule `palette` breaks, a clash with the alert before the others:
/// it is the one with suggestions.
fn failed_accent_rule(palette: &Palette) -> Option<CheckKind> {
    let checks = check_theme(palette);
    [CheckKind::AccentVersusAlert, CheckKind::AccentOnPanels, CheckKind::TextOnAccent]
        .into_iter()
        .find(|kind| checks.check(*kind).is_some_and(|check| !check.passes))
}

/// The refusal of `accent`, if the palette it derives on `surfaces`, on
/// their ground, breaks an accent rule.
pub(in crate::render::theme) fn accent_refusal_on(
    surfaces: &Palette,
    accent: AccentChoice,
) -> Option<ThemeRefusal> {
    let failed = failed_accent_rule(&palette_on(*surfaces, Ground::of(surfaces), accent))?;
    let suggestions = if failed == CheckKind::AccentVersusAlert {
        let hsl = accent.ramp().base.to_hsl();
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
