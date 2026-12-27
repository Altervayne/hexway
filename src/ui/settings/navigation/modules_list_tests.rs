//! The rail's list under Modules as a person meets it, drawn on a real device
//! off screen: what it lists and marks, a visit that opens it, the chevron by
//! pointer and by keyboard, and what each asks to keep.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use crate::config::{BarStyle, Module, ModuleSet};
use crate::locale::Catalog;
use crate::render::theme::Palette;
use crate::render::{LayerPainter, LogicalPoint, RenderDevice};
use crate::ui::settings::outcome::SettingsAction;
use crate::ui::settings::pages::Page;
use crate::ui::settings::rows::RowId;
use crate::ui::settings::target::Target;
use crate::ui::settings::test_model::model_on_screens;
use crate::ui::settings::{ModulesModel, SETTINGS_MINIMUM_SIZE, SettingsPainter, SettingsView};
use crate::ui::start::{StartKey, StartKeyEvent, StartModifiers};

const CLOSE: SettingsAction = SettingsAction::KeepModulesList { closed: true };
const OPEN: SettingsAction = SettingsAction::KeepModulesList { closed: false };

fn view(added: ModuleSet, list_closed: bool) -> SettingsView {
    let mut model = model_on_screens(&Default::default(), 1);
    model.modules = ModulesModel::new(added, list_closed, false);
    SettingsView::new(model, BarStyle::Premium, Catalog::english())
}

fn draw(device: &RenderDevice, view: &mut SettingsView) {
    let palette = Palette::CORRIDOR;
    device
        .draw_pixels(960, 96, |context| SettingsPainter { view, palette: &palette }.paint_base(context))
        .expect("drawn");
}

fn key(view: &mut SettingsView, key: StartKey) -> SettingsAction {
    let event = StartKeyEvent::Pressed { key, modifiers: StartModifiers::default(), repeat: false };
    view.on_key(event, Instant::now()).action
}

fn listed(view: &SettingsView) -> Vec<Page> {
    view.listed_pages().into_iter().map(|item| item.page).filter(|page| page.module().is_some()).collect()
}

fn marked(view: &SettingsView) -> Option<Page> {
    view.marked_page(&view.listed_pages())
}

#[test]
fn a_visit_opens_a_closed_list_and_leaves_the_choice_alone() {
    let mut view = view(ModuleSet::ALL, true);
    view.go_to(Page::Modules);
    assert!(listed(&view).is_empty(), "closed as it was left");
    view.go_to(Page::Hexsnap);
    assert_eq!(listed(&view), [Page::Hexpick, Page::Hexsnap, Page::Hexspan, Page::Hexboard]);
    assert_eq!(marked(&view), Some(Page::Hexsnap));
    assert!(view.model.modules.list_closed, "the choice stays");
    view.go_to(Page::Bar);
    assert!(listed(&view).is_empty(), "closed again once the visit ends");
}

#[test]
fn the_chevron_closes_it_on_a_module_s_page_and_modules_then_carries_the_mark() {
    let mut view = view(ModuleSet::ALL, false);
    view.go_to(Page::Hexsnap);
    assert_eq!(view.activate(Target::Fold(Page::Modules), Instant::now()).action, CLOSE);
    assert_eq!((view.page, listed(&view).len(), marked(&view)), (Page::Hexsnap, 0, Some(Page::Modules)), "the page stays");
    assert_eq!(view.activate(Target::Fold(Page::Modules), Instant::now()).action, OPEN);
    assert_eq!((listed(&view).len(), marked(&view)), (4, Some(Page::Hexsnap)));
    view.activate(Target::Fold(Page::Modules), Instant::now());
    view.activate(Target::Nav(Page::Bar), Instant::now());
    assert_eq!(view.activate(Target::Back, Instant::now()).action, SettingsAction::None);
    assert_eq!((view.page, view.focus), (Page::Hexsnap, Some(Target::Nav(Page::Hexsnap))), "back is a visit of its own");
    assert_eq!(listed(&view).len(), 4);
}

#[test]
fn right_and_left_open_enter_and_close_it_and_up_and_down_walk_what_shows() {
    let mut view = view(ModuleSet::ALL.without(Module::Hexpick), true);
    view.go_to(Page::Keyboard);
    key(&mut view, StartKey::Down);
    assert_eq!((view.page, key(&mut view, StartKey::Left)), (Page::Modules, SettingsAction::None), "closed already");
    assert_eq!(key(&mut view, StartKey::Down), SettingsAction::None);
    assert_eq!(view.page, Page::Taskbar, "past the closed list");
    key(&mut view, StartKey::Up);
    assert_eq!(key(&mut view, StartKey::Right), OPEN);
    assert_eq!((view.page, view.focus), (Page::Modules, Some(Target::Nav(Page::Modules))));
    assert_eq!(key(&mut view, StartKey::Right), SettingsAction::None);
    assert_eq!(view.page, Page::Hexsnap, "the first module added");
    key(&mut view, StartKey::Down);
    assert_eq!(view.page, Page::Hexspan);
    assert_eq!(key(&mut view, StartKey::Left), SettingsAction::None);
    assert_eq!((view.page, view.focus), (Page::Modules, Some(Target::Nav(Page::Modules))));
    assert_eq!(key(&mut view, StartKey::Left), CLOSE);
    let mut bar = self::view(ModuleSet::ALL, false);
    bar.go_to(Page::Bar);
    assert_eq!((key(&mut bar, StartKey::Left), key(&mut bar, StartKey::Right)), (SettingsAction::None, SettingsAction::None));
    assert_eq!(bar.page, Page::Bar, "the other pages answer neither");
}

