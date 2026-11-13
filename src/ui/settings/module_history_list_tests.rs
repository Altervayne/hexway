//! The history window's list as the settings view drives it: the arrows,
//! Enter and Ctrl+C on the row the keys act on, a click on a row and on its
//! actions, the sort's link, the wheel with only the rows in view asked for,
//! and the pictures and copies the application hands back.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::module_history_window_tests::{
    SMALLEST, centre, click, draw, hit_of, own, plain, press, state, type_text, window, window_hits, window_of,
};
use super::SettingsView;
use super::outcome::SettingsAction;
use crate::config::BarStyle;
use crate::locale::Catalog;
use crate::render::{LogicalPoint, RenderDevice};
use crate::ui::ConverterTipOwner;
use crate::ui::module_history::sample_tests::{feed, many_shots, sample};
use crate::ui::module_history::{HistoryFilter, HistorySort, MODULES_HISTORY_SIZE, WindowTarget};
use crate::ui::start::{StartKey, StartModifiers, StartPointerEvent};
use crate::ui::{HistoryAction, RowAct, RowThumb};

#[test]
fn the_list_takes_the_arrows_enter_and_ctrl_c_and_up_from_the_first_row_returns_to_the_search() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = window("en", BarStyle::Premium);
    draw(&device, &mut view);
    assert_eq!(plain(&mut view, StartKey::Down), SettingsAction::None);
    assert_eq!(view.focus, own(WindowTarget::List));
    let first = state(&view).cursor().expect("a row under the cursor");
    assert_eq!(first, 1, "the newest entry, a screenshot");
    assert_eq!(plain(&mut view, StartKey::Enter), SettingsAction::ModulesHistory(HistoryAction::Open(first)));
    let control = StartModifiers { control: true, ..StartModifiers::default() };
    assert_eq!(press(&mut view, StartKey::Copy, control), SettingsAction::ModulesHistory(HistoryAction::Copy(first)));
    assert!(state(&view).copied_for(first, Instant::now()).is_none(), "a still waits for the application to say how it went");
    plain(&mut view, StartKey::Down);
    assert_eq!(state(&view).cursor(), Some(2), "the recording");
    assert_eq!(press(&mut view, StartKey::Copy, control), SettingsAction::ModulesHistory(HistoryAction::CopyFile(2)));
    assert_eq!(state(&view).copied_for(2, Instant::now()), None, "no copy says Copied before the application tells it went through");
    plain(&mut view, StartKey::End);
    assert_eq!(state(&view).cursor(), Some(22), "the oldest entry");
    plain(&mut view, StartKey::Home);
    plain(&mut view, StartKey::Up);
    assert_eq!(view.focus, own(WindowTarget::Search), "Up from the first row");
}

#[test]
fn a_text_row_has_no_main_act_and_a_colour_copies_from_its_row_and_then_shows_no_actions() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = window("en", BarStyle::Premium);
    draw(&device, &mut view);
    view.modules.as_mut().expect("a window").select_filter(HistoryFilter::Text);
    view.focus = own(WindowTarget::List);
    plain(&mut view, StartKey::Down);
    assert_eq!(plain(&mut view, StartKey::Enter), SettingsAction::None, "the text is not kept: nothing to do");
    view.modules.as_mut().expect("a window").select_filter(HistoryFilter::Colours);
    draw(&device, &mut view);
    let row = hit_of(&view, WindowTarget::Row(4));
    assert_eq!(click(&mut view, centre(row)), SettingsAction::None, "a click selects the row; Enter does its main act");
    assert_eq!(plain(&mut view, StartKey::Enter), SettingsAction::ModulesHistory(HistoryAction::Copy(4)));
    assert!(state(&view).copied_for(4, Instant::now()).is_none(), "the row waits for the application to say the copy went through");
    view.modules_copied(4, false, Instant::now());
    draw(&device, &mut view);
    let star = window_hits(&view).into_iter().find_map(|(bounds, target)| match target {
        WindowTarget::Action(4, RowAct::Star { .. }) => Some(bounds),
        _ => None,
    });
    assert!(star.is_none(), "a row that says Copied shows no actions");
}

