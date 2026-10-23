//! Back over the history as the window builds it: duplicates folded so Back
//! always moves, Forward kept by a click on the page shown, results never
//! doubled, a finished Get started skipped, and a record's door left out of
//! it, the record opening in its own window.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use crate::ui::settings::SettingsView;
use crate::ui::settings::editor::EditorItem;
use crate::ui::settings::outcome::SettingsAction;
use crate::ui::settings::pages::Page;
use crate::ui::settings::rows::RowId;
use crate::ui::settings::target::Target;
use crate::ui::settings::test_model::model_on_screens;
use crate::config::BarStyle;
use crate::locale::Catalog;
use crate::ui::start::{StartKey, StartKeyEvent, StartModifiers};

fn view() -> SettingsView {
    let mut settings = model_on_screens(&Default::default(), 1);
    let item = |section: &str| EditorItem {
        section: section.to_owned(),
        name: section.to_owned(),
        line: String::new(),
        usable: true,
    };
    settings.editor.routines = vec![item("routine.r1")];
    SettingsView::new(settings, BarStyle::Premium, Catalog::english())
}

fn click(view: &mut SettingsView, target: Target) {
    view.activate(target, Instant::now());
}

fn arrow(view: &mut SettingsView, key: StartKey) {
    let event = StartKeyEvent::Pressed { key, modifiers: StartModifiers::default(), repeat: false };
    view.on_key(event, Instant::now());
}

#[test]
fn a_walk_that_comes_back_never_leaves_back_dead() {
    let mut view = view();
    click(&mut view, Target::Nav(Page::Hives));
    arrow(&mut view, StartKey::Down);
    arrow(&mut view, StartKey::Up);
    assert_eq!(view.page, Page::Hives);
    view.go_back();
    assert_eq!(view.page, Page::Appearance, "Back moves at once");
    assert!(!view.can_go_back());
}

#[test]
fn a_click_on_the_page_shown_keeps_forward() {
    let mut view = view();
    click(&mut view, Target::Nav(Page::Bar));
    view.go_back();
    click(&mut view, Target::Nav(Page::Appearance));
    view.go_forward();
    assert_eq!(view.page, Page::Bar);
}

#[test]
fn back_to_the_results_then_another_result_leaves_one_results_step() {
    let mut view = view();
    click(&mut view, Target::Nav(Page::Bar));
    click(&mut view, Target::Search);
    for character in "media".chars() {
        view.on_key(StartKeyEvent::Character(character), Instant::now());
    }
    assert!(view.search_hits.len() > 1);
    click(&mut view, Target::Result(0));
    view.go_back();
    click(&mut view, Target::Result(1));
    view.go_back();
    assert_eq!((view.search.text(), view.focus), ("media", Some(Target::Result(1))));
    view.go_back();
    assert_eq!((view.page, view.search.text()), (Page::Bar, ""), "the results were one step");
}

#[test]
fn back_skips_get_started_once_it_is_done() {
    let mut settings = model_on_screens(&Default::default(), 1);
    settings.get_started = true;
    let mut view = SettingsView::new(settings, BarStyle::Premium, Catalog::english());
    view.go_to(Page::GetStarted);
    click(&mut view, Target::Nav(Page::Bar));
    assert!(view.can_go_back());
    view.model.get_started = false;
    assert!(!view.can_go_back(), "Done took Get started away");
    view.go_back();
    assert_eq!(view.page, Page::Bar);
}

#[test]
fn a_record_s_door_opens_its_window_and_adds_no_step_here() {
    let mut view = view();
    click(&mut view, Target::Nav(Page::Commands));
    let opened = view.activate(Target::Button(RowId::EditorItem(0)), Instant::now()).action;
    assert!(matches!(opened, SettingsAction::OpenRecord(_)), "its own window: {opened:?}");
    assert_eq!((view.page, view.model.editor.view.selected.clone()), (Page::Commands, None));
    view.go_back();
    assert_eq!(view.page, Page::Appearance, "Back leaves the page, never a record");
}
