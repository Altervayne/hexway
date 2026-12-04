//! The detail sheet and the context menu of the history window as the
//! settings view drives them: the sheet that follows one selected entry and
//! never moves a cell, the dimming under it in a narrow window, its buttons,
//! the menu by the secondary click and the menu key, Esc peeling menu, sheet,
//! selection, search and window in that order, and a list that changes under
//! all of it. The picks, the toggle and the grid's arrows are in
//! `module_history_pick_tests`.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::SettingsView;
use super::module_history_pick_tests::{CONTROL, PLAIN, cell, click_on, grid_window, has, right_click, state_mut};
use super::module_history_window_tests::{SMALLEST, centre, click, draw, hit_of, own, plain, press, state, type_text, window, window_hits, window_of};
use crate::ui::start::StartModifiers;
use super::outcome::{CaptionCommand, SettingsAction};
use super::target::Target;
use crate::config::BarStyle;
use crate::render::{LogicalPoint, LogicalRect, LogicalSize, RenderDevice};
use crate::ui::module_history::sample_tests::{feed, many_shots, sample};
use crate::ui::module_history::{HistoryFilter, MODULES_HISTORY_SIZE, WindowTarget};
use crate::ui::start::{StartKey, StartPointerEvent};
use crate::ui::{HistoryAction, RowAct, RowAction};

/// A window just under the width the sheet docks from.
const OVERLAID: LogicalSize = LogicalSize { width: 830.0, height: 600.0 };

#[test]
fn a_sheet_lying_over_the_list_moves_no_cell_and_a_cell_it_covers_slides_clear_of_it() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = grid_window(&device, 7, OVERLAID);
    let before: Vec<(u64, LogicalRect)> = (1..=7).map(|key| (key, cell(&view, key))).collect();
    assert_eq!(before[6].1.left, 201.0, "newest first: key 7 is the first cell, 8 in from the list");
    click_on(&mut view, 7, PLAIN, Instant::now());
    draw(&device, &mut view);
    assert_eq!(state(&view).sheet_key(), Some(7));
    assert!(has(&view, WindowTarget::SheetAct(RowAct::Edit)));
    for (key, rect) in &before {
        assert_eq!(cell(&view, *key), *rect, "cell {key} stayed where it was");
    }

    // Key 5 is in the third column, which the sheet (left edge 550) covers.
    let mut view = grid_window(&device, 7, OVERLAID);
    let covered = cell(&view, 5);
    assert!(covered.right > 550.0, "the third column lies under where the sheet will be");
    click_on(&mut view, 5, PLAIN, Instant::now());
    draw(&device, &mut view);
    assert_eq!(state(&view).sheet_key(), Some(5));
    let slid = cell(&view, 5);
    assert!(slid.right + 8.0 <= 550.0, "the selected cell ends {} short of the sheet's edge", 550.0 - slid.right);
    assert!(slid.left < covered.left, "it slid left");
    click_on(&mut view, 5, PLAIN, Instant::now() + Duration::from_secs(2));
    assert_eq!(state(&view).selection_len(), 1, "it is still there to be clicked");
}

#[test]
fn a_window_under_838_dims_what_the_sheet_covers_and_a_click_on_the_dimming_puts_it_away() {
    let device = RenderDevice::new().expect("a render device");
    let mut wide = grid_window(&device, 7, MODULES_HISTORY_SIZE);
    click_on(&mut wide, 7, PLAIN, Instant::now());
    draw(&device, &mut wide);
    assert!(!has(&wide, WindowTarget::Scrim), "880 wide: nothing dimmed");

    let mut narrow = grid_window(&device, 7, SMALLEST);
    click_on(&mut narrow, 7, PLAIN, Instant::now());
    draw(&device, &mut narrow);
    assert!(has(&narrow, WindowTarget::Scrim), "640 wide: dimmed");
    let outside_the_sheet = LogicalPoint { x: 200.0, y: 300.0 };
    assert_eq!(narrow.hit_at(outside_the_sheet), own(WindowTarget::Scrim));
    click(&mut narrow, outside_the_sheet);
    assert_eq!(state(&narrow).sheet_key(), None, "the sheet is put away");
    assert_eq!(state(&narrow).selection_len(), 1, "the entry stays selected");
}