#[test]
fn the_sort_link_goes_through_the_four_sorts_and_a_search_starts_the_list_at_the_top() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = window_of("en", BarStyle::Premium, MODULES_HISTORY_SIZE, many_shots(80));
    draw(&device, &mut view);
    let sort = hit_of(&view, WindowTarget::Sort);
    let mut seen = vec![state(&view).sort];
    for _ in 0..4 {
        click(&mut view, centre(sort));
        seen.push(state(&view).sort);
    }
    assert_eq!(seen, [HistorySort::Newest, HistorySort::Oldest, HistorySort::Name, HistorySort::Size, HistorySort::Newest]);
    let generation = view.modules_generation();
    view.on_pointer(StartPointerEvent::Wheel { delta: -240, control: false }, Instant::now());
    assert_eq!(view.modules_generation(), generation, "scrolling is not a new view");
    type_text(&mut view, "00");
    assert!(view.modules_generation() > generation, "a search is");
}

#[test]
fn the_wheel_scrolls_the_list_and_only_the_rows_in_view_are_on_screen() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = window_of("en", BarStyle::Premium, MODULES_HISTORY_SIZE, many_shots(200));
    draw(&device, &mut view);
    let first = view.modules_on_screen();
    assert!(first.len() < 20 && first.len() >= 8, "{} rows on screen of 200", first.len());
    assert_eq!(first[0], 200, "the newest first");
    let at = centre(hit_of(&view, WindowTarget::Row(200)));
    view.on_pointer(StartPointerEvent::Moved { position: at }, Instant::now());
    for _ in 0..3 {
        view.on_pointer(StartPointerEvent::Wheel { delta: -120, control: false }, Instant::now());
    }
    draw(&device, &mut view);
    let moved = view.modules_on_screen();
    assert_eq!(moved[0], 198, "three notches are three rows: the header and two rows are gone, the third shows in part");
    view.focus = own(WindowTarget::List);
    plain(&mut view, StartKey::End);
    draw(&device, &mut view);
    let end = view.modules_on_screen();
    assert_eq!(end.last(), Some(&1), "End shows the oldest entry");
    plain(&mut view, StartKey::PageUp);
    let cursor = state(&view).cursor().expect("a cursor");
    assert!(cursor > 1 && cursor < 100, "a page up from the end moves a page, not to the start: {cursor}");
}

#[test]
fn pictures_and_copies_the_application_hands_back_change_what_is_drawn_and_run_out() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = window("en", BarStyle::Premium);
    draw(&device, &mut view);
    assert!(view.modules_set_thumbs(vec![(1, RowThumb::None)]), "a new picture state");
    assert!(!view.modules_set_thumbs(vec![(1, RowThumb::None)]), "the same again changes nothing");
    let now = Instant::now();
    view.modules_copied(1, false, now);
    assert_eq!(view.modules_copied_flash(now), Some(true));
    assert_eq!(view.modules_copied_flash(now + Duration::from_millis(1300)), Some(false), "it runs out");
    assert_eq!(view.modules_copied_flash(now + Duration::from_millis(1400)), None, "and is let go");
    assert!(!view.modules_set_feed(feed(sample())), "the same list again changes nothing");
    assert!(view.modules_set_feed(feed(many_shots(2))), "another list does");
}

