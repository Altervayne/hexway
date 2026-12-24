//! The theme guards: the rules every palette must pass to stay readable, as
//! pure functions. A failed rule refuses the seed that broke it; reasons are
//! enums, never text, so the words belong to whoever reports them.

mod refusals;

// -- Crate Imports --
use super::color_math::{Rgb8, contrast_ratio, hue_distance_degrees};
use super::derive::{ACTIVE_LINE_LIGHTNESS_SEPARATION, MINIMUM_TEXT_ON_ACCENT_CONTRAST};
use super::palette::Palette;
use super::surfaces::{PAUSED_ACCENT_DISTANCE, PAUSED_CONTRAST};

pub(super) use self::refusals::accent_refusal_on;
#[cfg(test)]
pub use self::refusals::accent_verdict;
pub use self::refusals::{
    AccentRefusalKind, ThemeRefusal, accent_suggestions, accent_verdict_on, choice_verdict, drawn_accent_verdict,
    verdicts_both,
};

// The lowest contrasts on the raised surface.
const MINIMUM_TEXT_CONTRAST: f32 = 7.0;
const MINIMUM_HINT_CONTRAST: f32 = 4.5;
const MINIMUM_ACCENT_CONTRAST: f32 = 4.5;
const MINIMUM_ALERT_CONTRAST: f32 = 4.5;

// How far the accent's hue must stay from the alert's, unless the accent is
// nearly grey.
const MINIMUM_ALERT_HUE_DISTANCE: f32 = 15.0;
pub(super) const GREY_SATURATION: f32 = 0.15;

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
