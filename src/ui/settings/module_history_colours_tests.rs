//! The history window's Colours view as the settings view drives it: the
//! stars above the colours picked with the column docked beside them at both
//! sizes, in both languages and both styles; Enter, Delete and the menu on
//! its rows; the copy format as the one setting Hexpick's page shares; the
//! column's Pick, formats and Swap; Tab through all of it.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::SettingsView;
use super::module_history_pick_tests::{CONTROL, click_on, click_with, has, state_mut};
use super::module_history_window_tests::{centre, click, draw, hit_of, own, plain, window_hits, window_of};
use super::outcome::{ColourAction, SettingsAction};
use crate::config::{BarStyle, HexColour, HexpickKey};
use crate::render::{LogicalPoint, RenderDevice};
use crate::ui::module_history::sample_tests::{TODAY, colour, feed};
use crate::ui::module_history::{Asked, HistoryFilter, MODULES_HISTORY_MINIMUM_SIZE, MODULES_HISTORY_SIZE, WindowTarget, format_key};
use crate::ui::start::StartKey;
use crate::ui::{HistoryAction, HistoryKind, WindowItem};

const ORANGE: &str = "#F28C28";
const CYAN: &str = "#3CC4D8";
const OUTSIDE: &str = "#AA00FF";

fn picked(key: u64, text: &str, starred: bool) -> WindowItem {
    let parsed = HexColour::parse(text).expect("a fixture colour");
    colour(key, text, (parsed.red, parsed.green, parsed.blue), TODAY, starred)
}

/// A star's item, as the application lists it.
fn star(key: u64, text: &str) -> WindowItem {
    let mut made = picked(key, text, true);
    made.kind = HistoryKind::Favourite;
    made
}

/// Five colours picked (two of them starred), one with no time, and three
/// stars, one of which the pick history no longer holds.
fn items() -> Vec<WindowItem> {
    let mut untimed = picked(6, "#111111", false);
    untimed.kind = HistoryKind::Untimed;
    vec![
        picked(1, ORANGE, true),
        picked(2, CYAN, true),
        picked(3, "#15120E", false),
        picked(4, "#E8E6E2", false),
        picked(5, "#3D8BF2", false),
        untimed,
        star(101, ORANGE),
        star(102, CYAN),
        star(103, OUTSIDE),
    ]
}

fn colours_window(tag: &str, style: BarStyle, size: crate::render::LogicalSize, device: &RenderDevice) -> SettingsView {
    let mut view = window_of(tag, style, size, items());
    state_mut(&mut view).select_filter(HistoryFilter::Colours);
    draw(device, &mut view);
    view
}

fn action_of(view: &mut SettingsView, target: WindowTarget) -> SettingsAction {
    let at = centre(hit_of(view, target));
    click(view, at)
}

#[test]
fn the_stars_come_first_and_the_column_docks_beside_the_list_without_overlapping_it_at_both_sizes() {
    let device = RenderDevice::new().expect("a render device");
    for tag in ["en", "fr"] {
        for style in [BarStyle::Premium, BarStyle::Console] {
            for size in [MODULES_HISTORY_SIZE, MODULES_HISTORY_MINIMUM_SIZE] {
                let view = colours_window(tag, style, size, &device);
                let dock = view.modules.as_ref().expect("a window").frame(size, 40.0).dock.expect("the column is docked");
                assert_eq!(&view.modules_on_screen()[..4], [101, 102, 103, 1], "{tag} {style:?} {size:?}: the stars, then the history");
                for (bounds, target) in window_hits(&view) {
                    let beside = matches!(target, WindowTarget::Row(_) | WindowTarget::Action(..));
                    assert!(!beside || bounds.right <= dock.left, "{tag} {style:?} {size:?}: {target:?} at {bounds:?} reaches the column at {dock:?}");
                    let docked = matches!(target, WindowTarget::ColourPick | WindowTarget::ColourFormat(_) | WindowTarget::ColourSwap);
                    assert!(!docked || (bounds.left >= dock.left && bounds.right <= dock.right && bounds.bottom <= dock.bottom), "{tag} {target:?} {bounds:?} outside {dock:?}");
                }
                for target in [WindowTarget::ColourPick, WindowTarget::ColourFormat(0), WindowTarget::ColourFormat(2), WindowTarget::ColourSwap, WindowTarget::FormatSeg, WindowTarget::FormatChoice(1)] {
                    assert!(has(&view, target), "{tag} {style:?} {size:?}: {target:?} is drawn");
                }
            }
        }
    }
}

