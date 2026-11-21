//! Edges of the history window's picks: the double click that lands on the
//! sheet its own first click opened, the system's double-click time, Ctrl+A
//! from the sort or the toggle, Tab under an open sheet, the cell the keys
//! are on kept clear of the sheet, a menu that closes with the window's
//! focus, size or scale, the menu key only in the list and at a cell scrolled
//! back into view, Enter and Ctrl+C over a selection, the grid kept clear of
//! the scroll track, and a filter that lets go of what was hovered at once.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::module_history_pick_tests::{CONTROL, PLAIN, cell, click_on, grid_window, has, right_click, state_mut};
use super::module_history_window_tests::{centre, draw, hit_of, own, plain, press, state, window_hits, window_of};
use super::outcome::SettingsAction;
use crate::config::BarStyle;
use crate::render::{LogicalSize, RenderDevice};
use crate::ui::module_history::sample_tests::many_shots;
use crate::ui::module_history::{HistoryFilter, MODULES_HISTORY_SIZE, WindowTarget};
use crate::ui::start::{StartButton, StartKey, StartPointerEvent};
use crate::ui::HistoryAction;

#[test]
fn a_second_click_that_lands_on_the_sheet_its_first_click_opened_still_opens_the_entry() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = grid_window(&device, 7, MODULES_HISTORY_SIZE);
    let now = Instant::now();
    let third_column = centre(cell(&view, 5));
    super::module_history_pick_tests::click_with(&mut view, third_column, PLAIN, now);
    draw(&device, &mut view);
    assert!(view.hit_at(third_column) != own(WindowTarget::Row(5)), "the cell slid from under the pointer");
    // The second press opens the entry at once: it is not hit-tested in the new layout.
    let press = StartPointerEvent::Pressed { position: third_column, button: StartButton::Primary, modifiers: PLAIN, touch: false };
    let second = view.on_pointer(press, now + Duration::from_millis(100)).action;
    assert_eq!(second, SettingsAction::ModulesHistory(HistoryAction::Edit(5)));
    let slow = super::module_history_pick_tests::click_with(&mut view, third_column, PLAIN, now + Duration::from_millis(900));
    assert_eq!(slow, SettingsAction::None, "the double is used up, and a later click on the plate does nothing");
}

#[test]
fn the_double_click_time_is_the_systems() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = grid_window(&device, 7, MODULES_HISTORY_SIZE);
    state_mut(&mut view).set_double_click(Duration::from_millis(100));
    let now = Instant::now();
    click_on(&mut view, 7, PLAIN, now);
    assert_eq!(click_on(&mut view, 7, PLAIN, now + Duration::from_millis(200)), SettingsAction::None, "past 100 ms");
    state_mut(&mut view).set_double_click(Duration::from_millis(900));
    assert_eq!(click_on(&mut view, 7, PLAIN, now + Duration::from_millis(400)), SettingsAction::ModulesHistory(HistoryAction::Edit(7)), "within 900 ms");
}

#[test]
fn ctrl_a_from_the_sort_or_the_toggle_moves_the_focus_to_the_list() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = grid_window(&device, 7, MODULES_HISTORY_SIZE);
    for stop in [WindowTarget::Sort, WindowTarget::Toggle] {
        view.focus = own(stop);
        press(&mut view, StartKey::SelectAll, CONTROL);
        assert_eq!((state(&view).selection_len(), view.focus), (7, own(WindowTarget::List)), "{stop:?}");
        state_mut(&mut view).select_none();
    }
}

#[test]
fn the_sort_and_the_toggle_are_not_tab_stops_while_the_sheet_covers_them() {
    let device = RenderDevice::new().expect("a render device");
    // Under 838 the sheet lies over the strip's right; docked, it leaves them.
    let mut view = grid_window(&device, 7, LogicalSize { width: 830.0, height: 600.0 });
    click_on(&mut view, 7, PLAIN, Instant::now());
    assert!(state(&view).sheet_key().is_some());
    view.focus = own(WindowTarget::Rail);
    let mut walked = Vec::new();
    for _ in 0..4 {
        plain(&mut view, StartKey::Tab);
        walked.push(view.focus);
    }
    assert_eq!(walked, [own(WindowTarget::ClearHistory), own(WindowTarget::Search), own(WindowTarget::List), own(WindowTarget::Rail)]);
}

#[test]
fn the_cell_the_keys_are_on_slides_clear_of_the_sheet_too() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = grid_window(&device, 7, MODULES_HISTORY_SIZE);
    click_on(&mut view, 7, PLAIN, Instant::now());
    view.focus = own(WindowTarget::List);
    plain(&mut view, StartKey::Right);
    plain(&mut view, StartKey::Right);
    assert_eq!(state(&view).cursor(), Some(5), "the third column");
    draw(&device, &mut view);
    let ring = cell(&view, 5);
    assert!(ring.right + 8.0 <= 600.0, "the cursor's cell ends at {} left of the sheet's 600", ring.right);
}

