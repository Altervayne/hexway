//! The window's ways around as they are drawn, on a real device off screen:
//! the Tab order from Back to the status line's Keep, the rail's one mark on
//! a subpage with its parent bright, the header's parent page, the rail
//! scrolling the page shown into view at the least height, and the Windows
//! key card's condition line.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use crate::ui::settings::layout::Block;
use crate::ui::settings::pages::Page;
use crate::ui::settings::rows::RowId;
use crate::ui::settings::target::Target;
use crate::ui::settings::taskbar_page::{TaskbarFacts, TaskbarState};
use crate::ui::settings::test_model::model_on_screens;
use crate::ui::settings::{SETTINGS_MINIMUM_SIZE, SETTINGS_SIZE, SettingsPainter, SettingsView};
use crate::config::BarStyle;
use crate::locale::Catalog;
use crate::render::theme::Palette;
use crate::render::{LayerPainter, RenderDevice};
use crate::ui::start::{StartKey, StartKeyEvent, StartModifiers};

fn view() -> SettingsView {
    SettingsView::new(model_on_screens(&Default::default(), 1), BarStyle::Premium, Catalog::english())
}

fn draw(device: &RenderDevice, view: &mut SettingsView) {
    let palette = Palette::CORRIDOR;
    device
        .draw_pixels(960, 96, |context| SettingsPainter { view, palette: &palette }.paint_base(context))
        .expect("drawn");
}

fn tab(device: &RenderDevice, view: &mut SettingsView) -> Option<Target> {
    let event = StartKeyEvent::Pressed {
        key: StartKey::Tab,
        modifiers: StartModifiers::default(),
        repeat: false,
    };
    view.on_key(event, Instant::now());
    draw(device, view);
    view.focus
}

#[test]
fn tab_walks_back_search_rail_crumb_rows_and_the_trial_s_keep() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = view();
    view.activate(Target::Nav(Page::Bar), Instant::now());
    view.activate(Target::Button(RowId::QuickSettingsPage), Instant::now());
    view.focus = None;
    draw(&device, &mut view);
    assert_eq!(tab(&device, &mut view), Some(Target::Back), "Back first, while it can go back");
    assert_eq!(tab(&device, &mut view), Some(Target::Search));
    assert_eq!(tab(&device, &mut view), Some(Target::Nav(Page::QuickSettings)), "the rail once, on the page shown");
    assert_eq!(tab(&device, &mut view), Some(Target::Fold(Page::Modules)));
    assert_eq!(tab(&device, &mut view), Some(Target::Crumb(Page::Bar)));
    assert_eq!(tab(&device, &mut view), Some(Target::Toggle(RowId::StatusIcon(crate::config::StatusIcon::Network))));
    let mut fresh = self::view();
    fresh.focus = None;
    draw(&device, &mut fresh);
    assert_eq!(tab(&device, &mut fresh), Some(Target::Search), "no Back at the start of history");
    let mut trial = self::view();
    trial.set_model(crate::ui::settings::model::SettingsModel {
        taskbar: TaskbarFacts { state: TaskbarState::Trial { seconds: 12, updated: false }, ..TaskbarFacts::default() },
        ..trial.model.clone()
    });
    trial.focus = Some(Target::Search);
    draw(&device, &mut trial);
    let event = StartKeyEvent::Pressed {
        key: StartKey::Tab,
        modifiers: StartModifiers { shift: true, ..StartModifiers::default() },
        repeat: false,
    };
    trial.on_key(event, Instant::now());
    assert_eq!(trial.focus, Some(Target::TrialKeep), "the status line's Keep, on any page, closes the round");
}

#[test]
fn the_rail_shows_every_subpage_and_keeps_the_page_shown_in_view() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = view();
    view.set_size(SETTINGS_MINIMUM_SIZE);
    view.go_to(Page::Setup);
    draw(&device, &mut view);
    let listed = |view: &SettingsView, page| view.hits.iter().any(|(_, target)| *target == Target::Nav(page));
    assert!(listed(&view, Page::Setup) && listed(&view, Page::About));
    assert!(view.rail_scroll > 0.0, "the short rail scrolled Setup into view");
    view.go_to(Page::Appearance);
    draw(&device, &mut view);
    assert_eq!(view.rail_scroll, 0.0);
    view.model.modules.list_closed = true;
    view.set_size(SETTINGS_SIZE);
    draw(&device, &mut view);
    for page in [Page::Colours, Page::StartButton, Page::Calendar, Page::QuickSettings, Page::Tray, Page::Taskbar] {
        assert!(listed(&view, page), "{page:?}");
    }
}

