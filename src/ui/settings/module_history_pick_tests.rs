//! The picks of the history window as the settings view drives them: the
//! view toggle where there is a grid, the grid's cells and the arrows over
//! them, a click, a Ctrl click, a Shift click, a double click and Ctrl+A, the
//! strip over a selection, and Tab over all of it. The detail sheet, the
//! context menu and Esc are in `module_history_sheet_tests`.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::SettingsView;
use super::module_history_window_tests::{centre, click, draw, hit_of, own, plain, press, state, type_text, window, window_hits, window_of};
use super::outcome::SettingsAction;
use crate::config::BarStyle;
use crate::locale::Catalog;
use crate::render::{LogicalPoint, LogicalRect, LogicalSize, RenderDevice};
use crate::ui::module_history::sample_tests::{many_shots, sample};
use crate::ui::module_history::{HistoryFilter, HistoryView, HistoryWindowState, MODULES_HISTORY_SIZE, ThumbBox, WindowTarget};
use crate::ui::start::{StartButton, StartKey, StartKeyEvent, StartModifiers, StartPointerEvent};
use crate::ui::{ConverterTipOwner, HistoryAction};

pub(super) const CONTROL: StartModifiers = StartModifiers { shift: false, control: true, alt: false };
pub(super) const SHIFT: StartModifiers = StartModifiers { shift: true, control: false, alt: false };
pub(super) const PLAIN: StartModifiers = StartModifiers { shift: false, control: false, alt: false };

pub(super) fn click_with(view: &mut SettingsView, at: LogicalPoint, modifiers: StartModifiers, now: Instant) -> SettingsAction {
    view.on_pointer(StartPointerEvent::Moved { position: at }, now);
    view.on_pointer(StartPointerEvent::Pressed { position: at, button: StartButton::Primary, modifiers, touch: false }, now);
    view.on_pointer(StartPointerEvent::Released { position: at, button: StartButton::Primary, modifiers }, now).action
}

/// A click on the row or cell of `key`, where it was last drawn.
pub(super) fn click_on(view: &mut SettingsView, key: u64, modifiers: StartModifiers, now: Instant) -> SettingsAction {
    let at = centre(cell(view, key));
    click_with(view, at, modifiers, now)
}

pub(super) fn right_click(view: &mut SettingsView, at: LogicalPoint) {
    let now = Instant::now();
    view.on_pointer(StartPointerEvent::Moved { position: at }, now);
    view.on_pointer(StartPointerEvent::Released { position: at, button: StartButton::Secondary, modifiers: PLAIN }, now);
}

/// The window at `size` on Screenshots holding `count` shots of today, drawn.
pub(super) fn grid_window(device: &RenderDevice, count: u64, size: LogicalSize) -> SettingsView {
    let mut view = window_of("en", BarStyle::Premium, size, many_shots(count));
    state_mut(&mut view).select_filter(HistoryFilter::Screenshots);
    draw(device, &mut view);
    view
}

pub(super) fn state_mut(view: &mut SettingsView) -> &mut HistoryWindowState {
    view.modules.as_mut().expect("a window")
}

pub(super) fn cell(view: &SettingsView, key: u64) -> LogicalRect {
    hit_of(view, WindowTarget::Row(key))
}

pub(super) fn has(view: &SettingsView, target: WindowTarget) -> bool {
    window_hits(view).iter().any(|(_, hit)| *hit == target)
}

