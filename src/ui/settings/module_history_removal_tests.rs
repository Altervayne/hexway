//! Removing and deleting in the history window as the settings view drives
//! them: Remove from the sheet, the strip, the menu and the Delete key; the
//! inline confirms of Delete file, Delete files and Clear history, which a
//! click or a key's repeat inside 400 ms never accepts and a list that
//! changes under them closes; Remove missing; the toast's Undo and the rest
//! that holds its count; and Esc and Tab over all of it.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::SettingsView;
use super::module_history_pick_tests::{CONTROL, PLAIN, click_on, has, right_click, state_mut};
use super::module_history_window_tests::{SMALLEST, centre, click, draw, hit_of, own, plain, press, state, window_hits, window_of};
use super::outcome::SettingsAction;
use super::target::Target;
use crate::config::BarStyle;
use crate::render::{LogicalSize, RenderDevice};
use crate::ui::module_history::sample_tests::{feed, many_shots, sample};
use crate::ui::module_history::{Asked, HistoryFilter, MODULES_HISTORY_SIZE, WindowTarget};
use crate::ui::start::{StartKey, StartKeyEvent, StartModifiers, StartPointerEvent};
use crate::ui::{HistoryAction, HistoryNotice, HistoryToast, WindowItem};

/// `count` shots of today whose files may all be deleted.
fn deletable_shots(count: u64) -> Vec<WindowItem> {
    many_shots(count).into_iter().map(|item| WindowItem { deletable: true, ..item }).collect()
}

/// The window at `size` on Screenshots holding `items`, drawn.
fn shots_window(device: &RenderDevice, items: Vec<WindowItem>, size: LogicalSize) -> SettingsView {
    let mut view = window_of("en", BarStyle::Premium, size, items);
    state_mut(&mut view).select_filter(HistoryFilter::Screenshots);
    draw(device, &mut view);
    view
}

fn act(action: HistoryAction) -> SettingsAction {
    SettingsAction::ModulesHistory(action)
}

/// Let the open confirm arm, as if its 400 ms had passed.
fn armed(view: &mut SettingsView) {
    state_mut(view).age_confirm(Duration::from_secs(1));
}

fn asked(view: &SettingsView) -> Option<Asked> {
    state(view).confirm().map(|confirm| confirm.asked.clone())
}

#[test]
fn remove_goes_out_at_once_from_the_sheet_the_strip_and_the_delete_key_and_never_from_the_search() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = shots_window(&device, many_shots(5), MODULES_HISTORY_SIZE);
    click_on(&mut view, 5, PLAIN, Instant::now());
    draw(&device, &mut view);
    let remove = hit_of(&view, WindowTarget::SheetRemove);
    assert_eq!(click(&mut view, centre(remove)), act(HistoryAction::Remove(vec![5])));
    assert_eq!(plain(&mut view, StartKey::Delete), act(HistoryAction::Remove(vec![5])), "the Delete key takes the selection");
    // The third column lies under the sheet: the second is clicked.
    click_on(&mut view, 4, CONTROL, Instant::now() + Duration::from_secs(1));
    draw(&device, &mut view);
    let strip = hit_of(&view, WindowTarget::StripRemove);
    assert_eq!(click(&mut view, centre(strip)), act(HistoryAction::Remove(vec![5, 4])), "in the order shown");
    let repeat = view.on_key(StartKeyEvent::Pressed { key: StartKey::Delete, modifiers: StartModifiers::default(), repeat: true }, Instant::now());
    assert_eq!(repeat.action, SettingsAction::None, "a key's repeat never removes");
    view.focus = own(WindowTarget::Search);
    state_mut(&mut view).select_none();
    assert_eq!(plain(&mut view, StartKey::Delete), SettingsAction::None, "in the search Delete edits the text");
}

