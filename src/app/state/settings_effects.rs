//! What a reconcile does with an open Start, decided apart from doing it:
//! drawn again in place when only the palette changed, and hidden
//! only when what it changes could move Start or change how it looks, the
//! displays changed, a bar went, came or changed, or Start's own style or
//! language changed. What a change asks for in the first place is the
//! config's `effect_of`.

// -- Crate Imports --
use super::AppState;
use super::bar_plan::{BarFate, BarPlan};
use super::bar_spec::BarSpec;
use crate::config::{BarStyle, EffectiveSettings, LanguageSetting};

/// What a reconcile does with an open Start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum StartFate {
    /// Hide it first: it may move, or it must be built again.
    Hide,
    /// Draw it again in place: only its colours changed, and every frame
    /// reads the palette.
    Repaint,
    Keep,
}

/// What a reconcile does with an open Start: hide it when `displays`
/// changed, `bars_change` (a bar goes, comes, or changes its look or place)
/// or `start_look_changes` (its own style or language); else draw it again
/// when it `recolours` (the palette changed, by an accent or a theme).
pub(super) fn start_fate(
    displays: bool,
    bars_change: bool,
    start_look_changes: bool,
    recolours: bool,
) -> StartFate {
    if displays || bars_change || start_look_changes {
        StartFate::Hide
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
    /// Carry out `fate` for Start; when the palette changed, the run chip and
    /// an open flyout draw again with it too.
    pub(super) fn follow_start_fate(&mut self, fate: StartFate) {
        match fate {
            StartFate::Hide => self.hide_start_now(),
            StartFate::Repaint if self.start.visible => self.start.handle.invalidate_all(),
            StartFate::Repaint | StartFate::Keep => {}
        }
    }

    /// The run chip and an open flyout, drawn again with the palette now.
    pub(super) fn repaint_with_palette(&mut self) {
        self.redraw_run_chip();
        self.place_and_draw_flyout();
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{StartFate, start_fate};

    #[test]
    fn start_hides_only_when_it_could_move_or_restyle_and_repaints_on_new_colours() {
        assert_eq!(start_fate(false, false, false, false), StartFate::Keep);
        assert_eq!(start_fate(false, false, false, true), StartFate::Repaint);
        for hiding in [
            (true, false, false),
            (false, true, false),
            (false, false, true),
        ] {
            let (displays, bars, look) = hiding;
            assert_eq!(start_fate(displays, bars, look, false), StartFate::Hide);
            assert_eq!(start_fate(displays, bars, look, true), StartFate::Hide);
        }
    }
}