#[test]
fn a_menu_closes_when_the_window_loses_the_foreground_or_is_sized() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = grid_window(&device, 7, MODULES_HISTORY_SIZE);
    let at = centre(cell(&view, 6));
    right_click(&mut view, at);
    assert!(state(&view).menu().is_some());
    view.set_window_state(false, false);
    assert!(state(&view).menu().is_none(), "deactivated");
    view.set_window_state(true, false);
    draw(&device, &mut view);
    right_click(&mut view, at);
    assert!(state(&view).menu().is_some());
    view.set_size(LogicalSize { width: 900.0, height: 620.0 });
    assert!(state(&view).menu().is_none(), "sized, or its scale changed");
}

#[test]
fn the_menu_key_needs_the_list_and_opens_at_a_cell_scrolled_back_into_view() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = grid_window(&device, 60, MODULES_HISTORY_SIZE);
    view.focus = own(WindowTarget::Rail);
    state_mut(&mut view).set_cursor(Some(1));
    plain(&mut view, StartKey::ContextMenu);
    assert!(state(&view).menu().is_none(), "the focus is not in the list");
    view.focus = own(WindowTarget::List);
    plain(&mut view, StartKey::End);
    draw(&device, &mut view);
    for _ in 0..30 {
        view.on_pointer(StartPointerEvent::Wheel { delta: 120, control: false }, Instant::now());
    }
    draw(&device, &mut view);
    assert!(!view.modules_on_screen().contains(&1), "the cursor's cell is scrolled out");
    plain(&mut view, StartKey::ContextMenu);
    assert!(state(&view).menu().is_some());
    draw(&device, &mut view);
    assert!(view.modules_on_screen().contains(&1), "it was scrolled into view first");
    let item = hit_of(&view, WindowTarget::MenuItem(0));
    assert!(item.top >= 85.0 && item.bottom <= 600.0, "the menu opens at the cell: {item:?}");
}

#[test]
fn enter_and_ctrl_c_over_a_selection_act_on_the_cursor_only_when_it_is_selected() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = grid_window(&device, 7, MODULES_HISTORY_SIZE);
    let now = Instant::now();
    click_on(&mut view, 7, PLAIN, now);
    click_on(&mut view, 6, CONTROL, now + Duration::from_secs(1));
    view.focus = own(WindowTarget::List);
    state_mut(&mut view).set_cursor(Some(3));
    assert_eq!(plain(&mut view, StartKey::Enter), SettingsAction::None, "the cursor is on an entry that is not selected");
    assert_eq!(press(&mut view, StartKey::Copy, CONTROL), SettingsAction::None);
    state_mut(&mut view).set_cursor(Some(6));
    assert_eq!(plain(&mut view, StartKey::Enter), SettingsAction::ModulesHistory(HistoryAction::Edit(6)), "Enter edits a screenshot");
    assert_eq!(press(&mut view, StartKey::Copy, CONTROL), SettingsAction::ModulesHistory(HistoryAction::Copy(6)));
    state_mut(&mut view).select_none();
    state_mut(&mut view).set_cursor(Some(3));
    assert_eq!(plain(&mut view, StartKey::Enter), SettingsAction::ModulesHistory(HistoryAction::Edit(3)), "with none selected, as before");
}

#[test]
fn the_grid_keeps_the_scroll_track_clear_at_a_width_just_over_a_column_multiple() {
    let device = RenderDevice::new().expect("a render device");
    // Main area 540 wide: three cells end at 528, the track begins at 528.
    for width in [193.0 + 539.0, 193.0 + 540.0, 193.0 + 541.0, 880.0] {
        let mut view = window_of("en", BarStyle::Premium, LogicalSize { width, height: 600.0 }, many_shots(60));
        state_mut(&mut view).select_filter(HistoryFilter::Screenshots);
        draw(&device, &mut view);
        let track = hit_of(&view, WindowTarget::Track);
        for (bounds, target) in window_hits(&view) {
            if matches!(target, WindowTarget::Row(_)) {
                assert!(bounds.right <= track.left, "{width}: a cell ends at {} and the track begins at {}", bounds.right, track.left);
            }
        }
    }
}

#[test]
fn a_filter_lets_go_of_what_was_hovered_at_once() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = window_of("en", BarStyle::Premium, MODULES_HISTORY_SIZE, many_shots(5));
    draw(&device, &mut view);
    let row = centre(hit_of(&view, WindowTarget::Row(5)));
    view.on_pointer(StartPointerEvent::Moved { position: row }, Instant::now());
    assert_eq!(view.hover, own(WindowTarget::Row(5)));
    view.focus = own(WindowTarget::Rail);
    plain(&mut view, StartKey::Down);
    assert_eq!(view.hover, None, "no stale hover for the frame between");
    assert!(!has(&view, WindowTarget::Row(5)), "and no stale hit");
}
