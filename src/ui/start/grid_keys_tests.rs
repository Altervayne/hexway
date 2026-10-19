//! Groups and labels from the keyboard and in their menus: a label takes no
//! focus and never moves out of edit mode, Ctrl+Shift with an arrow sizes
//! only in edit mode, Ctrl+Plus and Ctrl+Minus step a group by area to the
//! next preset, an empty group is unpinned at once while a full one asks,
//! and a field's menu steps over its rows that are off, draws nothing for a
//! step going nowhere and closes on the wheel.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::drag::drag_harness::Harness;
use super::edit::MenuAction;
use super::start_tests::opened;
use super::{StartAction, StartKey, StartKeyEvent, StartModifiers, StartPointerEvent, Target};
use crate::config::{Footprint, LayoutEdit};
use crate::render::LogicalPoint;

/// A label over the first row, a tile under it, a tile far off, and a group
/// of 6 x 4 holding one tile.
const PAGE: &str = "[page.p1]\norder = 1\n\
    [label.l]\nparent = page.p1\norder = 1\ncol = 0\nrow = 0\nsize = 4x1\ntext = Head\n\
    [tile.near]\nparent = page.p1\norder = 2\ncol = 0\nrow = 1\nsize = medium\ntarget = app:Near!App\n\
    [tile.far]\nparent = page.p1\norder = 3\ncol = 10\nrow = 6\nsize = medium\ntarget = app:Far!App\n\
    [folder.g]\nparent = page.p1\norder = 4\ncol = 4\nrow = 1\nsize = 6x4\nname = Work\n\
    [tile.in]\nparent = folder.g\norder = 1\nsize = medium\ntarget = app:In!App\n";

fn key(harness: &mut Harness, key: StartKey, modifiers: StartModifiers) -> StartAction {
    let event = StartKeyEvent::Pressed { key, modifiers, repeat: false };
    let outcome = harness.start.on_key_at(event, harness.now);
    let action = outcome.action.clone();
    harness.apply(outcome);
    action
}

fn with(control: bool, shift: bool, alt: bool) -> StartModifiers {
    StartModifiers { shift, control, alt }
}

#[test]
fn leaving_edit_mode_moves_the_focus_off_a_label_to_the_nearest_tile_drawn() {
    let mut harness = Harness::new(PAGE, true);
    harness.start.focus = Some(Target::Tile(0));
    assert!(harness.start.end_editing().is_none());
    assert_eq!(harness.start.focus, Some(Target::Tile(1)), "the tile under it");
    let mut alone = Harness::new("[page.p1]\norder = 1\n[label.l]\nparent = page.p1\norder = 1\ncol = 0\nrow = 0\nsize = 4x1\n", true);
    alone.start.focus = Some(Target::Tile(0));
    alone.start.end_editing();
    assert_eq!(alone.start.focus, None, "no tile: no focus");
}

#[test]
fn out_of_edit_mode_a_label_is_never_drawn_for_the_keys_never_moved_and_nothing_is_sized() {
    let mut harness = Harness::new(PAGE, false);
    assert!(!harness.start.drawn_tiles().contains(&0), "use mode leaves the label out");
    harness.start.focus = Some(Target::Tile(0));
    let moved = key(&mut harness, StartKey::Right, with(false, true, true));
    assert!(!matches!(moved, StartAction::Edit(_)), "{moved:?}");
    harness.start.focus = Some(Target::Tile(3));
    let sized = key(&mut harness, StartKey::Right, with(true, true, false));
    assert!(!matches!(sized, StartAction::Edit(LayoutEdit::Resize { .. })), "{sized:?}");
    assert!(harness.edits.is_empty(), "{:?}", harness.edits);
    let editing = Harness::new(PAGE, true);
    assert!(editing.start.drawn_tiles().contains(&0), "edit mode draws it for the keys");
}

#[test]
fn ctrl_plus_and_ctrl_minus_step_a_group_by_area_and_never_grow_it_smaller() {
    let mut harness = Harness::new(PAGE, true);
    harness.start.focus = Some(Target::Tile(3));
    assert_eq!(key(&mut harness, StartKey::Bigger, with(true, false, false)), StartAction::None, "24 cells: none larger");
    assert!(harness.edits.is_empty());
    key(&mut harness, StartKey::Smaller, with(true, false, false));
    assert!(
        matches!(harness.edits.last(), Some(LayoutEdit::Resize { size, .. }) if *size == Footprint::new(4, 4)),
        "{:?}",
        harness.edits
    );
}

#[test]
fn an_empty_group_is_unpinned_at_once_and_a_group_of_one_asks_in_the_singular() {
    let text = "[page.p1]\norder = 1\n[folder.e]\nparent = page.p1\norder = 1\ncol = 0\nrow = 0\nsize = medium\n";
    let mut harness = Harness::new(text, true);
    harness.start.focus = Some(Target::Tile(0));
    key(&mut harness, StartKey::Delete, StartModifiers::default());
    assert!(matches!(harness.edits.last(), Some(LayoutEdit::Remove { .. })), "{:?}", harness.edits);
    assert!(harness.start.confirm.is_none(), "nothing to ask: nothing is lost");

    let mut full = Harness::new(PAGE, true);
    full.start.focus = Some(Target::Tile(3));
    key(&mut full, StartKey::Delete, StartModifiers::default());
    assert!(full.edits.is_empty(), "a group holding a tile asks first");
    let question = full.start.arrange.menu.as_ref().and_then(|menu| {
        menu.rows.iter().find_map(|row| match &row.action {
            Some(MenuAction::ConfirmEdit { question, .. }) => Some(question.clone()),
            _ => None,
        })
    });
    assert_eq!(question.as_deref(), Some("Unpin the group and its app?"));
}

#[test]
fn a_field_menu_steps_over_its_off_rows_draws_nothing_going_nowhere_and_closes_on_the_wheel() {
    let mut start = opened(Vec::new());
    for character in "abc".chars() {
        start.on_key(StartKeyEvent::Character(character));
    }
    start.open_text_menu(Some(Target::Query), LogicalPoint { x: 100.0, y: 60.0 });
    let mut walked = Vec::new();
    for _ in 0..4 {
        assert!(start.menu_key(StartKey::Down).redraw);
        walked.push(start.arrange.menu.as_ref().and_then(|menu| menu.selected));
    }
    assert_eq!(walked, [Some(0), Some(3), Some(5), Some(0)], "Undo, Paste, Select all, round");

    let mut empty = opened(Vec::new());
    empty.open_text_menu(Some(Target::Query), LogicalPoint { x: 100.0, y: 60.0 });
    assert!(empty.menu_key(StartKey::Down).redraw, "onto Paste");
    assert!(!empty.menu_key(StartKey::Down).redraw, "Paste alone: nowhere to go");
    assert!(!empty.menu_key(StartKey::Up).redraw);

    let wheel = StartPointerEvent::Wheel { delta: -120, control: false };
    assert!(start.on_pointer_at(wheel, Instant::now()).redraw);
    assert!(start.arrange.menu.is_none(), "the wheel closes it");
    assert_eq!(start.query.text(), "abc");
}
