//! The detail sheet docked in the history window as the settings view
//! drives it: a click on another cell swaps the sheet's content and moves
//! nothing, the Close cell puts the sheet away and the grid reflows back, the
//! dimming only where the sheet lies over the list, the wheel over the sheet,
//! the column of a selection of several, and every control inside the window
//! in both languages and styles at the width it docks from and the default.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::module_history_pick_tests::{CONTROL, PLAIN, cell, click_on, click_with, grid_window, has, state_mut};
use super::module_history_window_tests::{centre, click, draw, hit_of, own, state, window_hits, window_of};
use super::outcome::SettingsAction;
use crate::config::BarStyle;
use crate::render::{LogicalRect, LogicalSize, RenderDevice};
use crate::ui::module_history::sample_tests::sample;
use crate::ui::module_history::{HistoryFilter, HistoryView, MODULES_HISTORY_SIZE, WindowTarget};
use crate::ui::start::{StartButton, StartPointerEvent};
use crate::ui::{HistoryAction, RowAct};

/// Windows on each side of the width the sheet docks from.
const OVERLAID: LogicalSize = LogicalSize { width: 800.0, height: 600.0 };
const DOCKS_FROM: LogicalSize = LogicalSize { width: 838.0, height: 600.0 };

fn cells(view: &super::SettingsView) -> Vec<(u64, LogicalRect)> {
    (1..=7).map(|key| (key, cell(view, key))).collect()
}

#[test]
fn a_click_on_another_cell_while_docked_swaps_the_sheet_s_content_and_moves_nothing() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = grid_window(&device, 7, MODULES_HISTORY_SIZE);
    click_on(&mut view, 7, PLAIN, Instant::now());
    draw(&device, &mut view);
    assert_eq!(state(&view).sheet_key(), Some(7));
    let docked = cells(&view);
    assert!(docked[4].1.top > docked[6].1.top, "the grid has reflowed to two columns: key 5 sits on the second line");
    click_on(&mut view, 6, PLAIN, Instant::now() + Duration::from_secs(2));
    draw(&device, &mut view);
    assert_eq!(state(&view).sheet_key(), Some(6), "the sheet follows the entry");
    assert!(has(&view, WindowTarget::SheetAct(RowAct::Edit)));
    assert_eq!(cells(&view), docked, "no cell moved");
}

#[test]
fn the_close_cell_puts_the_sheet_away_and_the_grid_reflows_back_to_where_it_was() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = grid_window(&device, 7, MODULES_HISTORY_SIZE);
    let closed = cells(&view);
    click_on(&mut view, 7, PLAIN, Instant::now());
    draw(&device, &mut view);
    assert_ne!(cells(&view), closed, "the sheet took a column");
    let close = hit_of(&view, WindowTarget::SheetClose);
    assert_eq!((close.width(), close.height()), (20.0, 20.0));
    assert_eq!(view.hit_at(centre(close)), own(WindowTarget::SheetClose));
    click(&mut view, centre(close));
    draw(&device, &mut view);
    assert_eq!(state(&view).sheet_key(), None);
    assert_eq!(state(&view).selection_len(), 1, "the entry stays selected, as after Esc");
    assert_eq!(cells(&view), closed, "back in three columns, on the same anchor");
}

#[test]
fn the_dimming_shows_only_where_the_sheet_lies_over_the_list_and_the_close_cell_shows_in_both_forms() {
    let device = RenderDevice::new().expect("a render device");
    for (size, over) in [(OVERLAID, true), (DOCKS_FROM, false), (MODULES_HISTORY_SIZE, false)] {
        let mut view = grid_window(&device, 7, size);
        click_on(&mut view, 7, PLAIN, Instant::now());
        draw(&device, &mut view);
        assert_eq!(has(&view, WindowTarget::Scrim), over, "{}", size.width);
        assert!(has(&view, WindowTarget::SheetClose), "{}", size.width);
        let sheet = hit_of(&view, WindowTarget::Sheet);
        assert_eq!((sheet.width(), sheet.right), (280.0, size.width), "{}", size.width);
        let close = hit_of(&view, WindowTarget::SheetClose);
        assert_eq!((close.right, close.top), (size.width - 8.0, sheet.top + 8.0), "{}", size.width);
        if over {
            let outside = centre(LogicalRect { left: 200.0, top: 300.0, right: 201.0, bottom: 301.0 });
            click(&mut view, outside);
            assert_eq!(state(&view).sheet_key(), None, "the dimming still puts it away");
        }
    }
}

