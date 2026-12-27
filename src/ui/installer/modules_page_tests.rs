//! When a flow meets the modules page and what it finds there, in English: a
//! fresh install always, an update or a repair once for each module a Setup
//! never offered and after an install that stopped halfway; the boxes as they
//! start, Hexboard's never ticked by what it left; what each state says; the
//! box that deletes a clipboard history left on this PC; the finish page's
//! lines for what of the modules was not done.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use super::InstallerView;
use super::model::{
    FinishCase, FinishProblem, InstallerFacts, InstallerFlow, InstallerModel, InstallerPage, InstallerProgram, ModuleOffer,
    ModulesUndone, NotOpened,
};
use super::page::{Choices, LineLook, PageSpec, Part, page_spec};
use super::target::{ButtonId, CheckId};
use super::tools_page::starting_modules;
use crate::config::BarStyle;
use crate::locale::Catalog;
use crate::ui::glyphs::ModuleLogo;

/// Hexboard's box, and its place in the facts.
pub(super) const BOARD: usize = 3;
const BOARD_BIT: u32 = 1 << BOARD;

/// The four modules, never offered, none installed.
pub(super) fn never_offered() -> Vec<ModuleOffer> {
    let module = |token, name, size| ModuleOffer {
        token,
        name,
        size,
        installed: false,
        offered: false,
        asks_again: false,
        used_here: false,
    };
    vec![
        module("hexpick", "Hexpick", Some(1_468_006)),
        module("hexsnap", "Hexsnap", Some(3_145_728)),
        module("hexspan", "Hexspan", Some(943_718)),
        module("hexboard", "Hexboard", None),
    ]
}

pub(super) fn facts(modules: Vec<ModuleOffer>) -> InstallerFacts {
    InstallerFacts { version: "1.4.0".to_owned(), installed: Some("1.3.2".to_owned()), modules, ..InstallerFacts::default() }
}

/// Facts whose modules were all offered before, Hexboard as `board` says.
pub(super) fn offered(board: bool) -> InstallerFacts {
    let mut modules = never_offered();
    modules.iter_mut().for_each(|module| module.offered = true);
    modules[BOARD].installed = board;
    facts(modules)
}

pub(super) fn model(flow: InstallerFlow, facts: InstallerFacts) -> InstallerModel {
    InstallerModel { program: InstallerProgram::Setup, flow, page: InstallerPage::First, facts }
}

pub(super) fn view(flow: InstallerFlow, facts: InstallerFacts, catalog: &'static Catalog) -> InstallerView {
    InstallerView::new(model(flow, facts), catalog, BarStyle::Premium, Duration::from_millis(500))
}

/// The modules page of `flow` as it first shows.
fn page(flow: InstallerFlow, facts: &InstallerFacts) -> PageSpec {
    let choices = Choices { tools: true, modules: starting_modules(flow, facts), ..Choices::default() };
    page_with(flow, facts, choices)
}

fn page_with(flow: InstallerFlow, facts: &InstallerFacts, choices: Choices) -> PageSpec {
    page_spec(&model(flow, facts.clone()), Choices { tools: true, ..choices }, Catalog::english())
}

/// The primary button of `flow`'s first page.
fn first_primary(flow: InstallerFlow, facts: &InstallerFacts) -> ButtonId {
    let first = page_spec(&model(flow, facts.clone()), Choices::default(), Catalog::english());
    first.buttons.iter().find(|button| button.primary).expect("a primary button").id
}

/// The state under Hexboard's row.
fn board_state(page: &PageSpec) -> Option<&str> {
    page.card.iter().find_map(|part| match part {
        Part::Row { check: CheckId::Module(BOARD), state, .. } => state.as_deref(),
        _ => None,
    })
}

/// The box that deletes the history, when the page has it: whether it is on.
fn delete_box(page: &PageSpec) -> Option<bool> {
    page.card.iter().find_map(|part| match part {
        Part::Check { check: CheckId::DeleteHistory, on, .. } => Some(*on),
        _ => None,
    })
}

