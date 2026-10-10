//! What the application keeps for the settings app: the window while it is
//! open, the settings history (its own, apart from Start's and the bar's,
//! for every change made in the window, and alive until Hexway restarts),
//! and the last step, which a quick second change from the same row joins.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::settings_instance::SettingsInstance;
use crate::config::History;
use crate::ui::StepRow;
use crate::ui::copy::Phrase;

/// How soon a second change from the same row joins the step before it.
pub(super) const COALESCE_WITHIN: Duration = Duration::from_secs(1);

/// The step a change from the same row may join.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct LastStep {
    pub(super) row: StepRow,
    pub(super) at: Instant,
    pub(super) serial: u64,
}

/// The settings app's part of the application state.
#[derive(Default)]
pub(super) struct SettingsApp {
    pub(super) instance: Option<SettingsInstance>,
    pub(super) history: History<Phrase>,
    pub(super) last_step: Option<LastStep>,
    /// Get started shows: the first run has not ended, or About asked.
    pub(super) get_started: bool,
    /// The handover of `config.ini`, while its step stands.
    pub(super) handover: super::setup::HandoverState,
    /// The export under review and the import being previewed.
    pub(super) setup_files: super::setup::SetupFilesState,
}

/// The serial of the step a change from `row` at `now` joins, if any: the
/// last step, while it is still the history's `newest`, so a change never
/// goes unrecorded into a step that can no longer take it.
pub(super) fn joins(
    last: Option<&LastStep>,
    row: StepRow,
    now: Instant,
    newest: Option<u64>,
) -> Option<u64> {
    let last = last?;
    let joins = last.row == row
        && now.duration_since(last.at) < COALESCE_WITHIN
        && newest == Some(last.serial);
    joins.then_some(last.serial)
}

/// The Undo a commit's status line offers: the step it recorded, when it
/// asks to be announced. A refused change, one too large to undo, or one
/// that changed nothing offers none, so no line says "Done" with an Undo
/// that would walk back something else.
pub(super) fn offered_undo(recorded: Option<u64>, announce: bool) -> Option<u64> {
    recorded.filter(|_| announce)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{COALESCE_WITHIN, LastStep, joins, offered_undo};
    use crate::ui::StepRow;
    use std::time::Instant;

    #[test]
    fn a_change_from_the_same_row_within_a_moment_joins_the_step_before() {
        let now = Instant::now();
        let (thickness, width) = StepRow::two();
        let last = LastStep {
            row: thickness,
            at: now,
            serial: 7,
        };
        let newest = Some(7);
        assert_eq!(joins(Some(&last), thickness, now, newest), Some(7));
        assert_eq!(joins(Some(&last), width, now, newest), None);
        assert_eq!(
            joins(Some(&last), thickness, now + COALESCE_WITHIN, newest),
            None
        );
        assert_eq!(joins(None, thickness, now, newest), None);
    }

    #[test]
    fn only_a_recorded_announced_step_offers_an_undo() {
        assert_eq!(offered_undo(Some(3), true), Some(3));
        assert_eq!(offered_undo(Some(3), false), None);
        assert_eq!(offered_undo(None, true), None, "refused or changed nothing");
    }

    #[test]
    fn a_change_never_joins_a_step_that_is_no_longer_the_newest() {
        let now = Instant::now();
        let (thickness, _) = StepRow::two();
        let last = LastStep {
            row: thickness,
            at: now,
            serial: 7,
        };
        assert_eq!(joins(Some(&last), thickness, now, Some(8)), None);
        assert_eq!(joins(Some(&last), thickness, now, None), None);
    }
}