#[test]
fn the_column_and_the_format_control_belong_to_the_colours_filters_alone() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = colours_window("en", BarStyle::Premium, MODULES_HISTORY_SIZE, &device);
    state_mut(&mut view).select_filter(HistoryFilter::Favourites);
    draw(&device, &mut view);
    assert_eq!(&view.modules_on_screen(), &[101, 102, 103], "Favourites lists the stars only");
    assert!(has(&view, WindowTarget::ColourPick), "the column stays under Favourites");
    state_mut(&mut view).select_filter(HistoryFilter::All);
    draw(&device, &mut view);
    for target in [WindowTarget::ColourPick, WindowTarget::FormatSeg, WindowTarget::ColourFormat(0)] {
        assert!(!has(&view, target), "{target:?} is the Colours view's");
    }
    let dock = view.modules.as_ref().expect("a window").frame(MODULES_HISTORY_SIZE, 40.0).dock;
    assert_eq!(dock, None, "All has no docked column");
    assert!(!view.modules_on_screen().iter().any(|key| (101..=103).contains(key)), "All never lists a star as an entry");
}

#[test]
fn a_filter_chosen_from_outside_shows_at_once_and_a_second_ask_changes_nothing() {
    let mut view = window_of("en", BarStyle::Premium, MODULES_HISTORY_SIZE, items());
    assert!(view.modules_show_filter(HistoryFilter::Colours));
    assert_eq!(view.modules.as_ref().expect("a window").filter, HistoryFilter::Colours);
    assert!(!view.modules_show_filter(HistoryFilter::Colours), "already there");
}

#[test]
fn an_entry_point_empties_the_search_and_closes_the_menu_and_the_confirm_before_it_shows_colours() {
    let mut view = window_of("en", BarStyle::Premium, MODULES_HISTORY_SIZE, items());
    let now = Instant::now();
    {
        let state = state_mut(&mut view);
        state.edit_search(|edit| edit.insert("f28"));
        let (keys, images) = state.clear_subject();
        assert!(state.ask(Asked::Clear { keys, images }, false, now));
        assert!(state.open_menu(1, LogicalPoint { x: 300.0, y: 200.0 }, false));
        assert_eq!(state.search.text(), "f28");
    }
    assert!(view.modules_show_filter(HistoryFilter::Colours));
    let state = state_mut(&mut view);
    assert_eq!((state.search.text(), state.filter), ("", HistoryFilter::Colours));
    assert!(state.confirm().is_none() && state.menu().is_none(), "nothing stays open over the Colours view");
    assert!(!state.searching() && state.empty().is_none(), "the whole view shows, not what the search left");
    assert!(!view.modules_show_filter(HistoryFilter::Colours), "asked again with nothing to close: nothing changes");
}

#[test]
fn the_colour_set_against_is_none_unless_the_colour_shown_is_one_of_the_two_selected() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = colours_window("en", BarStyle::Premium, MODULES_HISTORY_SIZE, &device);
    let now = Instant::now();
    click_on(&mut view, 3, super::module_history_pick_tests::PLAIN, now);
    draw(&device, &mut view);
    click_on(&mut view, 5, CONTROL, now);
    assert_eq!(state_mut(&mut view).against_key(), Some(3));
    state_mut(&mut view).set_cursor(Some(4));
    let state = state_mut(&mut view);
    assert_eq!((state.against_key(), state.against_colour()), (None, None), "the cursor is on a third row: nothing is set against");
    assert!(!state.swap_colours());
}

#[test]
fn enter_copies_the_colour_under_the_cursor_and_a_click_only_chooses_it() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = colours_window("en", BarStyle::Premium, MODULES_HISTORY_SIZE, &device);
    let now = Instant::now();
    let chosen = click_on(&mut view, 3, super::module_history_pick_tests::PLAIN, now);
    assert_eq!(chosen, SettingsAction::None, "a click chooses a colour; it copies nothing");
    assert_eq!(state_mut(&mut view).shown_colour(), HexColour::parse("#15120E"));
    assert_eq!(plain(&mut view, StartKey::Enter), SettingsAction::ModulesHistory(HistoryAction::Copy(3)), "Enter copies it in the current format");
    // A star's row copies too, by its own key.
    draw(&device, &mut view);
    click_on(&mut view, 102, super::module_history_pick_tests::PLAIN, now);
    assert_eq!(plain(&mut view, StartKey::Enter), SettingsAction::ModulesHistory(HistoryAction::Copy(102)));
}

