//! "Win+V opens Hexboard" on the Windows taskbar page and on Hexboard's: absent without
//! Hexboard, dimmed with what it waits on, and a switch on Hexboard's own file.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::{TaskbarFacts, TaskbarState, WinKeySwitch};
use crate::config::{BarStyle, HexboardKey, Module, ModuleSet};
use crate::locale::Catalog;
use crate::ui::settings::content::{RowText, row_text};
use crate::ui::settings::module_rows::BoardRow;
use crate::ui::settings::outcome::SettingsAction;
use crate::ui::settings::pages::Page;
use crate::ui::settings::row_rule::{reason, row_shown};
use crate::ui::settings::rows::{RowId, page_rows};
use crate::ui::settings::target::Target;
use crate::ui::settings::{SettingsModel, SettingsView, copy, test_model};

const WIN_V: RowId = RowId::Board(BoardRow::WinV);

fn with(state: TaskbarState, shortcuts: WinKeySwitch) -> SettingsModel {
    SettingsModel { taskbar: TaskbarFacts { state, shortcuts, ..TaskbarFacts::default() }, ..test_model::model() }
}

fn ready() -> SettingsModel {
    with(TaskbarState::Kept, WinKeySwitch::On)
}

fn words(model: &SettingsModel, page: Page) -> RowText {
    let spec = page_rows(page).iter().find(|spec| spec.id == WIN_V).expect("on the page");
    row_text(model, *spec, None, (false, page, 0), Catalog::english())
}

fn view(model: SettingsModel) -> SettingsView {
    SettingsView::new(model, BarStyle::Premium, Catalog::english())
}

#[test]
fn it_comes_under_hexboard_s_shortcut_and_after_the_switch_it_needs_on_the_windows_taskbar_page() {
    let pages: Vec<Page> = Page::ALL.into_iter().filter(|page| page_rows(*page).iter().any(|spec| spec.id == WIN_V)).collect();
    assert_eq!(pages, [Page::Hexboard, Page::Taskbar]);
    for (page, above) in pages.into_iter().zip([RowId::Board(BoardRow::Hotkey), RowId::WinKeyShortcuts]) {
        let rows = page_rows(page);
        let at = rows.iter().position(|spec| spec.id == WIN_V).expect("on the page");
        assert_eq!(rows[at - 1].id, above);
        assert_eq!(rows[at - 1].group, rows[at].group, "in one card with it");
    }
}

#[test]
fn search_lists_it_once_and_leads_to_hexboard_s_page() {
    for tag in ["en", "fr"] {
        let mut view = view(ready());
        view.set_catalog(Catalog::bundled(tag).expect("bundled"));
        let hits: Vec<Page> = view.find("win+v").iter().filter(|hit| hit.spec.id == WIN_V).map(|hit| hit.page).collect();
        assert_eq!(hits, [Page::Hexboard], "{tag}");
    }
}

#[test]
fn without_hexboard_neither_the_page_nor_search_has_it() {
    let found = |model: SettingsModel| view(model).find("win+v").iter().any(|hit| hit.spec.id == WIN_V);
    let shown = |model: &SettingsModel| [Page::Hexboard, Page::Taskbar].map(|page| row_shown(model, page, 0, WIN_V));
    assert!(shown(&ready()) == [true; 2] && found(ready()));
    let mut without = ready();
    without.modules.added = ModuleSet::ALL.without(Module::Hexboard);
    assert!(shown(&without) == [false; 2] && !found(without));
}

#[test]
fn it_waits_with_its_reason_until_the_taskbar_and_the_shortcuts_are_hexway_s() {
    let english = Catalog::english();
    // On Hexboard's page it leads to where that is changed.
    for (page, link) in [(Page::Taskbar, None), (Page::Hexboard, Some(Page::Taskbar))] {
        let leads = |model: &SettingsModel| reason(model, page, 0, WIN_V).expect("it waits").link;
        for state in [TaskbarState::Beside, TaskbarState::Flow] {
            let model = with(state, WinKeySwitch::On);
            let text = words(&model, page);
            assert!(text.disabled() && text.help == english.text(copy::WORKS_WHILE_REPLACING), "{state:?}: {}", text.help);
            assert_eq!(leads(&model), link);
        }
        for shortcuts in [WinKeySwitch::Off, WinKeySwitch::Locked("[shell] shortcuts = never".to_owned())] {
            let model = with(TaskbarState::Kept, shortcuts);
            let text = words(&model, page);
            assert!(text.disabled() && text.help == english.text(copy::WORKS_WITH_WIN_SHORTCUTS), "{}", text.help);
            assert_eq!(leads(&model), link);
        }
        for state in [TaskbarState::Kept, TaskbarState::Trial { seconds: 9, updated: false }] {
            let text = words(&with(state, WinKeySwitch::On), page);
            assert!(!text.disabled() && text.help == "Instead of Windows' own clipboard history.", "{}", text.help);
        }
    }
}

#[test]
fn it_flips_its_key_in_hexboard_s_file_and_says_no_yes_to_recording() {
    for (on, written, said) in [(false, "true", "Win+V opens Hexboard on"), (true, "false", "Win+V opens Hexboard off")] {
        let mut model = ready();
        model.screen_tools.board.settings.win_v = on;
        let mut view = view(model);
        let SettingsAction::ScreenTool { label, operation, .. } = view.activate(Target::Toggle(WIN_V), Instant::now()).action else {
            panic!("a change to Hexboard's file");
        };
        assert_eq!((operation, label.render(Catalog::english()).as_str()), (HexboardKey::WinV.operation(written), said));
    }
}
