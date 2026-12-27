//! The first page's folder and options as the mockup sets them, in English:
//! Change... and Default folder on a fresh install only, a refusal under the
//! folder line and Install waiting only when the refused folder is the one
//! shown, the quiet line under the last option, a repair's boxes ticked as
//! recorded, the page for an install that cannot be reached, the end naming a
//! shortcut Windows blocked, and the uninstaller's four first lines.

// -- Crate Imports --
use super::model::{
    FinishCase, FinishProblem, FolderRefusal, FolderRefused, InstallerFacts, InstallerFlow, InstallerModel,
    InstallerPage, InstallerProgram, LinkMissing, LinksMissing,
};
use super::page::{Choices, PageSpec, Part, page_spec};
use super::target::{ButtonId, CheckId};
use crate::locale::Catalog;

fn facts() -> InstallerFacts {
    InstallerFacts {
        version: "1.1.0".to_owned(),
        folder: r"D:\Apps\Hexway".to_owned(),
        size: 9_169_920,
        drive: r"D:\".to_owned(),
        ..InstallerFacts::default()
    }
}

fn spec(flow: InstallerFlow, facts: InstallerFacts, choices: Choices) -> PageSpec {
    let model = InstallerModel { program: InstallerProgram::Setup, flow, page: InstallerPage::First, facts };
    page_spec(&model, choices, Catalog::english())
}

fn fresh_choices() -> Choices {
    Choices { start_menu: true, ..Choices::default() }
}

/// Each option line's box, tick and quiet lines.
fn checks(page: &PageSpec) -> Vec<(CheckId, bool, Vec<String>)> {
    page.card
        .iter()
        .filter_map(|part| match part {
            Part::Check { check, on, below, .. } => Some((*check, *on, below.clone())),
            _ => None,
        })
        .collect()
}

fn begin_disabled(page: &PageSpec) -> bool {
    page.buttons.iter().any(|button| button.id == ButtonId::Begin && button.disabled)
}

#[test]
fn a_fresh_install_offers_the_folder_and_its_options_in_order() {
    let page = spec(InstallerFlow::Install, facts(), fresh_choices());
    let Part::Where { text, default, change, notes, .. } = &page.card[0] else {
        panic!("the folder first: {:?}", page.card);
    };
    assert_eq!(text, r"Installs in D:\Apps\Hexway (8.7 MB).");
    assert!(*change && *default, "not the default folder: both buttons");
    assert!(notes.is_empty());
    let ids: Vec<CheckId> = checks(&page).into_iter().map(|(id, _, _)| id).collect();
    assert_eq!(ids, [CheckId::StartMenu, CheckId::Desktop, CheckId::StartWithWindows, CheckId::LookForUpdates]);
    let [.., Part::Check { .. }, Part::Licence(licence)] = page.card.as_slice() else {
        panic!("looking for updates, then the licence: {:?}", page.card);
    };
    assert_eq!(licence, "Hexway is free software under the AGPL-3.0.");
    let default = spec(InstallerFlow::Install, InstallerFacts { folder_default: true, ..facts() }, fresh_choices());
    assert!(matches!(&default.card[0], Part::Where { default: false, change: true, .. }));
}

#[test]
fn the_quiet_line_sits_under_the_last_option_so_no_box_moves() {
    let off = spec(InstallerFlow::Install, facts(), Choices { start_menu: false, desktop: true, ..Choices::default() });
    let lines = checks(&off);
    assert!(lines[0].2.is_empty() && lines[1].2.is_empty());
    assert_eq!(lines[2].2, ["Windows search will not find Hexway."]);
    let none = spec(InstallerFlow::Install, facts(), Choices::default());
    assert_eq!(checks(&none)[2].2, ["With none of these, you open Hexway from its folder."]);
    let repair = spec(InstallerFlow::Repair, facts(), Choices::default());
    let lines = checks(&repair);
    assert_eq!(lines.len(), 2, "no Start with Windows on a repair");
    assert_eq!(lines[1].2, ["Windows search will not find Hexway."], "under the desktop line");
}

#[test]
fn a_refusal_shows_under_the_folder_and_holds_install_only_for_the_folder_shown() {
    let picked = FolderRefused { refusal: FolderRefusal::NotEmpty, folder: r"D:\Tools\Hexway".to_owned(), shown: false };
    let page = spec(InstallerFlow::Install, InstallerFacts { refused: Some(picked), ..facts() }, fresh_choices());
    let Part::Where { notes, .. } = &page.card[0] else {
        panic!("the folder first");
    };
    assert_eq!(notes[0].text, r"D:\Tools\Hexway already holds files. Pick an empty folder or make a new one.");
    assert!(!notes[0].try_again);
    assert!(!begin_disabled(&page), "the folder shown is still good");
    let probed = FolderRefused { refusal: FolderRefusal::HardLinks, folder: r"G:\Hexway".to_owned(), shown: true };
    let page = spec(InstallerFlow::Install, InstallerFacts { refused: Some(probed), ..facts() }, fresh_choices());
    assert!(begin_disabled(&page), "Install waits for another pick or Default folder");
}