#[test]
fn the_star_of_a_row_asks_for_its_star_and_the_column_follows_the_cursor() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = colours_window("en", BarStyle::Premium, MODULES_HISTORY_SIZE, &device);
    let star_hit = window_hits(&view).into_iter().find_map(|(bounds, target)| match target {
        WindowTarget::Action(3, act) => Some((bounds, act)),
        _ => None,
    });
    let (bounds, _) = star_hit.expect("row 3 has a star");
    assert_eq!(click(&mut view, centre(bounds)), SettingsAction::ModulesHistory(HistoryAction::Star(3)));
    assert_eq!(state_mut(&mut view).shown_colour(), HexColour::parse(ORANGE), "the newest, until another is chosen");
    plain(&mut view, StartKey::Down);
    plain(&mut view, StartKey::Down);
    assert_eq!(state_mut(&mut view).shown_colour(), HexColour::parse(CYAN), "the arrows move the cursor, and the column with it");
}

#[test]
fn delete_takes_a_colour_out_by_its_key_and_a_star_is_no_entry_to_remove() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = colours_window("en", BarStyle::Premium, MODULES_HISTORY_SIZE, &device);
    click_on(&mut view, 4, super::module_history_pick_tests::PLAIN, Instant::now());
    assert_eq!(plain(&mut view, StartKey::Delete), SettingsAction::ModulesHistory(HistoryAction::Remove(vec![4])));
    draw(&device, &mut view);
    click_on(&mut view, 101, super::module_history_pick_tests::PLAIN, Instant::now());
    assert_eq!(plain(&mut view, StartKey::Delete), SettingsAction::None, "a star is not removed from the history");
    // Both selected: the strip's Remove takes the colour only.
    click_on(&mut view, 4, CONTROL, Instant::now());
    let state = state_mut(&mut view);
    assert_eq!(state.removal_keys(), vec![4], "the star of the two selected stays");
    assert_eq!(state.selection_len(), 2);
}

#[test]
fn clear_takes_the_colours_picked_and_leaves_the_stars_and_favourites_offers_no_clear() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = colours_window("en", BarStyle::Premium, MODULES_HISTORY_SIZE, &device);
    let (keys, images) = state_mut(&mut view).clear_subject();
    assert_eq!((keys, images), (vec![1, 2, 3, 4, 5, 6], 0), "every colour picked, untimed included, and no star");
    assert!(state_mut(&mut view).offers_clear());
    state_mut(&mut view).select_filter(HistoryFilter::Favourites);
    assert!(!state_mut(&mut view).offers_clear(), "Favourites has nothing to clear");
}

#[test]
fn the_format_control_is_the_one_setting_hexpick_shares_and_choosing_the_chosen_changes_nothing() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = colours_window("en", BarStyle::Premium, MODULES_HISTORY_SIZE, &device);
    let SettingsAction::ScreenTool { operation, .. } = action_of(&mut view, WindowTarget::FormatChoice(1)) else {
        panic!("a choice is a change to Hexpick's file");
    };
    assert_eq!(operation, HexpickKey::CopyFormat.operation("rgb"), "the key Settings' Copy format row writes");
    draw(&device, &mut view);
    assert_eq!(action_of(&mut view, WindowTarget::FormatChoice(0)), SettingsAction::None, "HEX is chosen already");
    assert_eq!(view.focus, own(WindowTarget::FormatSeg), "the focus rests on the control, not a segment");
    // Enter on the control goes round the formats.
    view.focus = own(WindowTarget::FormatSeg);
    let SettingsAction::ScreenTool { operation, .. } = plain(&mut view, StartKey::Enter) else {
        panic!("Enter on the control chooses the next format");
    };
    assert_eq!(operation, HexpickKey::CopyFormat.operation("rgb"));
}

#[test]
fn a_format_row_copies_the_colour_shown_in_that_format_under_a_key_of_its_own() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = colours_window("fr", BarStyle::Console, MODULES_HISTORY_SIZE, &device);
    for (index, text) in [(0, "#F28C28"), (1, "rgb(242, 140, 40)"), (2, "hsl(30, 89%, 55%)")] {
        let action = action_of(&mut view, WindowTarget::ColourFormat(index));
        assert_eq!(action, SettingsAction::ModulesHistory(HistoryAction::CopyAs { key: format_key(index), text: text.to_owned() }), "{text}");
        assert!(![1, 2, 3, 101].contains(&format_key(index)), "never the key of a row");
    }
}

