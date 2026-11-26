//! What a reconcile does with an open Start, decided apart from doing it:
//! drawn again in place when only the palette changed, placed again after
//! the display change an app in exclusive fullscreen makes as Start opens
//! over it, and hidden only when what it changes could move Start or change
//! how it looks, the displays changed otherwise, a bar went, came or changed,
//! or Start's own style or language changed. What a change asks for in the
//! first place is the config's `effect_of`. A palette that switches between
//! light and dark grounds crossfades every window at full motion.

// -- Crate Imports --
use super::AppState;
use super::bar_plan::{BarFate, BarPlan};
use super::bar_spec::BarSpec;
use super::reconcile::ReconcileCause;
use crate::config::{BarStyle, EffectiveSettings, LanguageSetting};
use crate::render::theme::Palette;
use crate::render::{MotionScale, Timing};
use crate::ui::motion::palette_crossfade;

/// What a reconcile does with an open Start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum StartFate {
    /// Hide it first: it may move, or it must be built again.
    Hide,
    /// Place it again and draw it once the bars are right (`refit_start`):
    /// the app it opened over left exclusive fullscreen.
    Refit,
    /// Draw it again in place: only its colours changed, and every frame
    /// reads the palette.
    Repaint,
    Keep,
}

/// What the displays did, as far as an open Start is concerned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum DisplayCause {
    /// No display change: the settings changed.
    None,
    /// The app in exclusive fullscreen Start opened over left that mode as
    /// Start took the focus, and the display mode changed with it.
    LeftExclusive,
    /// Any other display change.
    Other,
}

/// What a reconcile's displays did: nothing without a `display_change`, the
/// app Start opened over leaving exclusive fullscreen when the settle
/// `keeps_start`, else another change.
pub(super) fn display_cause(display_change: bool, keeps_start: bool) -> DisplayCause {
    match (display_change, keeps_start) {
        (false, _) => DisplayCause::None,
        (true, true) => DisplayCause::LeftExclusive,
        (true, false) => DisplayCause::Other,
    }
}

/// What a reconcile does with an open Start: hide it when `displays`
/// changed otherwise than an app leaving exclusive fullscreen, `bars_change`
/// (a bar goes, comes, or changes its look or place) or `start_look_changes`
/// (its own style or language); else place it again when that app left
/// exclusive fullscreen; else draw it again when it `recolours` (the palette
/// changed, by an accent or a theme).
pub(super) fn start_fate(
    displays: DisplayCause,
    bars_change: bool,
    start_look_changes: bool,
    recolours: bool,
) -> StartFate {
    if displays == DisplayCause::Other || bars_change || start_look_changes {
        StartFate::Hide
    } else if displays == DisplayCause::LeftExclusive {
        StartFate::Refit
    } else if recolours {
        StartFate::Repaint
    } else {
        StartFate::Keep
    }
}

/// What decides how Start looks: its style and the language it shows.
pub(super) fn start_look_of(effective: &EffectiveSettings) -> (BarStyle, LanguageSetting) {
    (effective.look.start_style, effective.language.clone())
}

/// Whether carrying out `plan` changes a bar: one goes, one comes, or one
/// that stays takes another look or place than `current`, the specs the
/// bars have now in plan order, under `settings` on a machine with a battery
/// or not.
pub(super) fn bars_change(
    current: &[BarSpec],
    plan: &BarPlan,
    (settings, battery): (&EffectiveSettings, bool),
) -> bool {
    !plan.add.is_empty()
        || plan
            .existing
            .iter()
            .zip(current)
            .any(|(fate, spec)| match fate {
                BarFate::Keep { bar, .. } => BarSpec::from_effective(bar, settings, battery) != *spec,
                BarFate::Remove => true,
            })
}

impl AppState {
    /// What the displays did for a reconcile that `cause` asked for: the app
    /// Start opened over leaving exclusive fullscreen only while that Start
    /// still shows and the settle kept it.
    pub(super) fn displays_for(&self, cause: ReconcileCause) -> DisplayCause {
        let shows_over_exclusive = self.start.visible && self.start.over_exclusive;
        display_cause(cause == ReconcileCause::DisplayChange, self.settle_keeps_start && shows_over_exclusive)
    }

