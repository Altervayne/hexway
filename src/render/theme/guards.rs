//! The theme guards: the rules every palette must pass to stay readable, as
//! pure functions. A failed rule refuses the seed that broke it; reasons are
//! enums, never text, so the words belong to whoever reports them.

// -- Crate Imports --
use super::color_math::{Rgb8, contrast_ratio, hue_distance_degrees};
use super::derive::{
    ACTIVE_LINE_LIGHTNESS_SEPARATION, AccentChoice, MINIMUM_TEXT_ON_ACCENT_CONTRAST, ThemeChoice,
    palette_on,
};
use super::palette::Palette;
use super::surfaces::{PAUSED_ACCENT_DISTANCE, PAUSED_CONTRAST, with_surfaces};

// The lowest contrasts on the raised surface.
const MINIMUM_TEXT_CONTRAST: f32 = 7.0;
const MINIMUM_HINT_CONTRAST: f32 = 4.5;
const MINIMUM_ACCENT_CONTRAST: f32 = 4.5;
const MINIMUM_ALERT_CONTRAST: f32 = 4.5;

// How far the accent's hue must stay from the alert's, unless the accent is
// nearly grey.
const MINIMUM_ALERT_HUE_DISTANCE: f32 = 15.0;
pub(super) const GREY_SATURATION: f32 = 0.15;

// The alert's hue, and how far either side of it the suggested accents sit.
const ALERT_HUE: f32 = 9.0;
const SUGGESTION_HUE_OFFSET: f32 = 16.0;

// ##########
// # Checks #
// ##########

/// One rule of the guards.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckKind {
    TextOnPanels,
    HintsOnPanels,
    AccentOnPanels,
    TextOnAccent,
    AccentVersusAlert,
    AlertOnPanels,
    /// Never refuses: the active line moves to the secondary text instead.
    ActiveLineVersusAccent,
    /// Met by construction: the paused call reads on the panels.
    PausedOnPanels,
    /// Never refuses: the paused call moves away from a blue accent instead.
    PausedVersusAccent,
}

/// One rule measured on a palette.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Check {
    pub kind: CheckKind,
    pub measured: f32,
    pub minimum: f32,
    pub passes: bool,
}

/// Every rule measured, in table order.
#[derive(Clone, Debug, PartialEq)]
pub struct ThemeChecks {
    pub checks: Vec<Check>,
}

impl ThemeChecks {
    /// The measurement of one rule.
    pub fn check(&self, kind: CheckKind) -> Option<&Check> {
        self.checks.iter().find(|check| check.kind == kind)
    }
}

/// Measure every rule on a palette.
pub fn check_theme(palette: &Palette) -> ThemeChecks {
    let raised = Rgb8::from_color(palette.surface_raised);
    let accent = Rgb8::from_color(palette.accent);
    let alert = Rgb8::from_color(palette.status_critical);
    let accent_hsl = accent.to_hsl();
    let measured_against = |kind, measured: f32, minimum: f32| Check {
        kind,
        measured,
        minimum,
        passes: measured >= minimum,
    };
    let on_raised = |color| contrast_ratio(Rgb8::from_color(color), raised);

    let mut alert_distance = measured_against(
        CheckKind::AccentVersusAlert,
        hue_distance_degrees(accent_hsl.hue, alert.to_hsl().hue),
        MINIMUM_ALERT_HUE_DISTANCE,
    );
    alert_distance.passes |= accent_hsl.saturation < GREY_SATURATION;
    let mut paused_distance = measured_against(
        CheckKind::PausedVersusAccent,
        hue_distance_degrees(accent_hsl.hue, Rgb8::from_color(palette.status_paused).to_hsl().hue),
        PAUSED_ACCENT_DISTANCE,
    );
    paused_distance.passes |= accent_hsl.saturation < GREY_SATURATION;
    let active_line_lightness = Rgb8::from_color(palette.active_line).to_hsl().lightness;

    ThemeChecks {
        checks: vec![
            measured_against(
                CheckKind::TextOnPanels,
                on_raised(palette.text_primary),
                MINIMUM_TEXT_CONTRAST,
            ),
            measured_against(
                CheckKind::HintsOnPanels,
                on_raised(palette.text_tertiary),
                MINIMUM_HINT_CONTRAST,
            ),
            measured_against(
                CheckKind::AccentOnPanels,
                on_raised(palette.accent),
                MINIMUM_ACCENT_CONTRAST,
            ),
            measured_against(
                CheckKind::TextOnAccent,
                contrast_ratio(Rgb8::from_color(palette.on_accent), accent),
                MINIMUM_TEXT_ON_ACCENT_CONTRAST,
            ),
            alert_distance,
            measured_against(
                CheckKind::AlertOnPanels,
                on_raised(palette.status_critical),
                MINIMUM_ALERT_CONTRAST,
            ),
            measured_against(
                CheckKind::ActiveLineVersusAccent,
                (active_line_lightness - accent_hsl.lightness).abs(),
                ACTIVE_LINE_LIGHTNESS_SEPARATION,
            ),
            measured_against(
                CheckKind::PausedOnPanels,
                on_raised(palette.status_paused),
                PAUSED_CONTRAST,
            ),
            paused_distance,
        ],
    }
}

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
pub(super) fn accent_refusal_on(surfaces: &Palette, accent: Rgb8) -> Option<ThemeRefusal> {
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
            super::color_math::Hsl {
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
