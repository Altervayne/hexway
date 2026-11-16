//! The modules history window as the settings view draws and drives it:
//! its size and minimum, every control inside the window and found where it
//! is drawn in both languages and both styles, the search with the focus at
//! open, typing, Esc, the filters, the empty states and Tab. The list under
//! the keys and the pointer is in `module_history_list_tests`.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::outcome::{CaptionCommand, SettingsAction};
use super::target::Target;
use super::{SettingsPainter, SettingsView, test_model};
use crate::config::BarStyle;
use crate::locale::Catalog;
use crate::render::theme::Palette;
use crate::render::{LayerPainter, LogicalPoint, LogicalRect, LogicalSize, RenderDevice};
use crate::ui::module_history::sample_tests::{feed, many_shots, sample};
use crate::ui::module_history::{
    Empty, HistoryFilter, HistoryWindowState, MODULES_HISTORY_MINIMUM_SIZE, MODULES_HISTORY_SIZE, WindowTarget,
};
use crate::ui::start::{StartButton, StartKey, StartKeyEvent, StartModifiers, StartPointerEvent};
use crate::ui::WindowItem;

pub(super) const SMALLEST: LogicalSize = MODULES_HISTORY_MINIMUM_SIZE;

pub(super) fn own(target: WindowTarget) -> Option<Target> {
    Some(Target::ModulesHistory(target))
}

/// The window at `size`, in `tag`, holding `items`.
pub(super) fn window_of(tag: &str, style: BarStyle, size: LogicalSize, items: Vec<WindowItem>) -> SettingsView {
    let catalog = Catalog::bundled(tag).expect("a bundled catalog");
    let mut view = SettingsView::modules_history_window(test_model::model(), style, catalog);
    view.set_size(size);
    view.modules_set_feed(feed(items));
    view
}

pub(super) fn window(tag: &str, style: BarStyle) -> SettingsView {
    window_of(tag, style, MODULES_HISTORY_SIZE, sample())
}

pub(super) fn draw(device: &RenderDevice, view: &mut SettingsView) {
    let palette = Palette::CORRIDOR;
    let size = view.modules_size();
    device
        .draw_pixels(size.width as u32, size.height as u32, |context| {
            SettingsPainter { view, palette: &palette }.paint_base(context)
        })
        .expect("drawn");
}

pub(super) fn window_hits(view: &SettingsView) -> Vec<(LogicalRect, WindowTarget)> {
    view.hits
        .iter()
        .filter_map(|(bounds, target)| match target {
            Target::ModulesHistory(own) => Some((*bounds, *own)),
            _ => None,
        })
        .collect()
}

pub(super) fn hit_of(view: &SettingsView, target: WindowTarget) -> LogicalRect {
    window_hits(view).into_iter().find(|(_, hit)| *hit == target).unwrap_or_else(|| panic!("{target:?} is not drawn")).0
}

pub(super) fn centre(bounds: LogicalRect) -> LogicalPoint {
    LogicalPoint { x: (bounds.left + bounds.right) / 2.0, y: (bounds.top + bounds.bottom) / 2.0 }
}

pub(super) fn press(view: &mut SettingsView, key: StartKey, modifiers: StartModifiers) -> SettingsAction {
    view.on_key(StartKeyEvent::Pressed { key, modifiers, repeat: false }, Instant::now()).action
}

pub(super) fn plain(view: &mut SettingsView, key: StartKey) -> SettingsAction {
    press(view, key, StartModifiers::default())
}

pub(super) fn type_text(view: &mut SettingsView, text: &str) {
    for character in text.chars() {
        view.on_key(StartKeyEvent::Character(character), Instant::now());
    }
}

pub(super) fn click(view: &mut SettingsView, at: LogicalPoint) -> SettingsAction {
    let modifiers = StartModifiers::default();
    view.on_pointer(StartPointerEvent::Moved { position: at }, Instant::now());
    view.on_pointer(StartPointerEvent::Pressed { position: at, button: StartButton::Primary, modifiers, touch: false }, Instant::now());
    view.on_pointer(StartPointerEvent::Released { position: at, button: StartButton::Primary, modifiers }, Instant::now()).action
}

pub(super) fn state(view: &SettingsView) -> &HistoryWindowState {
    view.modules.as_ref().expect("a history window")
}

#[test]
fn the_window_opens_at_880_by_600_with_a_minimum_of_640_by_440_and_the_search_has_the_focus() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = window("en", BarStyle::Premium);
    assert_eq!(view.modules_size(), LogicalSize { width: 880.0, height: 600.0 });
    assert_eq!(SMALLEST, LogicalSize { width: 640.0, height: 440.0 });
    assert!(view.is_modules_history());
    assert_eq!(view.focus, own(WindowTarget::Search));
    draw(&device, &mut view);
    assert!(view.caret().is_some(), "the search shows its caret at open");
    assert_eq!(view.caption_layout().buttons[1], LogicalRect::default(), "no maximize cell");
}