#[test]
fn the_wheel_over_the_sheet_leaves_the_list_where_it_is_and_over_the_list_scrolls_it() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = grid_window(&device, 60, MODULES_HISTORY_SIZE);
    click_on(&mut view, 60, PLAIN, Instant::now());
    draw(&device, &mut view);
    let wheel = |view: &mut super::SettingsView| {
        view.on_pointer(StartPointerEvent::Wheel { delta: -120, control: false }, Instant::now());
    };
    let over = |view: &mut super::SettingsView, at| {
        view.on_pointer(StartPointerEvent::Moved { position: at }, Instant::now());
    };
    let sheet = centre(hit_of(&view, WindowTarget::Sheet));
    over(&mut view, sheet);
    wheel(&mut view);
    assert_eq!(state(&view).scrolled(100.0), 0.0, "over the sheet");
    let list = centre(cell(&view, 59));
    over(&mut view, list);
    wheel(&mut view);
    assert!(state(&view).scrolled(100.0) > 0.0, "over the list");
}

#[test]
fn two_or_more_selected_keep_the_column_docked_with_their_count_and_the_strip_s_buttons() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = grid_window(&device, 7, MODULES_HISTORY_SIZE);
    let now = Instant::now();
    click_on(&mut view, 7, PLAIN, now);
    draw(&device, &mut view);
    let docked = cells(&view);
    click_on(&mut view, 6, CONTROL, now + Duration::from_secs(1));
    draw(&device, &mut view);
    assert_eq!(state(&view).selection_len(), 2);
    assert_eq!(cells(&view), docked, "the grid stays where it was under the pointer");
    assert!(!has(&view, WindowTarget::SheetClose) && !has(&view, WindowTarget::Scrim), "no sheet, no dimming");
    assert!(has(&view, WindowTarget::StripRemove), "the strip keeps its own");
    let remove = hit_of(&view, WindowTarget::ColumnRemove);
    assert!(remove.left > 600.0, "the column's Remove is in the column, at {remove:?}");
    let action = click(&mut view, centre(remove));
    let SettingsAction::ModulesHistory(HistoryAction::Remove(mut keys)) = action else {
        panic!("Remove asks the application to remove: {action:?}");
    };
    keys.sort_unstable();
    assert_eq!(keys, [6, 7]);
}

#[test]
fn every_control_of_the_docked_sheet_and_its_close_cell_lie_inside_the_window_in_both_languages_and_styles() {
    let device = RenderDevice::new().expect("a render device");
    for tag in ["en", "fr"] {
        for style in [BarStyle::Premium, BarStyle::Console] {
            for size in [DOCKS_FROM, MODULES_HISTORY_SIZE] {
                for picked in [HistoryFilter::Screenshots, HistoryFilter::Recordings] {
                    let mut view = window_of(tag, style, size, sample());
                    state_mut(&mut view).select_filter(picked);
                    draw(&device, &mut view);
                    let first = view.modules_on_screen()[0];
                    click_on(&mut view, first, PLAIN, Instant::now());
                    draw(&device, &mut view);
                    let here = format!("{tag} {style:?} {} {picked:?}", size.width);
                    assert!(!has(&view, WindowTarget::Scrim) && has(&view, WindowTarget::SheetClose), "{here}");
                    let sheet = hit_of(&view, WindowTarget::Sheet);
                    for (bounds, target) in window_hits(&view) {
                        let inside = bounds.left >= 0.0 && bounds.right <= size.width && bounds.top >= 40.0 && bounds.bottom <= size.height;
                        assert!(inside, "{here} {target:?} at {bounds:?}");
                        if matches!(target, WindowTarget::SheetClose | WindowTarget::SheetAct(_) | WindowTarget::SheetRemove) {
                            assert!(bounds.left >= sheet.left && bounds.right <= sheet.right, "{here} {target:?} lies in the sheet");
                        }
                    }
                    let list_right = window_hits(&view).into_iter().filter(|(_, target)| matches!(target, WindowTarget::Row(_))).map(|(bounds, _)| bounds.right).fold(0.0, f32::max);
                    assert!(list_right <= sheet.left, "{here}: the cells end at {list_right}, the sheet starts at {}", sheet.left);
                }
            }
        }
    }
}