#[test]
fn delete_file_asks_first_and_a_click_or_a_repeat_inside_its_arming_does_nothing() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = shots_window(&device, deletable_shots(5), MODULES_HISTORY_SIZE);
    click_on(&mut view, 4, PLAIN, Instant::now());
    draw(&device, &mut view);
    let link = hit_of(&view, WindowTarget::SheetDelete);
    let opened = Instant::now();
    assert_eq!(click(&mut view, centre(link)), SettingsAction::None);
    assert_eq!(asked(&view), Some(Asked::Delete(4)));
    assert_eq!(view.focus, own(WindowTarget::ConfirmCancel), "the focus opens on the safe answer");
    draw(&device, &mut view);
    let go = hit_of(&view, WindowTarget::ConfirmGo);
    let early = view.activate(Target::ModulesHistory(WindowTarget::ConfirmGo), opened + Duration::from_millis(399));
    assert_eq!(early.action, SettingsAction::None, "a click that began inside 400 ms does nothing");
    assert!(asked(&view).is_some(), "and the confirm stays");
    armed(&mut view);
    view.focus = own(WindowTarget::ConfirmGo);
    let repeat = view.on_key(StartKeyEvent::Pressed { key: StartKey::Enter, modifiers: StartModifiers::default(), repeat: true }, Instant::now());
    assert_eq!(repeat.action, SettingsAction::None, "a held Enter's repeat never accepts");
    assert!(!view.modules_arming());
    assert_eq!(click(&mut view, centre(go)), act(HistoryAction::Delete(vec![4])), "armed: it acts");
    assert!(asked(&view).is_none() && view.focus == own(WindowTarget::List));
}

#[test]
fn delete_file_from_the_menu_by_its_keys_waits_for_that_enter_to_come_up() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = shots_window(&device, deletable_shots(3), MODULES_HISTORY_SIZE);
    view.focus = own(WindowTarget::List);
    state_mut(&mut view).set_cursor(Some(2));
    plain(&mut view, StartKey::ContextMenu);
    draw(&device, &mut view);
    assert!(has(&view, WindowTarget::MenuItem(5)), "Edit, Open, Show in folder, Copy, Remove, Delete file");
    for _ in 0..5 {
        plain(&mut view, StartKey::Down);
    }
    assert_eq!(plain(&mut view, StartKey::Enter), SettingsAction::None);
    assert_eq!(asked(&view), Some(Asked::Delete(2)), "the sheet of that entry asks");
    assert_eq!(state(&view).sheet_key(), Some(2));
    armed(&mut view);
    view.focus = own(WindowTarget::ConfirmGo);
    assert_eq!(plain(&mut view, StartKey::Enter), SettingsAction::None, "the Enter that opened it is still down");
    view.on_key(StartKeyEvent::Released(StartKey::Enter), Instant::now());
    assert_eq!(plain(&mut view, StartKey::Enter), act(HistoryAction::Delete(vec![2])), "up, then down again: it acts");
}

#[test]
fn the_menu_offers_remove_to_every_entry_and_delete_file_only_to_a_file_that_may_go() {
    let device = RenderDevice::new().expect("a render device");
    let mut items = many_shots(3);
    items[0].deletable = true;
    let mut view = shots_window(&device, items, MODULES_HISTORY_SIZE);
    let on = |view: &mut SettingsView, key: u64| {
        draw(&device, view);
        let at = centre(hit_of(view, WindowTarget::Row(key)));
        right_click(view, at);
        draw(&device, view);
        (0..7).filter(|index| has(view, WindowTarget::MenuItem(*index))).count()
    };
    assert_eq!(on(&mut view, 3), 6, "a file that may go: Delete file too");
    plain(&mut view, StartKey::Escape);
    assert_eq!(on(&mut view, 2), 5, "another: Remove, no Delete file");
    let remove = hit_of(&view, WindowTarget::MenuItem(4));
    assert_eq!(click(&mut view, centre(remove)), act(HistoryAction::Remove(vec![2])));
}