#[test]
fn walking_from_a_module_s_page_goes_on_from_modules_while_its_list_is_closed() {
    let mut view = view(ModuleSet::ALL, false);
    view.go_to(Page::Hexspan);
    key(&mut view, StartKey::Up);
    assert_eq!(view.page, Page::Hexsnap);
    view.activate(Target::Fold(Page::Modules), Instant::now());
    assert_eq!(view.focus, Some(Target::Nav(Page::Modules)), "the focus follows the mark");
    key(&mut view, StartKey::Down);
    assert_eq!(view.page, Page::Taskbar);
}

#[test]
fn tab_reaches_the_chevron_after_the_rail_and_enter_and_space_use_it() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = view(ModuleSet::ALL, false);
    view.set_size(SETTINGS_MINIMUM_SIZE);
    view.focus = Some(Target::Nav(Page::Appearance));
    draw(&device, &mut view);
    key(&mut view, StartKey::Tab);
    assert_eq!(view.focus, Some(Target::Fold(Page::Modules)), "out of view on the short rail, still the next stop");
    draw(&device, &mut view);
    let (bounds, _) = view.hits.iter().find(|(_, target)| *target == Target::Fold(Page::Modules)).expect("drawn");
    assert_eq!(bounds.height(), 32.0, "scrolled into view");
    assert_eq!(key(&mut view, StartKey::Enter), CLOSE);
    assert_eq!(view.on_key(StartKeyEvent::Character(' '), Instant::now()).action, OPEN);
    assert_eq!((view.page, view.focus), (Page::Appearance, Some(Target::Fold(Page::Modules))), "the page and the focus stay");
}

#[test]
fn the_row_and_its_chevron_answer_apart_and_none_added_has_no_chevron() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = view(ModuleSet::ALL, false);
    draw(&device, &mut view);
    let modules = view.listed_pages().into_iter().find(|item| item.page == Page::Modules).expect("listed");
    let y = modules.plate.top - view.rail_scroll + 16.0;
    assert_eq!(view.hit_at(LogicalPoint { x: 100.0, y }), Some(Target::Nav(Page::Modules)));
    assert_eq!(view.hit_at(LogicalPoint { x: 218.0, y }), Some(Target::Fold(Page::Modules)));
    let mut bare = self::view(ModuleSet::NONE, false);
    draw(&device, &mut bare);
    assert_eq!(bare.hit_at(LogicalPoint { x: 218.0, y }), Some(Target::Nav(Page::Modules)));
    assert!(bare.hits.iter().all(|(_, target)| !matches!(target, Target::Fold(_))));
}

#[test]
fn arriving_on_a_module_s_page_brings_the_whole_list_into_view() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = view(ModuleSet::ALL, true);
    draw(&device, &mut view);
    view.go_to(Page::Hexpick);
    draw(&device, &mut view);
    for page in [Page::Modules, Page::Hexpick, Page::Hexsnap, Page::Hexspan] {
        let (bounds, _) = view.hits.iter().find(|(_, target)| *target == Target::Nav(page)).expect("in view");
        assert_eq!(bounds.height(), if page == Page::Modules { 32.0 } else { 28.0 }, "{page:?} whole");
    }
}

#[test]
fn a_module_not_added_has_no_page_to_go_back_to_and_its_rows_are_found_all_the_same() {
    let mut view = view(ModuleSet::ALL.without(Module::Hexsnap), false);
    let found = |view: &SettingsView, query: &str, row: RowId| view.find(query).iter().any(|hit| hit.spec.id == row);
    assert!(found(&view, "countdown", RowId::Countdown), "they lead to its card");
    assert!(found(&view, "copy format", RowId::CopyFormat));
    view.model.modules.added = ModuleSet::ALL;
    assert!(found(&view, "countdown", RowId::Countdown));
    view.activate(Target::Nav(Page::Hexsnap), Instant::now());
    view.activate(Target::Nav(Page::Bar), Instant::now());
    view.model.modules.added = ModuleSet::NONE;
    view.activate(Target::Back, Instant::now());
    assert_eq!(view.page, Page::Appearance, "past the page that is gone, to the one before it");
}