#[test]
fn escape_puts_away_the_menu_then_the_sheet_then_the_selection_then_the_search_then_the_window() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = grid_window(&device, 7, MODULES_HISTORY_SIZE);
    click_on(&mut view, 7, PLAIN, Instant::now());
    draw(&device, &mut view);
    let six = centre(cell(&view, 6));
    right_click(&mut view, six);
    assert!(state(&view).menu().is_some(), "the menu opens on the cell under the pointer");
    assert_eq!(state(&view).selection_len(), 1, "a secondary click selects nothing");
    assert_eq!(plain(&mut view, StartKey::Escape), SettingsAction::None);
    assert!(state(&view).menu().is_none() && state(&view).sheet_key() == Some(7), "the menu first");
    plain(&mut view, StartKey::Escape);
    assert!(state(&view).sheet_key().is_none() && state(&view).selection_len() == 1, "then the sheet");
    plain(&mut view, StartKey::Escape);
    assert_eq!(state(&view).selection_len(), 0, "then the selection");
    type_text(&mut view, "00");
    plain(&mut view, StartKey::Escape);
    assert_eq!(state(&view).search.text(), "", "then the search");
    assert_eq!(plain(&mut view, StartKey::Escape), SettingsAction::Caption(CaptionCommand::Close), "then the window");
}

#[test]
fn the_menu_offers_what_each_entry_can_do_and_dims_what_its_file_cannot() {
    let device = RenderDevice::new().expect("a render device");
    let mut items = sample();
    let gone = items.iter_mut().find(|item| item.row.key == 9).expect("a screenshot");
    gone.row.actions.iter_mut().for_each(|action| action.enabled = false);
    gone.row.primary = gone.row.primary.map(|primary| RowAction { enabled: false, ..primary });
    gone.row.open = gone.row.open.map(|open| RowAction { enabled: false, ..open });
    let mut view = window_of("en", BarStyle::Premium, MODULES_HISTORY_SIZE, items);
    draw(&device, &mut view);
    let count = |view: &SettingsView| (0..7).filter(|index| has(view, WindowTarget::MenuItem(*index))).count();
    let open_on = |view: &mut SettingsView, key: u64| {
        draw(&device, view);
        let at = centre(hit_of(view, WindowTarget::Row(key)));
        right_click(view, at);
        draw(&device, view);
    };
    open_on(&mut view, 1);
    assert_eq!(count(&view), 5, "a screenshot: Edit, Open, Show in folder, Copy, then Remove from history");
    let copy = hit_of(&view, WindowTarget::MenuItem(3));
    assert_eq!(click(&mut view, centre(copy)), SettingsAction::ModulesHistory(HistoryAction::Copy(1)));
    assert!(state(&view).menu().is_none(), "choosing closes the menu");
    open_on(&mut view, 2);
    let file = hit_of(&view, WindowTarget::MenuItem(3));
    assert_eq!(click(&mut view, centre(file)), SettingsAction::ModulesHistory(HistoryAction::CopyFile(2)), "a recording: Open, Edit, Show in folder, then Copy its file");
    open_on(&mut view, 3);
    assert_eq!(count(&view), 1, "text: Remove from history alone");
    plain(&mut view, StartKey::Escape);
    open_on(&mut view, 4);
    assert_eq!(count(&view), 2, "a colour: Copy, then Remove");
    plain(&mut view, StartKey::Escape);
    open_on(&mut view, 9);
    assert!(state(&view).menu().is_some() && count(&view) == 1, "a file that is gone: its items show dimmed, Remove answers");
    let away = LogicalPoint { x: 300.0, y: 300.0 };
    assert_eq!(view.hit_at(away), own(WindowTarget::MenuAway));
    assert_eq!(click(&mut view, away), SettingsAction::None);
    assert!(state(&view).menu().is_none(), "a click outside only closes it");
}