#[test]
fn delete_files_counts_only_the_selected_files_that_may_go_and_a_change_of_the_list_closes_it() {
    let device = RenderDevice::new().expect("a render device");
    let mut items = deletable_shots(4);
    items[1].deletable = false;
    let mut view = shots_window(&device, items.clone(), MODULES_HISTORY_SIZE);
    let now = Instant::now();
    click_on(&mut view, 4, PLAIN, now);
    click_on(&mut view, 3, CONTROL, now + Duration::from_secs(1));
    click_on(&mut view, 2, CONTROL, now + Duration::from_secs(2));
    draw(&device, &mut view);
    let bulk = hit_of(&view, WindowTarget::StripDelete);
    click(&mut view, centre(bulk));
    assert_eq!(asked(&view), Some(Asked::DeleteMany(vec![4, 2])), "3's file may not go: two files");
    draw(&device, &mut view);
    assert!(has(&view, WindowTarget::ConfirmGo) && !has(&view, WindowTarget::StripRemove), "the strip is the confirm");
    items[0].deletable = false;
    assert!(view.modules_set_feed(feed(items)));
    assert_eq!(asked(&view), None, "4's file changed: the count moved and the confirm closed");
    draw(&device, &mut view);
    assert!(has(&view, WindowTarget::StripRemove));
}

#[test]
fn clear_asks_for_the_filter_s_entries_and_an_entry_added_meanwhile_closes_it() {
    let device = RenderDevice::new().expect("a render device");
    let mut items = sample();
    let kept_image = items.iter_mut().find(|item| item.row.key == 8).expect("a screenshot");
    kept_image.kept_image = true;
    let mut view = window_of("en", BarStyle::Premium, MODULES_HISTORY_SIZE, items.clone());
    state_mut(&mut view).select_filter(HistoryFilter::Screenshots);
    draw(&device, &mut view);
    let link = hit_of(&view, WindowTarget::ClearHistory);
    click(&mut view, centre(link));
    let Some(Asked::Clear { keys, images }) = asked(&view) else { panic!("Clear asks") };
    assert_eq!((keys.len(), images), (8, 1), "the eight screenshots, one of them a clipboard-only image");
    draw(&device, &mut view);
    assert!(!has(&view, WindowTarget::ClearHistory), "the confirm takes the link's place");
    armed(&mut view);
    let go = hit_of(&view, WindowTarget::ConfirmGo);
    assert_eq!(click(&mut view, centre(go)), act(HistoryAction::Clear(keys)));
    assert_eq!(view.focus, own(WindowTarget::ClearHistory));

    draw(&device, &mut view);
    click(&mut view, centre(link));
    assert!(asked(&view).is_some());
    let mut grown = many_shots(1).into_iter().map(|item| WindowItem { row: crate::ui::HistoryRow { key: 99, ..item.row }, ..item }).collect::<Vec<_>>();
    grown.extend(items);
    assert!(view.modules_set_feed(feed(grown)));
    assert_eq!(asked(&view), None, "a capture made meanwhile: the count moved, so it asks again");
}

#[test]
fn remove_missing_shows_only_while_a_file_is_missing_and_takes_every_one_whatever_the_filter() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = window("en");
    draw(&device, &mut view);
    assert!(!has(&view, WindowTarget::RemoveMissing) && has(&view, WindowTarget::ClearHistory));
    let mut items = sample();
    for item in items.iter_mut().filter(|item| [9, 12].contains(&item.row.key)) {
        item.missing = true;
    }
    view.modules_set_feed(feed(items));
    state_mut(&mut view).select_filter(HistoryFilter::Measures);
    draw(&device, &mut view);
    let link = hit_of(&view, WindowTarget::RemoveMissing);
    assert_eq!(click(&mut view, centre(link)), act(HistoryAction::RemoveMissing(vec![9, 12])), "a screenshot and a recording, from Measures");
}

