//! The step a second change joins, and the Undo a commit offers.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::{COALESCE_WITHIN, LastStep, joins, offered_undo};
use crate::ui::StepRow;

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