#[test]
fn the_pointer_resting_on_an_action_icon_calls_for_its_tip_and_nothing_else_does() {
    let device = RenderDevice::new().expect("a render device");
    for tag in ["en", "fr"] {
        let mut view = window(tag, BarStyle::Premium);
        draw(&device, &mut view);
        assert!(view.modules_tip().is_none(), "{tag}: nothing under the pointer");
        let row = centre(hit_of(&view, WindowTarget::Row(1)));
        view.on_pointer(StartPointerEvent::Moved { position: row }, Instant::now());
        draw(&device, &mut view);
        assert!(view.modules_tip().is_none(), "{tag}: a row has no tip, only its icons");
        let copy = hit_of(&view, WindowTarget::Action(1, RowAct::CopyImage));
        view.on_pointer(StartPointerEvent::Moved { position: centre(copy) }, Instant::now());
        let tip = view.modules_tip().expect("the Copy icon's tip");
        assert_eq!(tip.owner, ConverterTipOwner::HistoryAction(RowAct::CopyImage), "{tag}");
        assert_eq!(tip.anchor, copy, "{tag}: under the icon");
        let words = Catalog::bundled(tag).expect("bundled").text(RowAct::CopyImage.tip()).to_owned();
        assert_eq!(tip.words, [words], "{tag}: the panel's words");
        view.set_window_state(false, false);
        assert!(view.modules_tip().is_none() && view.modules_pressed(), "{tag}: behind another window, no tip");
    }
}

#[test]
fn a_list_that_loses_the_row_under_a_press_cancels_it_and_a_stale_click_acts_on_nothing() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = window("en", BarStyle::Premium);
    view.modules.as_mut().expect("a window").select_filter(HistoryFilter::Favourites);
    draw(&device, &mut view);
    let row = centre(hit_of(&view, WindowTarget::Row(4)));
    view.on_pointer(StartPointerEvent::Moved { position: row }, Instant::now());
    draw(&device, &mut view);
    let star = centre(hit_of(&view, WindowTarget::Action(4, RowAct::Star { on: true })));
    view.on_pointer(StartPointerEvent::Moved { position: star }, Instant::now());
    let modifiers = StartModifiers::default();
    view.on_pointer(StartPointerEvent::Pressed { position: star, button: crate::ui::start::StartButton::Primary, modifiers, touch: false }, Instant::now());
    assert!(view.pressed.is_some() && view.hover.is_some());
    // The star was taken away: the list under the pointer is another.
    let mut items = sample();
    items.retain(|item| item.row.key != 4);
    assert!(view.modules_set_feed(feed(items)));
    assert!(view.pressed.is_none() && view.hover.is_none(), "what was hovered or pressed is let go");
    assert!(window_hits(&view).iter().all(|(_, target)| !matches!(target, WindowTarget::Row(_) | WindowTarget::Action(..))), "no row answers before the next frame");
    let released = StartPointerEvent::Released { position: star, button: crate::ui::start::StartButton::Primary, modifiers };
    assert_eq!(view.on_pointer(released, Instant::now()).action, SettingsAction::None, "the release finds nothing pressed");
    let stale = view.activate(super::target::Target::ModulesHistory(WindowTarget::Action(4, RowAct::Star { on: true })), Instant::now());
    assert_eq!(stale.action, SettingsAction::None, "a click for a row the list no longer holds does nothing");
}

#[test]
fn a_greyed_action_answers_with_nothing_and_a_paste_or_a_space_goes_to_the_search() {
    let device = RenderDevice::new().expect("a render device");
    let mut items = sample();
    items[0].row.actions.iter_mut().for_each(|action| action.enabled = false);
    let mut view = window_of("en", BarStyle::Premium, MODULES_HISTORY_SIZE, items);
    draw(&device, &mut view);
    view.on_pointer(StartPointerEvent::Moved { position: centre(hit_of(&view, WindowTarget::Row(1))) }, Instant::now());
    draw(&device, &mut view);
    let dead = hit_of(&view, WindowTarget::Dead(1));
    assert_eq!(click(&mut view, centre(dead)), SettingsAction::None, "a click on a greyed action does nothing");

    view.focus = own(WindowTarget::List);
    let control = StartModifiers { control: true, ..StartModifiers::default() };
    assert_eq!(press(&mut view, StartKey::Paste, control), SettingsAction::Paste, "Ctrl+V asks for the clipboard");
    assert_eq!(view.focus, own(WindowTarget::Search));
    view.paste("invoice\nmarch");
    assert_eq!(state(&view).search.text(), "invoice march");
    let generation = view.modules_generation();
    type_text(&mut view, " ");
    assert_eq!(view.modules_generation(), generation, "a space after the words searches for the same rows");
}