#[test]
fn an_update_meets_the_page_until_a_run_ends_and_again_only_for_a_new_module() {
    let mut facts = facts(never_offered());
    for flow in [InstallerFlow::Install, InstallerFlow::Update, InstallerFlow::Repair] {
        // A Setup given up leaves the record as it was, and so meets it again.
        assert_eq!(first_primary(flow, &facts), ButtonId::Next, "{flow:?}");
    }
    assert_eq!(first_primary(InstallerFlow::Older, &facts), ButtonId::Close, "an older version offers none");
    let asked = offered(false);
    for flow in [InstallerFlow::Update, InstallerFlow::Repair] {
        assert_eq!(first_primary(flow, &asked), ButtonId::Begin, "{flow:?}: once");
        let first = page_spec(&model(flow, asked.clone()), Choices::default(), Catalog::english());
        assert_eq!(first.buttons[0].id, ButtonId::ChangeTools);
    }
    facts.modules.iter_mut().for_each(|module| module.offered = module.token != "hexboard");
    assert_eq!(first_primary(InstallerFlow::Update, &facts), ButtonId::Next, "a new module");
    assert_eq!(starting_modules(InstallerFlow::Update, &facts), 0, "unticked");
    let halfway = InstallerFacts { unfinished: true, ..asked };
    assert_eq!(first_primary(InstallerFlow::Repair, &halfway), ButtonId::Next, "asked again after one that stopped");
}

#[test]
fn what_is_installed_or_left_files_starts_ticked_and_hexboard_only_when_installed() {
    let mut facts = facts(never_offered());
    facts.modules[0].installed = true;
    facts.modules[1].used_here = true;
    facts.history_there = true;
    for flow in [InstallerFlow::Update, InstallerFlow::Repair, InstallerFlow::Install] {
        assert_eq!(starting_modules(flow, &facts), 0b0011, "{flow:?}: a history left behind ticks nothing");
    }
    assert_eq!(starting_modules(InstallerFlow::Older, &facts), 0b0001, "no page to say why: the installed alone");
    let rows = page(InstallerFlow::Update, &facts);
    let help = |index: usize| match &rows.card[index] {
        Part::Row { help, .. } => help[1..].to_vec(),
        part => panic!("a row: {part:?}"),
    };
    assert_eq!(help(1), ["You have settings for it here, so it is ticked."]);
    assert!(help(0).is_empty() && help(2).is_empty());
    let unticked = page_with(InstallerFlow::Update, &facts, Choices::default());
    assert!(matches!(&unticked.card[1], Part::Row { help, state: None, .. } if help.len() == 1));
    // Offered before and left out: its files no longer tick it.
    facts.modules[1].offered = true;
    assert_eq!(starting_modules(InstallerFlow::Update, &facts), 0b0001);
    assert_eq!(starting_modules(InstallerFlow::Update, &offered(true)), BOARD_BIT, "installed, it stays ticked");
}

#[test]
fn each_row_has_its_logo_and_hexboard_no_size() {
    let page = page(InstallerFlow::Install, &facts(never_offered()));
    let rows: Vec<_> = page
        .card
        .iter()
        .filter_map(|part| match part {
            Part::Row { logo, label, size, on, .. } => Some((label.as_str(), *logo, size.is_some(), *on)),
            _ => None,
        })
        .collect();
    let expected = [
        ("Hexpick", Some(ModuleLogo::Hexpick), true, false),
        ("Hexsnap", Some(ModuleLogo::Hexsnap), true, false),
        ("Hexspan", Some(ModuleLogo::Hexspan), true, false),
        ("Hexboard", Some(ModuleLogo::Hexboard), false, false),
    ];
    assert_eq!(rows, expected);
}

#[test]
fn the_line_under_the_title_says_what_the_choice_is() {
    let lead = |flow, facts: &InstallerFacts| page(flow, facts).leads[0].0.clone();
    let mut facts = facts(never_offered());
    assert_eq!(lead(InstallerFlow::Install, &facts), "Extra tools for Hexway. Tick only the ones you want.");
    assert_eq!(lead(InstallerFlow::Update, &facts), "From this version on, Hexway runs only the modules you tick.");
    facts.modules[0].offered = true;
    facts.modules[1].offered = true;
    let new = "New in this version: Hexspan, Hexboard. Hexway runs only the modules you tick.";
    assert_eq!(lead(InstallerFlow::Update, &facts), new);
    assert_eq!(lead(InstallerFlow::Repair, &offered(true)), "Hexway runs only the modules you tick.");
}