    /// Carry out `fate` for Start; when the palette changed, the run chip and
    /// an open flyout draw again with it too. A refit waits for the bars.
    pub(super) fn follow_start_fate(&mut self, fate: StartFate) {
        match fate {
            StartFate::Hide => self.hide_start_now(),
            StartFate::Repaint if self.start.visible => self.start.handle.invalidate_all(),
            StartFate::Refit | StartFate::Repaint | StartFate::Keep => {}
        }
    }

    /// Every open window, drawn again with the palette now; after `before`
    /// on the other ground, at full motion, each fades from its last frame.
    pub(super) fn repaint_with_palette(&mut self, before: &Palette) {
        let fade = ground_switch_fade(before, &self.settings.palette, self.motion_scale);
        if let Some(timing) = fade {
            self.render_device.crossfade_next_frames(timing);
        }
        self.repaint_every_window();
        if fade.is_some() {
            self.settle_crossfades();
        }
    }
}

/// The crossfade a palette change from `before` to `after` shows under
/// `motion_scale`: one only when the ground switches between light and dark.
pub(super) fn ground_switch_fade(before: &Palette, after: &Palette, motion_scale: MotionScale) -> Option<Timing> {
    palette_crossfade(motion_scale).filter(|_| before.is_light() != after.is_light())
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{DisplayCause, StartFate, display_cause, ground_switch_fade, start_fate};
    use crate::render::theme::Palette;
    use crate::render::{Color, MotionScale};

    #[test]
    fn only_a_switch_between_grounds_crossfades_and_only_at_full_motion() {
        let dark = Palette::CORRIDOR;
        let light = Palette { surface_base: Color::from_rgb8(240, 236, 228), ..Palette::CORRIDOR };
        let accent = Palette { accent: Color::from_rgb8(40, 120, 220), ..Palette::CORRIDOR };
        assert!(!dark.is_light() && light.is_light(), "the two grounds");
        let fade = ground_switch_fade(&dark, &light, MotionScale::Full).expect("dark to light fades");
        assert_eq!(fade.duration.as_millis(), 120);
        assert!(ground_switch_fade(&light, &dark, MotionScale::Full).is_some(), "light to dark too");
        assert_eq!(ground_switch_fade(&dark, &accent, MotionScale::Full), None, "an accent change: at once");
        assert_eq!(ground_switch_fade(&dark, &light, MotionScale::Reduced), None);
        assert_eq!(ground_switch_fade(&dark, &light, MotionScale::Off), None);
    }

    #[test]
    fn start_hides_only_when_it_could_move_or_restyle_and_repaints_on_new_colours() {
        assert_eq!(start_fate(DisplayCause::None, false, false, false), StartFate::Keep);
        assert_eq!(start_fate(DisplayCause::None, false, false, true), StartFate::Repaint);
        for hiding in [
            (DisplayCause::Other, false, false),
            (DisplayCause::None, true, false),
            (DisplayCause::None, false, true),
        ] {
            let (displays, bars, look) = hiding;
            assert_eq!(start_fate(displays, bars, look, false), StartFate::Hide);
            assert_eq!(start_fate(displays, bars, look, true), StartFate::Hide);
        }
    }

    #[test]
    fn an_app_leaving_exclusive_fullscreen_places_start_again_unless_a_bar_or_its_look_changes() {
        let left = DisplayCause::LeftExclusive;
        assert_eq!(start_fate(left, false, false, false), StartFate::Refit);
        assert_eq!(start_fate(left, false, false, true), StartFate::Refit, "the refit draws the new colours");
        assert_eq!(start_fate(left, true, false, false), StartFate::Hide, "a bar went, came or changed");
        assert_eq!(start_fate(left, false, true, false), StartFate::Hide, "Start's style or language");
        assert_eq!(start_fate(DisplayCause::Other, false, false, false), StartFate::Hide, "a monitor change");
    }

    #[test]
    fn only_a_display_change_the_settle_kept_start_through_is_the_app_leaving_exclusive_fullscreen() {
        assert_eq!(display_cause(true, true), DisplayCause::LeftExclusive);
        assert_eq!(display_cause(true, false), DisplayCause::Other);
        assert_eq!(display_cause(false, true), DisplayCause::None, "a settings change");
        assert_eq!(display_cause(false, false), DisplayCause::None);
    }
}