#[test]
fn pick_starts_hexpicks_pick_and_swap_goes_between_two_selected_colours() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = colours_window("en", BarStyle::Premium, MODULES_HISTORY_SIZE, &device);
    assert_eq!(action_of(&mut view, WindowTarget::ColourPick), SettingsAction::Colour(ColourAction::Pick));
    let now = Instant::now();
    click_on(&mut view, 3, super::module_history_pick_tests::PLAIN, now);
    draw(&device, &mut view);
    click_on(&mut view, 5, CONTROL, now);
    draw(&device, &mut view);
    let state = state_mut(&mut view);
    assert_eq!((state.shown_colour(), state.against_colour()), (HexColour::parse("#3D8BF2"), HexColour::parse("#15120E")), "the last clicked is shown, the other is B");
    assert_eq!(action_of(&mut view, WindowTarget::ColourSwap), SettingsAction::None);
    let state = state_mut(&mut view);
    assert_eq!((state.shown_colour(), state.against_colour()), (HexColour::parse("#15120E"), HexColour::parse("#3D8BF2")), "Swap trades them");
}

#[test]
fn a_new_pick_lets_go_of_what_was_chosen_so_it_is_the_colour_shown() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = colours_window("en", BarStyle::Premium, MODULES_HISTORY_SIZE, &device);
    click_on(&mut view, 4, super::module_history_pick_tests::PLAIN, Instant::now());
    assert_eq!(state_mut(&mut view).shown_colour(), HexColour::parse("#E8E6E2"));
    let mut next = items();
    next.insert(0, picked(7, "#00FF7F", false));
    view.modules_set_feed(feed(next));
    assert_eq!(state_mut(&mut view).shown_colour(), HexColour::parse("#00FF7F"), "the newest pick shows");
    assert_eq!(state_mut(&mut view).selection_len(), 0);
}

#[test]
fn tab_reaches_the_format_control_then_the_list_then_pick_the_formats_and_swap_when_there_is_one() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = colours_window("en", BarStyle::Premium, MODULES_HISTORY_SIZE, &device);
    let stops = view.modules_stops();
    let at = |target: WindowTarget| stops.iter().position(|stop| *stop == target).unwrap_or_else(|| panic!("{target:?} is no stop"));
    assert!(at(WindowTarget::Search) < at(WindowTarget::FormatSeg) && at(WindowTarget::FormatSeg) < at(WindowTarget::Sort));
    assert!(at(WindowTarget::List) < at(WindowTarget::ColourPick) && at(WindowTarget::ColourPick) < at(WindowTarget::ColourFormat(0)));
    assert!(at(WindowTarget::ColourFormat(1)) < at(WindowTarget::ColourFormat(2)));
    assert!(!stops.contains(&WindowTarget::ColourSwap), "Swap needs a colour set against");
    click_on(&mut view, 3, super::module_history_pick_tests::PLAIN, Instant::now());
    draw(&device, &mut view);
    click_on(&mut view, 5, CONTROL, Instant::now());
    assert!(view.modules_stops().contains(&WindowTarget::ColourSwap));
    state_mut(&mut view).select_filter(HistoryFilter::All);
    let all = view.modules_stops();
    assert!(![WindowTarget::FormatSeg, WindowTarget::ColourPick, WindowTarget::ColourFormat(0)].iter().any(|stop| all.contains(stop)));
}

#[test]
fn pick_answers_with_nothing_picked_yet_and_there_is_no_colour_to_copy() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = window_of("en", BarStyle::Premium, MODULES_HISTORY_MINIMUM_SIZE, Vec::new());
    state_mut(&mut view).select_filter(HistoryFilter::Colours);
    draw(&device, &mut view);
    assert!(has(&view, WindowTarget::ColourPick), "Pick works with an empty history");
    assert!(!has(&view, WindowTarget::ColourFormat(0)), "there is no colour to copy");
    let at = centre(hit_of(&view, WindowTarget::ColourPick));
    assert_eq!(click_with(&mut view, at, super::module_history_pick_tests::PLAIN, Instant::now()), SettingsAction::Colour(ColourAction::Pick));
}