#[test]
fn the_menu_key_opens_the_menu_on_the_entry_the_keys_are_on_and_the_arrows_and_enter_run_an_item() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = window("en", BarStyle::Premium);
    draw(&device, &mut view);
    view.focus = own(WindowTarget::List);
    plain(&mut view, StartKey::Down);
    plain(&mut view, StartKey::ContextMenu);
    assert_eq!(state(&view).menu().map(|menu| menu.key), Some(1));
    draw(&device, &mut view);
    assert!(has(&view, WindowTarget::MenuItem(0)));
    plain(&mut view, StartKey::Down);
    plain(&mut view, StartKey::Down);
    assert_eq!(plain(&mut view, StartKey::Enter), SettingsAction::ModulesHistory(HistoryAction::ShowInFolder(1)), "Edit, Open, then Show in folder");
    assert!(state(&view).menu().is_none());
    plain(&mut view, StartKey::ContextMenu);
    assert!(state(&view).menu().is_some());
    type_text(&mut view, "zz");
    assert_eq!(state(&view).search.text(), "", "an open menu takes every key");
    view.on_pointer(StartPointerEvent::Wheel { delta: -120, control: false }, Instant::now());
    assert!(state(&view).menu().is_none(), "the wheel closes it");
}

#[test]
fn a_stills_edit_button_is_split_and_its_chevron_opens_a_menu_holding_open_by_pointer_and_by_alt_down() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = grid_window(&device, 7, MODULES_HISTORY_SIZE);
    click_on(&mut view, 7, PLAIN, Instant::now());
    draw(&device, &mut view);
    let edit = hit_of(&view, WindowTarget::SheetAct(RowAct::Edit));
    let more = hit_of(&view, WindowTarget::SheetMore);
    assert_eq!((more.width(), edit.right, edit.top, edit.bottom), (32.0, more.left, more.top, more.bottom), "one button, two halves that meet");
    assert_eq!(click(&mut view, centre(more)), SettingsAction::None);
    assert!(state(&view).menu().is_some(), "the chevron opens the menu");
    draw(&device, &mut view);
    assert!(has(&view, WindowTarget::MenuItem(0)) && !has(&view, WindowTarget::MenuItem(1)), "Open alone");
    let open = hit_of(&view, WindowTarget::MenuItem(0));
    assert!(open.top >= more.bottom, "the menu hangs under the button");
    assert_eq!(click(&mut view, centre(open)), SettingsAction::ModulesHistory(HistoryAction::Open(7)));
    assert!(state(&view).menu().is_none());
    view.focus = own(WindowTarget::List);
    state_mut(&mut view).set_cursor(Some(7));
    let alt = StartModifiers { alt: true, ..StartModifiers::default() };
    press(&mut view, StartKey::Down, alt);
    assert!(state(&view).menu().is_some(), "Alt+Down opens it from the keyboard");
    assert_eq!(plain(&mut view, StartKey::Enter), SettingsAction::ModulesHistory(HistoryAction::Open(7)), "its key is on Open");
    let mut recording = window("en", BarStyle::Premium);
    draw(&device, &mut recording);
    click_on(&mut recording, 2, PLAIN, Instant::now());
    draw(&device, &mut recording);
    assert!(!has(&recording, WindowTarget::SheetMore), "a recording keeps its plain Open");
}

#[test]
fn the_sheets_buttons_act_on_its_entry_and_a_stale_one_acts_on_nothing() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = grid_window(&device, 7, MODULES_HISTORY_SIZE);
    click_on(&mut view, 7, PLAIN, Instant::now());
    draw(&device, &mut view);
    let edit = hit_of(&view, WindowTarget::SheetAct(RowAct::Edit));
    assert_eq!(click(&mut view, centre(edit)), SettingsAction::ModulesHistory(HistoryAction::Edit(7)), "a screenshot's lead is Edit");
    let show = hit_of(&view, WindowTarget::SheetAct(RowAct::ShowInFolder));
    assert_eq!(click(&mut view, centre(show)), SettingsAction::ModulesHistory(HistoryAction::ShowInFolder(7)));
    let copy = hit_of(&view, WindowTarget::SheetAct(RowAct::CopyImage));
    assert_eq!(click(&mut view, centre(copy)), SettingsAction::ModulesHistory(HistoryAction::Copy(7)));
    let plate = hit_of(&view, WindowTarget::Sheet);
    assert_eq!(click(&mut view, LogicalPoint { x: plate.left + 4.0, y: plate.top + 4.0 }), SettingsAction::None, "the plate answers nothing");
    assert_eq!(state(&view).selection_len(), 1, "and keeps what is under it from answering");
    // The entry went from the list while its button was still drawn.
    let items: Vec<_> = many_shots(7).into_iter().filter(|item| item.row.key != 7).collect();
    assert!(view.modules_set_feed(feed(items)));
    let stale = view.activate(Target::ModulesHistory(WindowTarget::SheetAct(RowAct::Open)), Instant::now());
    assert_eq!(stale.action, SettingsAction::None);
}