#[test]
fn every_control_lies_inside_the_window_and_answers_where_it_is_drawn_at_both_sizes() {
    let device = RenderDevice::new().expect("a render device");
    for tag in ["en", "fr"] {
        for style in [BarStyle::Premium, BarStyle::Console] {
            for size in [MODULES_HISTORY_SIZE, SMALLEST] {
                let mut view = window_of(tag, style, size, sample());
                draw(&device, &mut view);
                let whole = LogicalRect { left: 0.0, top: 0.0, right: size.width, bottom: size.height };
                for (bounds, target) in window_hits(&view) {
                    let inside = bounds.left >= whole.left && bounds.right <= whole.right && bounds.top >= 40.0 && bounds.bottom <= whole.bottom;
                    assert!(inside, "{tag} {style:?} {size:?} {target:?} at {bounds:?}");
                }
                for filter in HistoryFilter::RAIL {
                    let bounds = hit_of(&view, WindowTarget::Filter(filter));
                    assert_eq!(view.hit_at(centre(bounds)), own(WindowTarget::Filter(filter)), "{tag} {filter:?}");
                }
                for target in [WindowTarget::Search, WindowTarget::Sort] {
                    let bounds = hit_of(&view, target);
                    assert_eq!(view.hit_at(centre(bounds)), own(target), "{tag} {style:?} {target:?}");
                }
                let rows = view.modules_on_screen();
                assert!(rows.len() >= 5, "{tag} {size:?}: {} rows drew", rows.len());
            }
        }
    }
}

#[test]
fn typing_narrows_the_list_from_anywhere_and_escape_clears_it_before_it_closes_the_window() {
    let mut view = window("en", BarStyle::Premium);
    view.focus = own(WindowTarget::List);
    type_text(&mut view, "invoice");
    assert_eq!(view.focus, own(WindowTarget::Search), "typing takes the focus to the search");
    assert_eq!(state(&view).search.text(), "invoice");
    assert_eq!(state(&view).counts()[0], 19, "the rail still counts every entry");
    assert_eq!(plain(&mut view, StartKey::Escape), SettingsAction::None);
    assert_eq!(state(&view).search.text(), "", "Esc empties the search first");
    assert_eq!(plain(&mut view, StartKey::Escape), SettingsAction::Caption(CaptionCommand::Close), "then it closes");
    view.focus = own(WindowTarget::Rail);
    let control = StartModifiers { control: true, ..StartModifiers::default() };
    press(&mut view, StartKey::Find, control);
    assert_eq!(view.focus, own(WindowTarget::Search), "Ctrl+F goes to the search");
}

#[test]
fn a_click_on_a_filter_shows_its_kind_and_the_arrows_step_the_rail() {
    let device = RenderDevice::new().expect("a render device");
    for tag in ["en", "fr"] {
        let mut view = window(tag, BarStyle::Premium);
        draw(&device, &mut view);
        let shots = hit_of(&view, WindowTarget::Filter(HistoryFilter::Screenshots));
        click(&mut view, centre(shots));
        assert_eq!(state(&view).filter, HistoryFilter::Screenshots, "{tag}");
        assert_eq!(view.focus, own(WindowTarget::Rail), "{tag}: the focus rests on the rail, not the row");
        draw(&device, &mut view);
        assert_eq!(view.modules_on_screen().len(), 8, "{tag}: the eight screenshots");
        plain(&mut view, StartKey::Down);
        assert_eq!(state(&view).filter, HistoryFilter::Recordings, "{tag}");
        plain(&mut view, StartKey::End);
        assert_eq!(state(&view).filter, HistoryFilter::Measures, "{tag}");
        plain(&mut view, StartKey::Home);
        assert_eq!(state(&view).filter, HistoryFilter::All, "{tag}");
    }
}

#[test]
fn an_empty_history_a_search_that_finds_nothing_and_a_filter_that_holds_nothing_each_say_so_and_offer_a_way_out() {
    let device = RenderDevice::new().expect("a render device");
    for tag in ["en", "fr"] {
        for style in [BarStyle::Premium, BarStyle::Console] {
            let mut view = window_of(tag, style, MODULES_HISTORY_SIZE, Vec::new());
            draw(&device, &mut view);
            assert_eq!(state(&view).empty(), Some(Empty::Nothing), "{tag}");
            assert!(view.modules_on_screen().is_empty());
            let mut unread = feed(Vec::new());
            unread.read = false;
            view.modules_set_feed(unread);
            assert_eq!(state(&view).empty(), None, "{tag}: before the first read it does not say nothing was captured");

            let mut view = window(tag, style);
            type_text(&mut view, "zzz");
            draw(&device, &mut view);
            let clear = hit_of(&view, WindowTarget::ClearSearch);
            click(&mut view, centre(clear));
            assert_eq!(state(&view).search.text(), "", "{tag} {style:?}: Clear search empties it");
            assert!(state(&view).empty().is_none(), "and the list is back");

            let mut view = window_of(tag, style, MODULES_HISTORY_SIZE, many_shots(3));
            view.modules.as_mut().expect("a window").select_filter(HistoryFilter::Recordings);
            draw(&device, &mut view);
            let all = hit_of(&view, WindowTarget::ShowAll);
            click(&mut view, centre(all));
            assert_eq!(state(&view).filter, HistoryFilter::All, "{tag} {style:?}: Show all leaves the filter");
        }
    }
}

#[test]
fn tab_walks_the_rail_the_search_the_sort_and_the_list_and_comes_round() {
    let mut view = window("en", BarStyle::Premium);
    view.focus = own(WindowTarget::Rail);
    let mut walked = Vec::new();
    for _ in 0..5 {
        plain(&mut view, StartKey::Tab);
        walked.push(view.focus);
    }
    assert_eq!(
        walked,
        [own(WindowTarget::ClearHistory), own(WindowTarget::Search), own(WindowTarget::Sort), own(WindowTarget::List), own(WindowTarget::Rail)]
    );
    press(&mut view, StartKey::Tab, StartModifiers { shift: true, ..StartModifiers::default() });
    assert_eq!(view.focus, own(WindowTarget::List), "Shift+Tab goes back round");
}
