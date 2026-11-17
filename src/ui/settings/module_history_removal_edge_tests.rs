//! The edges of removing in the history window: the strip's Remove takes the
//! selection alone and gives the focus to the list, so a second Enter never
//! removes again; a key's repeat, Space or Enter, never accepts a confirm;
//! a confirm closes when the window is sized or loses the foreground and
//! when the selection under it changes; Favourites offers no Clear; in the
//! smallest window the sheet's Remove and Delete stay whole; and Remove
//! narrowed to its cross has a tip with its words.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::SettingsView;
use super::module_history_pick_tests::{CONTROL, PLAIN, click_on, has, state_mut};
use super::module_history_window_tests::{SMALLEST, centre, click, draw, hit_of, own, plain, press, state, window_of};
use super::outcome::SettingsAction;
use super::target::Target;
use crate::config::BarStyle;
use crate::render::{LogicalSize, RenderDevice};
use crate::ui::module_history::sample_tests::{feed, many_shots, sample};
use crate::ui::module_history::{Asked, HistoryFilter, MODULES_HISTORY_SIZE, WindowTarget};
use crate::ui::start::{StartKey, StartKeyEvent, StartModifiers, StartPointerEvent};
use crate::ui::{ConverterTipOwner, HistoryAction, WindowItem};

fn deletable_shots(count: u64) -> Vec<WindowItem> {
    many_shots(count).into_iter().map(|item| WindowItem { deletable: true, ..item }).collect()
}

fn shots_window(device: &RenderDevice, tag: &str, items: Vec<WindowItem>, size: LogicalSize) -> SettingsView {
    let mut view = window_of(tag, BarStyle::Premium, size, items);
    state_mut(&mut view).select_filter(HistoryFilter::Screenshots);
    draw(device, &mut view);
    view
}

fn asked(view: &SettingsView) -> Option<Asked> {
    state(view).confirm().map(|confirm| confirm.asked.clone())
}

fn key(view: &mut SettingsView, key: StartKey, repeat: bool) -> SettingsAction {
    view.on_key(StartKeyEvent::Pressed { key, modifiers: StartModifiers::default(), repeat }, Instant::now()).action
}

/// Space as the keyboard sends it: the key down, then its character.
fn space(view: &mut SettingsView, repeat: bool) -> SettingsAction {
    key(view, StartKey::Select, repeat);
    view.on_key(StartKeyEvent::Character(' '), Instant::now()).action
}

/// Three shots selected, the delete's confirm open over them and armed,
/// the focus on its button that acts.
fn armed_bulk(device: &RenderDevice) -> SettingsView {
    let mut view = shots_window(device, "en", deletable_shots(5), MODULES_HISTORY_SIZE);
    let now = Instant::now();
    click_on(&mut view, 5, PLAIN, now);
    click_on(&mut view, 4, CONTROL, now + Duration::from_secs(1));
    draw(device, &mut view);
    let bulk = hit_of(&view, WindowTarget::StripDelete);
    click(&mut view, centre(bulk));
    assert_eq!(asked(&view), Some(Asked::DeleteMany(vec![5, 4])));
    state_mut(&mut view).age_confirm(Duration::from_secs(1));
    view.focus = own(WindowTarget::ConfirmGo);
    view
}

#[test]
fn the_strips_remove_takes_the_selection_alone_and_a_second_enter_removes_nothing() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = shots_window(&device, "en", many_shots(6), MODULES_HISTORY_SIZE);
    view.focus = own(WindowTarget::List);
    press(&mut view, StartKey::SelectAll, CONTROL);
    for unpicked in [1, 2, 3] {
        click_on(&mut view, unpicked, CONTROL, Instant::now() + Duration::from_secs(unpicked + 1));
    }
    state_mut(&mut view).set_cursor(Some(1));
    draw(&device, &mut view);
    view.focus = own(WindowTarget::ClearHistory);
    plain(&mut view, StartKey::Tab);
    assert_eq!(view.focus, own(WindowTarget::StripRemove));
    assert_eq!(plain(&mut view, StartKey::Enter), SettingsAction::ModulesHistory(HistoryAction::Remove(vec![6, 5, 4])), "the selection, not the cursor");
    assert_eq!(view.focus, own(WindowTarget::List), "the focus goes to the list");
    let again = plain(&mut view, StartKey::Enter);
    assert!(!matches!(again, SettingsAction::ModulesHistory(HistoryAction::Remove(_))), "the second Enter removes nothing: {again:?}");
}