#[test]
fn the_toggle_shows_only_under_the_picture_filters_and_a_choice_swaps_grid_and_list() {
    let device = RenderDevice::new().expect("a render device");
    for tag in ["en", "fr"] {
        let mut view = window_of(tag, BarStyle::Premium, MODULES_HISTORY_SIZE, sample());
        draw(&device, &mut view);
        assert!(!has(&view, WindowTarget::Toggle), "{tag}: no toggle under All");
        for (picked, shown) in [
            (HistoryFilter::Screenshots, true),
            (HistoryFilter::Recordings, true),
            (HistoryFilter::Text, false),
            (HistoryFilter::Colours, false),
            (HistoryFilter::Favourites, false),
            (HistoryFilter::Measures, false),
        ] {
            state_mut(&mut view).select_filter(picked);
            draw(&device, &mut view);
            assert_eq!(has(&view, WindowTarget::ViewChoice(HistoryView::Grid)), shown, "{tag} {picked:?}");
            assert_eq!(state(&view).is_grid(), shown, "{tag} {picked:?}: a grid only where there is a toggle");
        }
        state_mut(&mut view).select_filter(HistoryFilter::Screenshots);
        draw(&device, &mut view);
        assert_eq!(view.modules_thumb_box(), ThumbBox::Cell, "{tag}");
        let list = hit_of(&view, WindowTarget::ViewChoice(HistoryView::List));
        view.on_pointer(StartPointerEvent::Moved { position: centre(list) }, Instant::now());
        let tip = view.modules_tip().expect("the list segment's tip");
        assert_eq!(tip.owner, ConverterTipOwner::HistoryView(HistoryView::List), "{tag}");
        let word = Catalog::bundled(tag).expect("bundled").text(crate::ui::copy::HISTORY_VIEW_LIST).to_owned();
        assert_eq!(tip.words, [word], "{tag}");
        click(&mut view, centre(list));
        assert_eq!(view.modules_view(), HistoryView::List, "{tag}");
        assert_eq!(view.focus, own(WindowTarget::Toggle), "{tag}: the focus rests on the toggle");
        draw(&device, &mut view);
        assert_eq!(view.modules_thumb_box(), ThumbBox::Row, "{tag}: a list draws row wells");
        assert!(has(&view, WindowTarget::ViewChoice(HistoryView::Grid)), "{tag}: the toggle stays");
        view.on_key(StartKeyEvent::Character(' '), Instant::now());
        assert_eq!(view.modules_view(), HistoryView::Grid, "{tag}: Space on the toggle flips it");
    }
}

#[test]
fn the_view_chosen_is_the_one_the_window_is_asked_to_open_in() {
    let mut view = window("en", BarStyle::Premium);
    assert_eq!(view.modules_view(), HistoryView::Grid);
    view.modules_set_view(HistoryView::List);
    assert_eq!(view.modules_view(), HistoryView::List);
    state_mut(&mut view).select_filter(HistoryFilter::Screenshots);
    assert!(!state(&view).is_grid(), "a list under Screenshots too");
}

#[test]
fn a_click_ctrl_click_and_shift_click_select_and_two_or_more_replace_the_strip() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = grid_window(&device, 7, MODULES_HISTORY_SIZE);
    let now = Instant::now();
    click_on(&mut view, 7, PLAIN, now);
    draw(&device, &mut view);
    assert!(has(&view, WindowTarget::Search) && !has(&view, WindowTarget::SelectNone), "one selected: the strip is the top strip");
    click_on(&mut view, 6, CONTROL, now + Duration::from_secs(1));
    assert_eq!(state(&view).selection_len(), 2);
    assert_eq!(state(&view).sheet_key(), None, "two selected: no sheet");
    draw(&device, &mut view);
    assert!(has(&view, WindowTarget::SelectNone) && !has(&view, WindowTarget::Search) && !has(&view, WindowTarget::Sort), "the selection's strip replaces the top strip");
    assert!(state(&view).is_selected(7) && state(&view).is_selected(6));
    click_on(&mut view, 4, SHIFT, now + Duration::from_secs(2));
    assert_eq!(state(&view).selection_len(), 3, "the run from the Ctrl click's 6 to 4, 5 between");
    assert!(state(&view).is_selected(5) && !state(&view).is_selected(7), "a Shift click replaces what was before the anchor");
    click_on(&mut view, 3, CONTROL, now + Duration::from_secs(3));
    assert!(state(&view).is_selected(3));
    click_on(&mut view, 3, CONTROL, now + Duration::from_secs(4));
    assert!(!state(&view).is_selected(3), "a Ctrl click on a selected one takes it away");
    draw(&device, &mut view);
    let none = hit_of(&view, WindowTarget::SelectNone);
    click(&mut view, centre(none));
    assert_eq!(state(&view).selection_len(), 0, "Select none");
    draw(&device, &mut view);
    assert!(has(&view, WindowTarget::Search), "the top strip is back");
}

