//! "Win+V opens Hexboard" on the Windows taskbar page: absent without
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
use crate::ui::settings::row_rule::row_shown;
use crate::ui::settings::rows::{RowId, page_rows, spec_of};
use crate::ui::settings::target::Target;
use crate::ui::settings::{SettingsModel, SettingsView, copy, test_model};

const WIN_V: RowId = RowId::Board(BoardRow::WinV);

fn with(state: TaskbarState, shortcuts: WinKeySwitch) -> SettingsModel {
    SettingsModel { taskbar: TaskbarFacts { state, shortcuts, ..TaskbarFacts::default() }, ..test_model::model() }
}

fn ready() -> SettingsModel {
    with(TaskbarState::Kept, WinKeySwitch::On)
}

fn words(model: &SettingsModel) -> RowText {
    row_text(model, spec_of(WIN_V).expect("a row"), None, (false, Page::Taskbar, 0), Catalog::english())
}

fn view(model: SettingsModel) -> SettingsView {
    SettingsView::new(model, BarStyle::Premium, Catalog::english())
}

#[test]
fn it_comes_after_the_switch_it_needs_on_the_windows_taskbar_page_alone() {
    let rows: Vec<RowId> = page_rows(Page::Taskbar).iter().map(|spec| spec.id).collect();
    let at = rows.iter().position(|row| *row == WIN_V).expect("on the page");
    assert_eq!(rows[at - 1], RowId::WinKeyShortcuts);
    let pages = Page::ALL.into_iter().filter(|page| page_rows(*page).iter().any(|spec| spec.id == WIN_V));
    assert_eq!(pages.count(), 1);
}

#[test]
fn without_hexboard_neither_the_page_nor_search_has_it() {
    let found = |model: SettingsModel| view(model).find("win+v").iter().any(|hit| hit.spec.id == WIN_V);
    assert!(row_shown(&ready(), Page::Taskbar, 0, WIN_V) && found(ready()));
    let mut without = ready();
    without.modules.added = ModuleSet::ALL.without(Module::Hexboard);
    assert!(!row_shown(&without, Page::Taskbar, 0, WIN_V) && !found(without));
}

#[test]
fn it_waits_with_its_reason_until_the_taskbar_and_the_shortcuts_are_hexway_s() {
    let english = Catalog::english();
    for state in [TaskbarState::Beside, TaskbarState::Flow] {
        let text = words(&with(state, WinKeySwitch::On));
        assert!(text.disabled() && text.help == english.text(copy::WORKS_WHILE_REPLACING), "{state:?}: {}", text.help);
    }
    for shortcuts in [WinKeySwitch::Off, WinKeySwitch::Locked("[shell] shortcuts = never".to_owned())] {
        let text = words(&with(TaskbarState::Kept, shortcuts));
        assert!(text.disabled() && text.help == english.text(copy::WORKS_WITH_WIN_SHORTCUTS), "{}", text.help);
    }
    for state in [TaskbarState::Kept, TaskbarState::Trial { seconds: 9, updated: false }] {
        let text = words(&with(state, WinKeySwitch::On));
        assert!(!text.disabled() && text.help == "Instead of Windows' own clipboard history.", "{}", text.help);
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