#[test]
fn in_list_view_every_row_and_action_ends_before_the_docked_sheet() {
    let device = RenderDevice::new().expect("a render device");
    for picked in [HistoryFilter::Text, HistoryFilter::All, HistoryFilter::Screenshots] {
        let mut view = window_of("en", BarStyle::Premium, MODULES_HISTORY_SIZE, sample());
        state_mut(&mut view).select_filter(picked);
        state_mut(&mut view).set_view(HistoryView::List);
        draw(&device, &mut view);
        let first = view.modules_on_screen()[0];
        click_on(&mut view, first, PLAIN, Instant::now());
        // Hovering a row shows its actions, which must be reachable.
        let at = centre(cell(&view, first));
        view.on_pointer(StartPointerEvent::Moved { position: at }, Instant::now());
        draw(&device, &mut view);
        let sheet = hit_of(&view, WindowTarget::Sheet);
        let mut rows = 0;
        for (bounds, target) in window_hits(&view) {
            if matches!(target, WindowTarget::Row(_) | WindowTarget::Action(..) | WindowTarget::Dead(_)) {
                rows += 1;
                assert!(bounds.right <= sheet.left - 1.0, "{picked:?} {target:?} ends at {} past the list's {}", bounds.right, sheet.left - 1.0);
            }
        }
        assert!(rows > 1, "{picked:?}: rows were drawn");
    }
}

#[test]
fn the_sort_and_the_toggle_stay_tab_stops_beside_a_docked_sheet_and_leave_them_under_an_overlay() {
    let device = RenderDevice::new().expect("a render device");
    for (size, stays) in [(MODULES_HISTORY_SIZE, true), (OVERLAID, false)] {
        let mut view = grid_window(&device, 7, size);
        click_on(&mut view, 7, PLAIN, Instant::now());
        let stops = view.modules_stops();
        assert_eq!(stops.contains(&WindowTarget::Sort), stays, "{}", size.width);
        assert_eq!(stops.contains(&WindowTarget::Toggle), stays, "{}", size.width);
        assert!(!stops.contains(&WindowTarget::SheetClose), "Esc puts the sheet away, the cell is no stop");
    }
}

#[test]
fn a_double_click_in_the_third_column_opens_the_entry_the_first_press_picked_though_the_grid_moved() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = grid_window(&device, 7, MODULES_HISTORY_SIZE);
    let at = centre(cell(&view, 5));
    let first = Instant::now();
    click_with(&mut view, at, PLAIN, first);
    assert_eq!(state(&view).sheet_key(), Some(5));
    draw(&device, &mut view);
    assert_ne!(view.hit_at(at), own(WindowTarget::Row(5)), "the entry is no longer under the pointer");
    let pressed = StartPointerEvent::Pressed { position: at, button: StartButton::Primary, modifiers: PLAIN, touch: false };
    let outcome = view.on_pointer(pressed, first + Duration::from_millis(200));
    assert_eq!(outcome.action, SettingsAction::ModulesHistory(HistoryAction::Edit(5)));
    // A press after the double-click time is an ordinary one.
    let mut later = grid_window(&device, 7, MODULES_HISTORY_SIZE);
    let there = centre(cell(&later, 5));
    click_with(&mut later, there, PLAIN, first);
    draw(&device, &mut later);
    let slow = StartPointerEvent::Pressed { position: at, button: StartButton::Primary, modifiers: PLAIN, touch: false };
    assert_eq!(later.on_pointer(slow, first + Duration::from_secs(2)).action, SettingsAction::None);
}

#[test]
fn a_double_click_where_the_first_press_moved_nothing_is_hit_tested_as_before() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = grid_window(&device, 7, MODULES_HISTORY_SIZE);
    click_on(&mut view, 7, PLAIN, Instant::now());
    draw(&device, &mut view);
    let at = centre(cell(&view, 6));
    let first = Instant::now() + Duration::from_secs(5);
    click_with(&mut view, at, PLAIN, first);
    assert_eq!(state(&view).sheet_key(), Some(6));
    draw(&device, &mut view);
    let action = click_with(&mut view, at, PLAIN, first + Duration::from_millis(200));
    assert_eq!(action, SettingsAction::ModulesHistory(HistoryAction::Edit(6)));
}
