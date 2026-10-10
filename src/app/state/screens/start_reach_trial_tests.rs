//! A change on trial, weighed: while it waits, another change is weighed
//! with it walked back, and the change is known by its step's id through an
//! undo and a redo, which weighs it again.

// -- Crate Imports --
use super::start_reach::{GuardMark, StartReach, Verdict, walk_back_of, walk_ends_guard};
use super::start_reach_tests::{World, applied};
use crate::config::{
    BarEdit, BarProfile, BarVisibility, History, Step, StepDirection, plan_step, store_from_text,
};
use crate::ui::copy::Phrase;

#[test]
fn while_a_change_waits_another_is_weighed_with_it_walked_back() {
    let start = store_from_text(
        "[screen.aa]\ndevice_path = path0\n[screen.bb]\ndevice_path = path1\n\
         [bar.b1]\nscreen = screen.aa\nedge = right\n[bar.b2]\nscreen = screen.bb\nenabled = false\n",
    );
    let mut world = World::new(true);
    let guarded = world.edit(&start, 0, BarEdit::Visibility(BarVisibility::PopOut));
    assert_eq!(
        world.model().verdict(&start, &guarded, None),
        Verdict::Guard
    );
    let (live, changes) = start.with_operations(&guarded).expect("it applies");
    let mut history: History<Phrase> = History::new();
    let serial = history
        .record(Step {
            label: Phrase::verbatim("pop out"),
            changes,
        })
        .expect("recorded");
    let mark = GuardMark {
        id: history.id_of(serial).expect("an id"),
        forward: true,
    };
    let (step, _) = history.step_with_id(mark.id).expect("held");
    let walk_back = walk_back_of(step, mark, &live);
    assert!(!walk_back.is_empty());
    let no_start = world.edit(&live, 0, BarEdit::Profile(BarProfile::Minimal));
    assert_eq!(
        world.model().verdict(&live, &no_start, Some(&walk_back)),
        Verdict::RefuseUntilKept
    );
    let other_bar = world.edit(&live, 1, BarEdit::Enabled(true));
    assert_eq!(
        world.model().verdict(&live, &other_bar, Some(&walk_back)),
        Verdict::Apply
    );
}

#[test]
fn a_change_on_trial_is_known_through_undo_and_redo() {
    let start = store_from_text("");
    let mut world = World::new(true);
    let guarded = world.edit(&start, 0, BarEdit::Profile(BarProfile::Minimal));
    let guarded = [guarded, world.edit(&start, 1, BarEdit::Enabled(false))].concat();
    assert_eq!(
        world.model().verdict(&start, &guarded, None),
        Verdict::Guard
    );
    let (live, changes) = start.with_operations(&guarded).expect("it applies");
    let mut history: History<Phrase> = History::new();
    let serial = history
        .record(Step {
            label: Phrase::verbatim("strand"),
            changes,
        })
        .expect("recorded");
    let id = history.id_of(serial).expect("an id");
    let mark = GuardMark { id, forward: true };
    assert!(walk_ends_guard(mark, id, true), "undoing it ends the wait");
    assert!(!walk_ends_guard(mark, id, false));
    assert!(!walk_ends_guard(mark, id + 1, true));
    let step = history.take_undo().expect("the step");
    let undo = plan_step(&step, &live, StepDirection::Undo).operations;
    let undone = applied(&live, &undo);
    history.undone(step);
    assert_eq!(world.model().reach(&undone), StartReach::Button);
    assert_eq!(history.newest_redo_id(), Some(id));
    let step = history.take_redo().expect("the step again");
    let redo = plan_step(&step, &undone, StepDirection::Redo).operations;
    assert_eq!(
        world.model().verdict(&undone, &redo, None),
        Verdict::Guard,
        "weighed again"
    );
    let back = walk_back_of(&step, GuardMark { id, forward: false }, &undone);
    assert_eq!(
        world.model().reach(&applied(&undone, &back)),
        StartReach::HotkeyOnly
    );
    history.redone(step);
    assert_eq!(
        history.id_of(history.newest_serial().expect("a serial")),
        Some(id)
    );
}