#[test]
fn a_list_that_changes_drops_the_keys_it_no_longer_holds_and_closes_a_menu_or_sheet_of_one_that_went() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = grid_window(&device, 6, MODULES_HISTORY_SIZE);
    let now = Instant::now();
    click_on(&mut view, 6, PLAIN, now);
    click_on(&mut view, 4, CONTROL, now + Duration::from_secs(1));
    click_on(&mut view, 2, CONTROL, now + Duration::from_secs(2));
    let three = centre(cell(&view, 3));
    right_click(&mut view, three);
    assert_eq!((state(&view).selection_len(), state(&view).menu().map(|menu| menu.key)), (3, Some(3)));
    let kept: Vec<_> = many_shots(6).into_iter().filter(|item| item.row.key != 4 && item.row.key != 3).collect();
    assert!(view.modules_set_feed(feed(kept)));
    assert_eq!(state(&view).selection_len(), 2, "4 went from the selection");
    assert!(state(&view).menu().is_none(), "the menu's entry went: it closes");

    let mut view = grid_window(&device, 6, MODULES_HISTORY_SIZE);
    click_on(&mut view, 5, PLAIN, now);
    assert_eq!(state(&view).sheet_key(), Some(5));
    let kept: Vec<_> = many_shots(6).into_iter().filter(|item| item.row.key != 5).collect();
    assert!(view.modules_set_feed(feed(kept)));
    assert_eq!((state(&view).sheet_key(), state(&view).selection_len()), (None, 0), "the sheet's entry went");
}

#[test]
fn every_control_of_the_sheet_and_the_menu_lies_inside_the_window_in_both_languages_styles_and_sizes() {
    let device = RenderDevice::new().expect("a render device");
    for tag in ["en", "fr"] {
        for style in [BarStyle::Premium, BarStyle::Console] {
            for size in [MODULES_HISTORY_SIZE, SMALLEST] {
                for picked in [HistoryFilter::Screenshots, HistoryFilter::Recordings, HistoryFilter::Measures, HistoryFilter::Text] {
                    let mut view = window_of(tag, style, size, sample());
                    state_mut(&mut view).select_filter(picked);
                    draw(&device, &mut view);
                    let first = view.modules_on_screen()[0];
                    click_on(&mut view, first, PLAIN, Instant::now());
                    draw(&device, &mut view);
                    let here = format!("{tag} {style:?} {size:?} {picked:?}");
                    assert_eq!(state(&view).sheet_key(), Some(first), "{here}");
                    view.focus = own(WindowTarget::List);
                    state_mut(&mut view).set_cursor(Some(first));
                    plain(&mut view, StartKey::ContextMenu);
                    draw(&device, &mut view);
                    for (bounds, target) in window_hits(&view) {
                        let inside = bounds.left >= 0.0 && bounds.right <= size.width && bounds.top >= 40.0 && bounds.bottom <= size.height;
                        assert!(inside, "{here} {target:?} at {bounds:?}");
                    }
                    plain(&mut view, StartKey::Escape);
                    draw(&device, &mut view);
                    if matches!(picked, HistoryFilter::Screenshots | HistoryFilter::Recordings) {
                        let lead = if picked == HistoryFilter::Screenshots { RowAct::Edit } else { RowAct::Open };
                        for act in [lead, RowAct::ShowInFolder] {
                            let found = window_hits(&view).into_iter().find(|(_, target)| *target == WindowTarget::SheetAct(act));
                            let bounds = found.expect("a sheet button").0;
                            assert!(bounds.bottom <= size.height - 8.0, "{here}: the {act:?} button ends at {} of {}", bounds.bottom, size.height);
                        }
                    }
                }
            }
        }
    }
}