#[test]
fn the_windows_key_card_says_once_what_it_waits_on_and_links_home_from_keyboard() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = view();
    view.go_to(Page::Keyboard);
    draw(&device, &mut view);
    let condition = view.layout.blocks.iter().find_map(|block| match block {
        Block::Condition { reason, .. } => Some(*reason),
        _ => None,
    });
    assert_eq!(condition.and_then(|reason| reason.link), Some(Page::Taskbar));
    assert!(view.layout.row(RowId::WinKeyStart).is_some_and(|row| !row.text.disabled()), "the switches stay live");
    view.go_to(Page::Taskbar);
    draw(&device, &mut view);
    let home = view.layout.blocks.iter().find_map(|block| match block {
        Block::Condition { reason, .. } => Some(*reason),
        _ => None,
    });
    assert_eq!(home.map(|reason| reason.link), Some(None), "no link on its home page");
}

#[test]
fn the_wheel_over_the_rail_draws_only_when_the_list_moves() {
    use crate::render::{LogicalPoint, LogicalSize};
    use crate::ui::settings::SETTINGS_SIZE;
    use crate::ui::start::StartPointerEvent;
    let device = RenderDevice::new().expect("a render device");
    let mut view = view();
    view.on_pointer(StartPointerEvent::Moved { position: LogicalPoint { x: 100.0, y: 300.0 } }, Instant::now());
    let notch = |view: &mut SettingsView| {
        let moved = view.on_pointer(StartPointerEvent::Wheel { delta: -120, control: false }, Instant::now()).redraw;
        draw(&device, view);
        moved
    };
    view.set_size(LogicalSize { width: SETTINGS_SIZE.width, height: SETTINGS_SIZE.height + 132.0 });
    draw(&device, &mut view);
    assert!(!notch(&mut view), "this height holds every page");
    assert_eq!(view.rail_scroll, 0.0);
    view.set_size(SETTINGS_MINIMUM_SIZE);
    draw(&device, &mut view);
    assert!(notch(&mut view), "a short rail scrolls");
    for _ in 0..20 {
        notch(&mut view);
    }
    let end = view.rail_scroll;
    assert!(!notch(&mut view), "and stops at its end without drawing again");
    assert_eq!(view.rail_scroll, end);
}

#[test]
fn back_at_the_start_still_answers_as_a_control_and_does_nothing() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = view();
    draw(&device, &mut view);
    let cell = view.caption_layout().controls.into_iter().find(|control| control.left == 0.0);
    assert!(cell.is_some_and(|cell| cell.right == 44.0), "never a caption to drag");
    assert!(!view.activate(Target::Back, Instant::now()).redraw);
    assert_eq!(view.page, Page::Appearance);
}

#[test]
fn something_just_said_shows_beside_the_trial_s_countdown_and_keep() {
    use crate::ui::copy::Phrase;
    use std::time::Duration;
    let device = RenderDevice::new().expect("a render device");
    let mut view = view();
    view.set_model(crate::ui::settings::model::SettingsModel {
        taskbar: TaskbarFacts { state: TaskbarState::Trial { seconds: 12, updated: false }, ..TaskbarFacts::default() },
        ..view.model.clone()
    });
    let answers = |view: &SettingsView, target| view.hits.iter().any(|(_, hit)| *hit == target);
    view.announce(Phrase::new(crate::ui::settings::copy::SAVED), Some(3), Instant::now());
    draw(&device, &mut view);
    assert!(answers(&view, Target::TrialKeep) && answers(&view, Target::StatusAction), "the line's Undo and Keep both");
    let long_ago = Instant::now().checked_sub(Duration::from_secs(10)).expect("a moment ago");
    view.announce(Phrase::new(crate::ui::settings::copy::SAVED), Some(3), long_ago);
    draw(&device, &mut view);
    assert!(answers(&view, Target::TrialKeep) && !answers(&view, Target::StatusAction), "the question again");
}

#[test]
fn the_rail_s_search_takes_the_text_cursor_and_its_pages_keep_the_arrow() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = view();
    draw(&device, &mut view);
    let middle_of = |target: Target| {
        let (bounds, _) = view.hits.iter().find(|(_, hit)| *hit == target).expect("drawn");
        crate::render::LogicalPoint { x: (bounds.left + bounds.right) / 2.0, y: (bounds.top + bounds.bottom) / 2.0 }
    };
    assert!(view.takes_text_at(middle_of(Target::Search)));
    let page = view.hits.iter().find_map(|(_, hit)| matches!(hit, Target::Nav(_)).then_some(*hit)).expect("a page");
    assert!(!view.takes_text_at(middle_of(page)));
}
