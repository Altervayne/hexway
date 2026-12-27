//! The Modules page's cards as a person meets them, drawn on a real device off
//! screen: how many across, their words inside them in both languages, what
//! each button does by pointer and by keyboard, and every way to a card.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::{CardsView, MODULES, ModulesBlock};
use super::layout::{ModuleCard, PADDING};
use crate::config::{BarStyle, HotkeySetting, Module, ModuleSet};
use crate::locale::Catalog;
use crate::render::theme::Palette;
use crate::render::{LayerPainter, LogicalPoint, LogicalSize, RenderDevice, TextStyle};
use crate::ui::settings::layout::Block;
use crate::ui::settings::outcome::{HotkeyTarget, SettingsAction};
use crate::ui::settings::pages::Page;
use crate::ui::settings::rows::RowId;
use crate::ui::settings::target::Target;
use crate::ui::settings::test_model::model;
use crate::ui::settings::{
    LineSource, LineState, ListGroup, ModulesModel, SETTINGS_MINIMUM_SIZE, SETTINGS_SIZE, SettingsPainter, SettingsView, ShortcutLine,
    ShortcutsModel,
};
use crate::ui::start::{StartButton, StartKey, StartKeyEvent, StartModifiers, StartPointerEvent};

fn view(tag: &str, added: ModuleSet, size: LogicalSize) -> SettingsView {
    let mut model = model();
    model.modules = ModulesModel::new(added, false, false);
    let mut view = SettingsView::new(model, BarStyle::Premium, Catalog::bundled(tag).expect("bundled"));
    view.set_size(size);
    view.go_to(Page::Modules);
    view
}

fn draw(device: &RenderDevice, view: &mut SettingsView) {
    let palette = Palette::CORRIDOR;
    for _ in 0..2 {
        device
            .draw_pixels(960, 96, |context| {
                for card in cards(view) {
                    let words = card.bounds.width() - PADDING * 2.0;
                    for line in card.what.iter().chain(&card.how) {
                        assert!(context.measure_text(line, TextStyle::Caption).width <= words, "{line}");
                    }
                }
                SettingsPainter { view: &mut *view, palette: &palette }.paint_base(context)
            })
            .expect("drawn");
    }
}

fn cards(view: &SettingsView) -> Vec<ModuleCard> {
    let card = |block: &Block| match block {
        Block::Modules(ModulesBlock::Card(card)) => Some(card.clone()),
        _ => None,
    };
    view.layout.blocks.iter().filter_map(card).collect()
}

fn card(view: &SettingsView, module: Module) -> ModuleCard {
    cards(view).into_iter().find(|card| card.module == module).expect("a card")
}

/// Whether `module`'s card shows whole in the window.
fn in_sight(view: &SettingsView, module: Module) -> bool {
    let (bounds, height) = (card(view, module).bounds, view.regions().viewport.height());
    bounds.top >= view.scroll && bounds.bottom <= view.scroll + height
}

fn click(view: &mut SettingsView, target: Target) -> SettingsAction {
    let (bounds, _) = *view.hits.iter().rev().find(|(_, drawn)| *drawn == target).unwrap_or_else(|| panic!("{target:?} is drawn"));
    let position = LogicalPoint { x: (bounds.left + bounds.right) / 2.0, y: (bounds.top + bounds.bottom) / 2.0 };
    let (now, modifiers, button) = (Instant::now(), StartModifiers::default(), StartButton::Primary);
    view.on_pointer(StartPointerEvent::Moved { position }, now);
    view.on_pointer(StartPointerEvent::Pressed { position, button, modifiers, touch: false }, now);
    view.on_pointer(StartPointerEvent::Released { position, button, modifiers }, now).action
}

fn press(view: &mut SettingsView, key: StartKey) {
    let event = StartKeyEvent::Pressed { key, modifiers: StartModifiers::default(), repeat: false };
    view.on_key(event, Instant::now());
}

fn search(view: &mut SettingsView, query: &str) {
    view.focus = Some(Target::Search);
    for letter in query.chars() {
        view.on_key(StartKeyEvent::Character(letter), Instant::now());
    }
}

#[test]
fn two_cards_fit_across_the_default_window_and_one_the_narrowest_all_in_setup_s_order() {
    let device = RenderDevice::new().expect("a render device");
    for tag in ["en", "fr"] {
        for (size, across) in [(SETTINGS_SIZE, 2), (SETTINGS_MINIMUM_SIZE, 1)] {
            for added in [ModuleSet::NONE, ModuleSet::ALL, ModuleSet::NONE.with(Module::Hexspan)] {
                for open in [None, Some(Module::Hexsnap)] {
                    let mut view = view(tag, added, size);
                    view.model.modules.view.open = open;
                    draw(&device, &mut view);
                    let cards = cards(&view);
                    assert_eq!(cards.iter().map(|card| card.module).collect::<Vec<_>>(), MODULES, "the order never moves");
                    for line in cards.chunks(across) {
                        assert!(line.iter().all(|card| card.bounds.top == line[0].bounds.top && card.bounds.bottom == line[0].bounds.bottom));
                    }
                    assert!(across == 1 || cards[1].bounds.left > cards[0].bounds.right);
                    assert!(cards[across].bounds.top > cards[0].bounds.bottom, "{tag}: {across} across");
                    let says = |module: Module| open == Some(module) && !added.has(module);
                    assert!(cards.iter().all(|card| says(card.module) != card.how.is_empty()), "an added module says nothing of it");
                }
            }
        }
    }
}