#[test]
fn update_and_repair_show_the_installed_folder_with_no_button_and_repair_ticks_as_recorded() {
    let update = spec(InstallerFlow::Update, InstallerFacts { installed: Some("1.0.0".to_owned()), ..facts() }, fresh_choices());
    assert!(update.card.iter().any(|part| matches!(part, Part::Where { change: false, default: false, .. })));
    let asked: Vec<CheckId> = checks(&update).into_iter().map(|(id, _, _)| id).collect();
    assert_eq!(asked, [CheckId::LookForUpdates], "an update asks nothing else");
    let recorded = InstallerFacts { start_menu_recorded: true, desktop_recorded: false, ..facts() };
    let model = InstallerModel { program: InstallerProgram::Setup, flow: InstallerFlow::Repair, page: InstallerPage::First, facts: recorded };
    let fresh = InstallerModel { flow: InstallerFlow::Install, ..model.clone() };
    let mut choices = Choices::default();
    choices.follow_flow(None, &fresh);
    assert!(choices.start_menu && !choices.desktop, "a fresh install: the Start menu entry alone");
    choices.desktop = true;
    choices.follow_flow(Some(InstallerFlow::Install), &model);
    assert!(choices.start_menu && !choices.desktop, "a repair: as recorded");
    choices.follow_flow(Some(InstallerFlow::Repair), &fresh);
    assert!(choices.start_menu && choices.desktop, "back on Default folder: the person's own ticks");
}

#[test]
fn an_install_that_cannot_be_reached_offers_try_again_and_install_again() {
    let page = spec(InstallerFlow::Install, InstallerFacts { unreachable: Some(r"E:\Apps\Hexway".to_owned()), ..facts() }, fresh_choices());
    assert_eq!(page.heading, "Hexway's folder cannot be reached");
    let ids: Vec<ButtonId> = page.buttons.iter().map(|button| button.id).collect();
    assert_eq!(ids, [ButtonId::Cancel, ButtonId::InstallAgain, ButtonId::TryAgain]);
    assert!(page.buttons[2].primary && page.buttons[0].escape);
}

#[test]
fn the_end_names_a_shortcut_windows_blocked_and_the_folder_when_there_is_no_start_entry() {
    let model = |case| InstallerModel {
        program: InstallerProgram::Setup,
        flow: InstallerFlow::Install,
        page: InstallerPage::Finish(case),
        facts: facts(),
    };
    let words = |missing: LinksMissing| {
        let page = page_spec(&model(FinishCase { missing, ..FinishCase::default() }), Choices::default(), Catalog::english());
        page.card
            .iter()
            .filter_map(|part| match part {
                Part::Line { text, .. } => Some(text.clone()),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let blocked = words(LinksMissing { start_menu: None, desktop: Some(LinkMissing::Blocked) });
    assert!(blocked.contains(&"The desktop shortcut could not be added; Windows blocked it.".to_owned()), "{blocked:?}");
    let failed = words(LinksMissing { start_menu: Some(LinkMissing::Failed), desktop: None });
    assert!(failed.contains(&"The Start menu entry could not be added.".to_owned()), "Windows named only when it refused");
    let breakaway = FinishCase { problem: Some(FinishProblem::Breakaway), no_start_entry: true, ..FinishCase::default() };
    let page = page_spec(&model(breakaway), Choices::default(), Catalog::english());
    assert!(matches!(&page.card[0], Part::Line { text, .. } if text == "Hexway is installed; open it from its folder."));
    let ids: Vec<ButtonId> = page.buttons.iter().map(|button| button.id).collect();
    assert_eq!(ids, [ButtonId::OpenFolder, ButtonId::Close]);
}

#[test]
fn the_uninstaller_names_the_shortcuts_and_start_with_windows_only_when_there() {
    let first = |shortcuts_there, sign_in_this| {
        let facts = InstallerFacts { shortcuts_there, sign_in_this, ..facts() };
        let model = InstallerModel {
            program: InstallerProgram::Uninstaller,
            flow: InstallerFlow::Uninstall,
            page: InstallerPage::First,
            facts,
        };
        match &page_spec(&model, Choices::default(), Catalog::english()).card[0] {
            Part::Line { text, .. } => text.clone(),
            other => panic!("{other:?}"),
        }
    };
    assert_eq!(first(true, true), "Removes Hexway, its shortcuts and Start with Windows.");
    assert_eq!(first(true, false), "Removes Hexway and its shortcuts.");
    assert_eq!(first(false, true), "Removes Hexway and Start with Windows.");
    assert_eq!(first(false, false), "Removes Hexway.");
}