#[test]
fn a_focus_left_on_a_control_that_went_moves_to_the_list() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = shots_window(&device, "en", many_shots(4), MODULES_HISTORY_SIZE);
    view.focus = own(WindowTarget::List);
    press(&mut view, StartKey::SelectAll, CONTROL);
    view.focus = own(WindowTarget::StripRemove);
    assert!(view.modules_set_feed(crate::ui::module_history::sample_tests::feed(many_shots(1))));
    assert_eq!(view.focus, own(WindowTarget::List), "the strip went with the selection");
}

#[test]
fn a_key_s_repeat_never_accepts_a_confirm_space_or_enter() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = armed_bulk(&device);
    assert_eq!(space(&mut view, true), SettingsAction::None, "Space held");
    assert_eq!(key(&mut view, StartKey::Enter, true), SettingsAction::None, "Enter held");
    assert!(asked(&view).is_some(), "still asking");
    assert_eq!(space(&mut view, false), SettingsAction::ModulesHistory(HistoryAction::Delete(vec![5, 4])), "a new press acts");
}

#[test]
fn a_confirm_closes_on_a_resize_on_losing_the_foreground_and_on_another_selection() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = armed_bulk(&device);
    view.set_size(SMALLEST);
    assert_eq!(asked(&view), None, "sized");
    assert_eq!(view.focus, own(WindowTarget::List), "its button went: the focus with it");
    let mut view = armed_bulk(&device);
    view.set_window_state(false, false);
    assert_eq!(asked(&view), None, "the foreground lost");
    let mut view = armed_bulk(&device);
    draw(&device, &mut view);
    click_on(&mut view, 3, CONTROL, Instant::now() + Duration::from_secs(5));
    assert_eq!(asked(&view), None, "another entry joined the selection");
}

#[test]
fn clear_with_a_search_takes_only_the_entries_it_shows_and_the_search_stays_over_the_empty_list() {
    let device = RenderDevice::new().expect("a render device");
    let items = sample();
    let mut view = window_of("en", BarStyle::Premium, MODULES_HISTORY_SIZE, items.clone());
    draw(&device, &mut view);
    let (all, _) = state_mut(&mut view).clear_subject();
    assert_eq!(all.len(), items.len(), "no search: every entry the filter lists, as before");
    state_mut(&mut view).edit_search(|edit| edit.insert("2026-11-08"));
    draw(&device, &mut view);
    let (mut subject, images) = state_mut(&mut view).clear_subject();
    subject.sort_unstable();
    assert_eq!((subject.as_slice(), images), (&[9, 11, 12][..], 0), "the two shots and the recording the search shows");
    let link = hit_of(&view, WindowTarget::ClearHistory);
    click(&mut view, centre(link));
    let Some(Asked::Clear { keys: mut asked_keys, .. }) = asked(&view) else { panic!("Clear asks") };
    asked_keys.sort_unstable();
    assert_eq!(asked_keys, subject, "it asks for the shown ones");
    draw(&device, &mut view);
    state_mut(&mut view).age_confirm(Duration::from_secs(1));
    let go = hit_of(&view, WindowTarget::ConfirmGo);
    let SettingsAction::ModulesHistory(HistoryAction::Clear(mut cleared)) = click(&mut view, centre(go)) else { panic!("Clear acts") };
    cleared.sort_unstable();
    assert_eq!(cleared, subject, "the keys that go are the shown ones and no other");
    let left: Vec<_> = items.into_iter().filter(|item| !cleared.contains(&item.row.key)).collect();
    assert!(view.modules_set_feed(feed(left)));
    draw(&device, &mut view);
    let state = state(&view);
    assert!(state.searching() && state.search.text() == "2026-11-08", "the search stays as typed");
    assert!(state.empty().is_some(), "and shows its empty state");
}

fn ask_clear(view: &mut SettingsView) -> bool {
    let state = state_mut(view);
    let (keys, images) = state.clear_subject();
    state.ask(Asked::Clear { keys, images }, false, Instant::now())
}

#[test]
fn a_confirm_never_comes_back_after_the_search_is_edited_and_a_fresh_ask_starts_unarmed() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = window_of("en", BarStyle::Premium, MODULES_HISTORY_SIZE, sample());
    draw(&device, &mut view);
    state_mut(&mut view).edit_search(|edit| edit.insert("2026-11-0"));
    assert!(ask_clear(&mut view));
    state_mut(&mut view).age_confirm(Duration::from_secs(1));
    state_mut(&mut view).edit_search(|edit| edit.insert("8"));
    state_mut(&mut view).edit_search(|edit| edit.backspace());
    assert!(state(&view).confirm().is_none(), "backing out to the same search does not bring it back");
    assert!(state_mut(&mut view).accept_confirm(Instant::now() + Duration::from_secs(5), false).is_none());
    assert!(ask_clear(&mut view));
    assert!(state_mut(&mut view).accept_confirm(Instant::now(), false).is_none(), "a fresh ask is not armed");
}