#[test]
fn the_toast_offers_undo_holds_its_count_under_the_pointer_and_esc_closes_a_confirm_first() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = shots_window(&device, deletable_shots(3), MODULES_HISTORY_SIZE);
    assert!(view.modules_set_toast(HistoryToast { removed: Some((3, 0.5)), notices: vec![HistoryNotice::NotDeleted(1)] }));
    draw(&device, &mut view);
    let undo = hit_of(&view, WindowTarget::Undo);
    let toast = hit_of(&view, WindowTarget::Toast);
    assert!(undo.bottom <= MODULES_HISTORY_SIZE.height - 12.0 && toast.left > 193.0);
    view.on_pointer(StartPointerEvent::Moved { position: centre(toast) }, Instant::now());
    assert!(view.modules_toast_rested(), "the pointer on the toast holds its count");
    assert_eq!(click(&mut view, centre(undo)), act(HistoryAction::Undo));
    assert_eq!(view.modules_stops().last(), Some(&WindowTarget::Undo), "Undo is the last stop while it shows");

    click_on(&mut view, 3, PLAIN, Instant::now());
    draw(&device, &mut view);
    let link = centre(hit_of(&view, WindowTarget::SheetDelete));
    click(&mut view, link);
    assert!(asked(&view).is_some());
    plain(&mut view, StartKey::Escape);
    assert!(asked(&view).is_none() && state(&view).sheet_key() == Some(3), "the confirm first, the sheet stays");
}

#[test]
fn tab_walks_the_rail_s_links_and_an_open_confirm_and_every_control_stays_inside_the_window() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = window_of("en", BarStyle::Premium, MODULES_HISTORY_SIZE, sample());
    draw(&device, &mut view);
    assert_eq!(view.modules_stops()[..3], [WindowTarget::Rail, WindowTarget::ClearHistory, WindowTarget::Search]);
    view.focus = own(WindowTarget::ClearHistory);
    plain(&mut view, StartKey::Enter);
    assert_eq!(view.modules_stops()[..4], [WindowTarget::Rail, WindowTarget::ConfirmGo, WindowTarget::ConfirmCancel, WindowTarget::Search]);
    for tag in ["en", "fr"] {
        for style in [BarStyle::Premium, BarStyle::Console] {
            for size in [MODULES_HISTORY_SIZE, SMALLEST] {
                let mut items = deletable_shots(4);
                items[2].kept_image = true;
                let mut view = window_of(tag, style, size, items);
                state_mut(&mut view).select_filter(HistoryFilter::Screenshots);
                view.modules_set_toast(HistoryToast { removed: Some((12, 1.0)), notices: vec![HistoryNotice::Recycled(2), HistoryNotice::NotDeleted(3)] });
                draw(&device, &mut view);
                click_on(&mut view, 4, PLAIN, Instant::now());
                draw(&device, &mut view);
                if has(&view, WindowTarget::SheetDelete) {
                    let link = centre(hit_of(&view, WindowTarget::SheetDelete));
                    click(&mut view, link);
                }
                let here = format!("{tag} {style:?} {size:?}");
                let inside = |view: &mut SettingsView, what: &str| {
                    draw(&device, view);
                    for (bounds, target) in window_hits(view) {
                        let inside = bounds.left >= 0.0 && bounds.right <= size.width && bounds.top >= 40.0 && bounds.bottom <= size.height;
                        assert!(inside, "{here} {what}: {target:?} at {bounds:?}");
                    }
                };
                inside(&mut view, "the sheet's confirm");
                view.focus = own(WindowTarget::ClearHistory);
                plain(&mut view, StartKey::Enter);
                assert!(matches!(asked(&view), Some(Asked::Clear { .. })), "{here}");
                inside(&mut view, "the rail's confirm");
                press(&mut view, StartKey::Escape, StartModifiers::default());
            }
        }
    }
}

fn window(tag: &str) -> SettingsView {
    super::module_history_window_tests::window(tag, BarStyle::Premium)
}