#[test]
fn how_to_add_a_module_opens_in_its_card_by_pointer_and_keyboard_one_at_a_time() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = view("en", ModuleSet::NONE.with(Module::Hexspan), SETTINGS_SIZE);
    draw(&device, &mut view);
    assert_eq!(click(&mut view, Target::ModuleButton(Module::Hexpick)), SettingsAction::None);
    draw(&device, &mut view);
    let said = card(&view, Module::Hexpick).how.join(" ");
    assert_eq!(said, "Run the Hexway Setup file again and tick Hexpick. Your settings and saved files stay.");
    click(&mut view, Target::ModuleButton(Module::Hexsnap));
    draw(&device, &mut view);
    assert!(card(&view, Module::Hexpick).how.is_empty() && !card(&view, Module::Hexsnap).how.is_empty());
    view.focus = Some(Target::ModuleButton(Module::Hexsnap));
    press(&mut view, StartKey::Enter);
    draw(&device, &mut view);
    assert!(card(&view, Module::Hexsnap).how.is_empty(), "pressed again, it closes");
    press(&mut view, StartKey::Tab);
    assert_eq!(view.focus, Some(Target::ModuleButton(Module::Hexspan)), "Tab goes on to the next card");
}

#[test]
fn an_added_module_leads_to_its_settings() {
    let device = RenderDevice::new().expect("a render device");
    let pages = [Page::Hexpick, Page::Hexsnap, Page::Hexspan, Page::Hexboard];
    for (module, page) in pages.map(|page| (page.module().expect("a module's"), page)) {
        let mut view = view("en", ModuleSet::ALL, SETTINGS_SIZE);
        draw(&device, &mut view);
        click(&mut view, Target::ModuleButton(module));
        assert_eq!(view.page, page);
        view.activate(Target::Back, Instant::now());
        assert_eq!(view.page, Page::Modules);
    }
}

#[test]
fn a_result_of_a_module_not_added_leads_to_its_card_in_sight_and_ringed_and_back_to_the_results() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = view("en", ModuleSet::NONE, SETTINGS_MINIMUM_SIZE);
    view.go_to(Page::Bar);
    search(&mut view, "countdown");
    draw(&device, &mut view);
    let index = view.search_hits.iter().position(|hit| hit.spec.id == RowId::Countdown).expect("found all the same");
    click(&mut view, Target::Result(index));
    draw(&device, &mut view);
    assert_eq!((view.page, view.focus), (Page::Modules, Some(Target::ModuleButton(Module::Hexsnap))));
    assert!(cards(&view).iter().all(|card| card.pointed == (card.module == Module::Hexsnap)));
    assert!(in_sight(&view, Module::Hexsnap), "scrolled to");
    view.activate(Target::Back, Instant::now());
    assert_eq!((view.search.text(), view.focus), ("countdown", Some(Target::Result(index))));
    view.go_to(Page::Modules);
    assert_eq!(view.model.modules.view, CardsView::default(), "the ring goes with the visit");
}

#[test]
fn the_page_of_a_module_not_added_shows_its_card_and_a_fresh_model_keeps_it() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = view("fr", ModuleSet::NONE, SETTINGS_MINIMUM_SIZE);
    view.activate(Target::Link(RowId::PickHotkey, Page::Hexspan), Instant::now());
    draw(&device, &mut view);
    assert_eq!(view.page, Page::Modules);
    assert!(card(&view, Module::Hexspan).pointed && in_sight(&view, Module::Hexspan));
    let mut fresh = model();
    fresh.modules = ModulesModel::new(ModuleSet::NONE, false, true);
    view.set_model(fresh);
    draw(&device, &mut view);
    assert!(card(&view, Module::Hexspan).pointed, "a change elsewhere leaves it");
    let first = view.layout.blocks.first();
    assert!(matches!(first, Some(Block::Modules(ModulesBlock::Line { marked: true, .. }))), "the record not read is said first");
}

#[test]
fn the_shortcut_of_a_module_not_added_says_so_and_links_to_its_card() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = view("en", ModuleSet::NONE, SETTINGS_SIZE);
    view.model.shortcuts = ShortcutsModel::new(vec![ShortcutLine {
        group: ListGroup::Hexpick,
        source: LineSource::Hotkey { target: HotkeyTarget::Pick, name: None, hotkey: HotkeySetting::Off },
        state: LineState::NotAdded(Module::Hexpick),
    }]);
    view.go_to(Page::Keyboard);
    draw(&device, &mut view);
    let row = view.layout.blocks.iter().find_map(|block| match block {
        Block::Row(row) if row.spec.id == RowId::PickHotkey => Some(row.text.clone()),
        _ => None,
    });
    let text = row.expect("its line");
    assert_eq!(text.help, "Hexpick is not added.");
    assert!(text.held && text.waits.is_some_and(|waits| waits.holds), "dimmed, and its keys take nothing");
    click(&mut view, Target::Link(RowId::PickHotkey, Page::Hexpick));
    assert_eq!(view.page, Page::Modules);
    assert_eq!(view.model.modules.view.pointed, Some(Module::Hexpick));
}