#[test]
fn unticking_hexboard_says_what_becomes_of_the_history_and_offers_to_delete_it() {
    let mut facts = offered(true);
    let unticked = |facts: &InstallerFacts, delete_history| {
        page_with(InstallerFlow::Repair, facts, Choices { delete_history, ..Choices::default() })
    };
    let none = unticked(&facts, false);
    assert_eq!((board_state(&none), delete_box(&none)), (Some("Hexway stops keeping what you copy."), None));
    facts.history_there = true;
    let kept = page(InstallerFlow::Repair, &facts);
    assert_eq!((board_state(&kept), delete_box(&kept)), (None, None), "it stays: nothing to say or delete");
    let stays = unticked(&facts, false);
    let words = "Hexway stops keeping what you copy. What it kept stays on this PC, encrypted, until you add Hexboard again, \
                 or remove your settings when you uninstall.";
    assert_eq!((board_state(&stays), delete_box(&stays)), (Some(words), Some(false)));
    let goes = unticked(&facts, true);
    let words = "Hexway stops keeping what you copy, and what it kept is deleted.";
    assert_eq!((board_state(&goes), delete_box(&goes)), (Some(words), Some(true)));
}

#[test]
fn a_history_left_behind_is_offered_for_deletion_and_a_stopped_install_asks_again() {
    let mut facts = InstallerFacts { history_there: true, ..offered(false) };
    for flow in [InstallerFlow::Install, InstallerFlow::Update, InstallerFlow::Repair] {
        let left = page(flow, &facts);
        assert_eq!((board_state(&left), delete_box(&left)), (None, Some(false)), "{flow:?}");
    }
    facts.modules[BOARD].asks_again = true;
    facts.unfinished = true;
    let asked = page(InstallerFlow::Repair, &facts);
    let words = "The last install stopped halfway, so tick Hexboard again if you want it.";
    assert_eq!((board_state(&asked), delete_box(&asked)), (Some(words), Some(false)), "unticked, and asked");
    let ticked = page_with(InstallerFlow::Repair, &facts, Choices { modules: BOARD_BIT, ..Choices::default() });
    assert_eq!((board_state(&ticked), delete_box(&ticked)), (None, None));
}

#[test]
fn the_finish_page_says_what_of_the_modules_was_not_done_however_it_ends() {
    let said = |case: FinishCase| -> Vec<String> {
        let ended = InstallerModel { page: InstallerPage::Finish(case), ..model(InstallerFlow::Update, offered(false)) };
        let page = page_spec(&ended, Choices::default(), Catalog::english());
        let lines = page.card.into_iter().filter_map(|part| match part {
            Part::Line { text, look: LineLook::Reason, .. } if text.contains("Setup") => Some(text),
            _ => None,
        });
        lines.collect()
    };
    let added = "Hexboard could not be added. To try again, run Setup again and tick it under Change modules.";
    let left = "The clipboard history was not deleted, or not all of it. To try again, run Setup again and tick its box under \
                Change modules.";
    let out = "The last install stopped halfway, so Hexboard was left out. To add it, run Setup again and tick it under Change modules.";
    let ends = [
        FinishCase::default(),
        FinishCase { reopened: true, ..FinishCase::default() },
        FinishCase { problem: Some(FinishProblem::Breakaway), ..FinishCase::default() },
        FinishCase { problem: Some(FinishProblem::NotOpened(NotOpened::Blocked)), ..FinishCase::default() },
    ];
    for case in ends {
        assert!(said(case).is_empty(), "{case:?}");
        assert_eq!(said(FinishCase { modules: ModulesUndone { not_added: true, ..ModulesUndone::default() }, ..case }), [added]);
        assert_eq!(said(FinishCase { modules: ModulesUndone { left_out: true, ..ModulesUndone::default() }, ..case }), [out]);
        let linked = said(FinishCase { modules: ModulesUndone { history_linked: true, ..ModulesUndone::default() }, ..case });
        assert!(matches!(&linked[..], [text] if text.contains("yourself") && !text.contains("run Setup again")), "{linked:?}");
        assert_eq!(said(FinishCase { modules: ModulesUndone { history_left: true, ..ModulesUndone::default() }, ..case }), [left]);
    }
}