#[test]
fn the_foot_shows_only_under_the_filters_of_hexsnaps_entries() {
    let mut view = window("en", BarStyle::Premium);
    let mut cut = feed(sample());
    cut.cut = Some(500);
    assert!(view.modules_set_feed(cut));
    let held = |view: &SettingsView| state(view).cut();
    for (filter, shown) in [
        (HistoryFilter::All, true),
        (HistoryFilter::Screenshots, true),
        (HistoryFilter::Recordings, true),
        (HistoryFilter::Text, true),
        (HistoryFilter::Colours, false),
        (HistoryFilter::Favourites, false),
        (HistoryFilter::Measures, false),
    ] {
        view.modules.as_mut().expect("a window").select_filter(filter);
        assert_eq!(held(&view).is_some(), shown, "{filter:?}");
    }
}

#[test]
fn the_scroll_thumb_is_taken_and_dragged_and_its_track_pages() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = window_of("en", BarStyle::Premium, MODULES_HISTORY_SIZE, many_shots(200));
    draw(&device, &mut view);
    let thumb = hit_of(&view, WindowTarget::Thumb);
    let track = hit_of(&view, WindowTarget::Track);
    let modifiers = StartModifiers::default();
    let from = centre(thumb);
    view.on_pointer(StartPointerEvent::Pressed { position: from, button: crate::ui::start::StartButton::Primary, modifiers, touch: false }, Instant::now());
    assert_eq!(view.pressed, own(WindowTarget::Thumb));
    let to = LogicalPoint { x: from.x, y: from.y + 100.0 };
    view.on_pointer(StartPointerEvent::Moved { position: to }, Instant::now());
    draw(&device, &mut view);
    let after = view.modules_on_screen()[0];
    assert!(after < 195, "a drag of 100 DIPs moved the list far: first row {after}");
    view.on_pointer(StartPointerEvent::Released { position: to, button: crate::ui::start::StartButton::Primary, modifiers }, Instant::now());
    let below = LogicalPoint { x: track.left + 4.0, y: track.bottom - 4.0 };
    let before = view.modules_on_screen()[0];
    click(&mut view, below);
    draw(&device, &mut view);
    assert!(view.modules_on_screen()[0] < before, "a press under the thumb pages on");
}

#[test]
fn a_cut_title_is_kept_for_the_next_frame_and_measures_nothing_again() {
    let view = window("en", BarStyle::Premium);
    let measured = std::cell::Cell::new(0);
    let measure = |text: &str| {
        measured.set(measured.get() + 1);
        text.len() as f32 * 10.0
    };
    let first = state(&view).trimmed_title(1, "Screenshot 2026-11-09 145204.png", 100.0, &measure);
    let used = measured.get();
    assert!(used > 0 && first.chars().count() < 32);
    assert_eq!(state(&view).trimmed_title(1, "Screenshot 2026-11-09 145204.png", 100.0, &measure), first);
    assert_eq!(measured.get(), used, "the second frame measured nothing");
    state(&view).trimmed_title(1, "Screenshot 2026-11-09 145204.png", 200.0, &measure);
    assert!(measured.get() > used, "another width is another cut");
}

#[test]
fn the_rows_in_view_at_the_smallest_size_are_the_newest() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = window_of("fr", BarStyle::Console, SMALLEST, sample());
    draw(&device, &mut view);
    let shown = view.modules_on_screen();
    assert!(shown.contains(&1) && !shown.contains(&22), "the newest are in view at the smallest size: {shown:?}");
}