#[test]
fn ctrl_a_selects_everything_shown_and_space_toggles_the_entry_the_keys_are_on() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = grid_window(&device, 7, MODULES_HISTORY_SIZE);
    view.focus = own(WindowTarget::List);
    plain(&mut view, StartKey::Down);
    assert_eq!(state(&view).cursor(), Some(7));
    type_text(&mut view, " ");
    assert!(state(&view).is_selected(7), "Space selects");
    assert_eq!(state(&view).sheet_key(), Some(7), "one selected: its sheet");
    type_text(&mut view, " ");
    assert_eq!(state(&view).selection_len(), 0, "Space again takes it away");
    press(&mut view, StartKey::SelectAll, CONTROL);
    assert_eq!(state(&view).selection_len(), 7, "Ctrl+A in the list");
    view.focus = own(WindowTarget::Search);
    state_mut(&mut view).select_none();
    press(&mut view, StartKey::SelectAll, CONTROL);
    assert_eq!(state(&view).selection_len(), 0, "in the search Ctrl+A selects its text");
    draw(&device, &mut view);
}

#[test]
fn the_arrows_move_across_and_down_the_grid_and_up_from_the_first_line_returns_to_the_search() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = grid_window(&device, 7, MODULES_HISTORY_SIZE);
    view.focus = own(WindowTarget::List);
    let mut walked = Vec::new();
    for key in [StartKey::Down, StartKey::Right, StartKey::Down, StartKey::Down, StartKey::Up, StartKey::Left] {
        plain(&mut view, key);
        walked.push(state(&view).cursor());
    }
    // Shown 7 6 5 / 4 3 2 / 1: down from nothing, right, down to the column below, down to the short line, up, left in reading order.
    assert_eq!(walked, [Some(7), Some(6), Some(3), Some(1), Some(4), Some(5)]);
    plain(&mut view, StartKey::Home);
    plain(&mut view, StartKey::Up);
    assert_eq!(view.focus, own(WindowTarget::Search), "Up from the first line");
    view.focus = own(WindowTarget::List);
    plain(&mut view, StartKey::End);
    assert_eq!(state(&view).cursor(), Some(1));
    plain(&mut view, StartKey::Down);
    assert_eq!(state(&view).cursor(), Some(1), "nothing below the last line");
}

#[test]
fn a_second_click_on_an_entry_opens_it_and_a_slow_one_or_one_elsewhere_does_not() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = grid_window(&device, 7, MODULES_HISTORY_SIZE);
    let now = Instant::now();
    let at = |millis: u64| now + Duration::from_millis(millis);
    assert_eq!(click_on(&mut view, 7, PLAIN, at(0)), SettingsAction::None, "a click selects");
    assert_eq!(click_on(&mut view, 7, PLAIN, at(900)), SettingsAction::None, "too slow");
    assert_eq!(click_on(&mut view, 6, PLAIN, at(1000)), SettingsAction::None);
    assert_eq!(click_on(&mut view, 7, PLAIN, at(1100)), SettingsAction::None, "another entry in between");
    assert_eq!(click_on(&mut view, 7, PLAIN, at(1200)), SettingsAction::ModulesHistory(HistoryAction::Open(7)), "the second click of a double");
}

#[test]
fn tab_walks_the_selections_strip_while_several_are_selected_and_the_toggle_where_there_is_one() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = grid_window(&device, 7, MODULES_HISTORY_SIZE);
    view.focus = own(WindowTarget::Rail);
    let mut walked = Vec::new();
    for _ in 0..6 {
        plain(&mut view, StartKey::Tab);
        walked.push(view.focus);
    }
    assert_eq!(
        walked,
        [
            own(WindowTarget::ClearHistory),
            own(WindowTarget::Search),
            own(WindowTarget::Sort),
            own(WindowTarget::Toggle),
            own(WindowTarget::List),
            own(WindowTarget::Rail)
        ]
    );
    press(&mut view, StartKey::SelectAll, CONTROL);
    view.focus = own(WindowTarget::Rail);
    let mut walked = Vec::new();
    for _ in 0..5 {
        plain(&mut view, StartKey::Tab);
        walked.push(view.focus);
    }
    assert_eq!(
        walked,
        [own(WindowTarget::ClearHistory), own(WindowTarget::StripRemove), own(WindowTarget::SelectNone), own(WindowTarget::List), own(WindowTarget::Rail)],
        "no file may go: Delete files is no stop"
    );
    view.focus = own(WindowTarget::SelectNone);
    plain(&mut view, StartKey::Enter);
    assert_eq!(state(&view).selection_len(), 0, "Enter on the link selects none");
    draw(&device, &mut view);
}