#[test]
fn a_search_that_shows_nothing_offers_no_clear_and_asks_nothing() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = window_of("en", BarStyle::Premium, MODULES_HISTORY_SIZE, sample());
    draw(&device, &mut view);
    assert!(state_mut(&mut view).offers_clear());
    state_mut(&mut view).edit_search(|edit| edit.insert("zzz"));
    draw(&device, &mut view);
    assert!(!state_mut(&mut view).offers_clear() && !has(&view, WindowTarget::ClearHistory));
    assert!(!ask_clear(&mut view), "nothing to ask");
}

#[test]
fn an_entry_arriving_under_an_open_clear_closes_it_and_a_filter_with_a_search_clears_what_both_show() {
    let device = RenderDevice::new().expect("a render device");
    let items = sample();
    let mut view = window_of("en", BarStyle::Premium, MODULES_HISTORY_SIZE, items.clone());
    state_mut(&mut view).select_filter(HistoryFilter::Screenshots);
    state_mut(&mut view).edit_search(|edit| edit.insert("2026-11-08"));
    draw(&device, &mut view);
    let (mut keys, _) = state_mut(&mut view).clear_subject();
    keys.sort_unstable();
    assert_eq!(keys, [9, 11], "the recording the search also shows is outside the filter");
    assert!(ask_clear(&mut view));
    let mut grown = items;
    let path = r"C:\Users\ana\Pictures\Screenshots\Screenshot 2026-11-08 235959.png";
    grown.push(crate::ui::module_history::sample_tests::shot(99, path, crate::ui::module_history::sample_tests::days_ago(1), 1));
    assert!(view.modules_set_feed(feed(grown)));
    assert!(state(&view).confirm().is_none(), "the set it asked for changed");
    assert!(state_mut(&mut view).accept_confirm(Instant::now() + Duration::from_secs(5), false).is_none());
}

#[test]
fn favourites_offers_no_clear() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = window_of("en", BarStyle::Premium, MODULES_HISTORY_SIZE, sample());
    state_mut(&mut view).select_filter(HistoryFilter::Favourites);
    draw(&device, &mut view);
    assert!(!has(&view, WindowTarget::ClearHistory));
    assert!(!view.modules_stops().contains(&WindowTarget::ClearHistory));
    let refused = view.activate(Target::ModulesHistory(WindowTarget::ClearHistory), Instant::now());
    assert_eq!((refused.action, asked(&view)), (SettingsAction::None, None));
    state_mut(&mut view).select_filter(HistoryFilter::Colours);
    draw(&device, &mut view);
    assert!(has(&view, WindowTarget::ClearHistory), "Colours does");
}

#[test]
fn in_the_smallest_window_the_sheets_remove_and_delete_stay_whole_and_answer() {
    let device = RenderDevice::new().expect("a render device");
    for tag in ["en", "fr"] {
        let mut view = shots_window(&device, tag, deletable_shots(3), SMALLEST);
        click_on(&mut view, 3, PLAIN, Instant::now());
        draw(&device, &mut view);
        let remove = hit_of(&view, WindowTarget::SheetRemove);
        let delete = hit_of(&view, WindowTarget::SheetDelete);
        assert_eq!((remove.height(), delete.height()), (28.0, 24.0), "{tag}: whole");
        assert!(delete.bottom <= SMALLEST.height - 8.0, "{tag}: Delete ends at {}", delete.bottom);
        assert_eq!(click(&mut view, centre(remove)), SettingsAction::ModulesHistory(HistoryAction::Remove(vec![3])), "{tag}");
        click(&mut view, centre(delete));
        draw(&device, &mut view);
        let go = hit_of(&view, WindowTarget::ConfirmGo);
        assert!(go.height() == 28.0 && go.bottom <= SMALLEST.height - 8.0, "{tag}: the confirm whole at {go:?}");
    }
}

#[test]
fn remove_narrowed_to_its_cross_has_a_tip_with_its_words() {
    let device = RenderDevice::new().expect("a render device");
    for (tag, bare) in [("en", false), ("fr", true)] {
        let mut view = shots_window(&device, tag, many_shots(3), SMALLEST);
        view.focus = own(WindowTarget::List);
        press(&mut view, StartKey::SelectAll, CONTROL);
        draw(&device, &mut view);
        view.set_window_state(true, false);
        let remove = hit_of(&view, WindowTarget::StripRemove);
        view.on_pointer(StartPointerEvent::Moved { position: centre(remove) }, Instant::now());
        let tip = view.modules_tip();
        assert_eq!(tip.as_ref().map(|tip| tip.owner), bare.then_some(ConverterTipOwner::HistoryRemove), "{tag} at {}", remove.width());
        if let Some(tip) = tip {
            assert_eq!(tip.words, ["Retirer"]);
        }
    }
}
