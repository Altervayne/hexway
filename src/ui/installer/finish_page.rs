//! The end of a Setup run: installed, updated, repaired or an older version
//! in place, and whether Hexway runs again or opens on Finish; a fresh install
//! says that Hexway is in Installed apps now. A start
//! Windows refused says so with the one way out it leaves: Try again, the
//! download page for a file an antivirus set aside, or the Windows Start menu
//! when Setup's job kept it from starting Hexway outside it, or the folder
//! when there is no Start menu entry. A shortcut Windows refused, Hexboard when
//! it could not be added or was left out and a clipboard history that could not be
//! deleted are named, with what the person can do; the install stands all the same.

// -- Crate Imports --
use super::copy;
use super::model::{FinishCase, FinishProblem, InstallerFacts, InstallerFlow, LinkMissing, NotOpened};
use super::page::{Choices, FooterStart, LineLook, PageSpec, Part, button, empty_page, line};
use super::target::{ButtonId, CheckId};
use crate::locale::Catalog;
use crate::ui::controls::ButtonKind;

/// The finish page of `flow` that ended as `case`.
pub(super) fn finish_page(
    flow: InstallerFlow,
    facts: &InstallerFacts,
    case: FinishCase,
    choices: Choices,
    catalog: &Catalog,
) -> PageSpec {
    let version = facts.version.as_str();
    let heading = match (flow, case.problem) {
        (InstallerFlow::Install, _) | (_, Some(FinishProblem::NotOpened(_))) => {
            catalog.text(copy::FINISH_INSTALLED).to_owned()
        }
        (InstallerFlow::Older, _) => catalog.fill(copy::FINISH_INSTALLED_VERSION, [version]),
        (InstallerFlow::Repair, None) => catalog.text(copy::FINISH_REPAIRED).to_owned(),
        _ if facts.other_build => catalog.fill(copy::FINISH_UPDATED_BUILD, [version]),
        _ => catalog.fill(copy::FINISH_UPDATED, [version]),
    };
    let mut page = empty_page(heading);
    let finish = || button(ButtonId::Finish, catalog.text(copy::FINISH), ButtonKind::Accent).primary().escape();
    let close_primary = || button(ButtonId::Close, catalog.text(copy::CLOSE), ButtonKind::Accent).primary().escape();
    match case.problem {
        Some(FinishProblem::NotOpened(reason)) => {
            let words = catalog.text(match reason {
                NotOpened::Blocked => copy::REASON_BLOCKED,
                NotOpened::Removed => copy::REASON_REMOVED,
            });
            page.card.push(line(catalog.fill(copy::NOT_OPENED, [words]), LineLook::Critical));
            modules_lines(case, &mut page.card, catalog);
            page.buttons = match reason {
                // The file is gone: starting it again cannot work, a fresh
                // download can.
                NotOpened::Removed => {
                    let mut buttons = Vec::new();
                    if facts.download_page {
                        buttons.push(button(
                            ButtonId::DownloadPage,
                            catalog.text(copy::OPEN_DOWNLOAD_PAGE),
                            ButtonKind::Plain,
                        ));
                    }
                    buttons.push(close_primary());
                    buttons
                }
                NotOpened::Blocked => vec![
                    button(ButtonId::Close, catalog.text(copy::CLOSE), ButtonKind::Plain).escape(),
                    button(ButtonId::TryAgain, catalog.text(copy::TRY_AGAIN), ButtonKind::Accent).primary(),
                ],
            };
        }
        Some(FinishProblem::Breakaway) => {
            // With no Start menu entry, the way in is the folder.
            let key = match (flow == InstallerFlow::Install, case.no_start_entry) {
                (true, false) => copy::BREAKAWAY_FRESH,
                (false, false) => copy::BREAKAWAY_UPDATE,
                (true, true) => copy::BREAKAWAY_FRESH_FOLDER,
                (false, true) => copy::BREAKAWAY_UPDATE_FOLDER,
            };
            page.card.push(line(catalog.text(key).to_owned(), LineLook::Reason));
            modules_lines(case, &mut page.card, catalog);
            page.buttons = vec![close_primary()];
            if case.no_start_entry {
                page.buttons.insert(0, button(ButtonId::OpenFolder, catalog.text(copy::OPEN_FOLDER), ButtonKind::Plain));
            }
        }
        None if case.reopened => {
            page.card.push(line(catalog.text(copy::FINISH_RUNNING_AGAIN).to_owned(), LineLook::Plain));
            if case.ended {
                page.card.push(line(catalog.text(copy::FINISH_AFTER_END).to_owned(), LineLook::Reason));
            }
            missing_lines(case, &mut page.card, catalog);
            modules_lines(case, &mut page.card, catalog);
            page.buttons = vec![finish()];
        }
        None => {
            if flow == InstallerFlow::Install {
                let key = if case.settings_found { copy::FINISH_SETTINGS_FOUND } else { copy::FINISH_OPENS };
                page.card.push(line(catalog.text(key).to_owned(), LineLook::Plain));
                page.card.push(line(catalog.text(copy::INSTALL_ADDS).to_owned(), LineLook::Quiet));
                page.start = FooterStart::Language;
            }
            missing_lines(case, &mut page.card, catalog);
            modules_lines(case, &mut page.card, catalog);
            page.card.push(Part::Row {
                logo: None,
                label: catalog.text(copy::FINISH_OPEN_NOW).to_owned(),
                help: Vec::new(),
                check: CheckId::OpenNow,
                on: choices.open_now,
                disabled: false,
                info: false,
                sheet: false,
                size: None,
                state: None,
            });
            page.buttons = vec![finish()];
        }
    }
    page
}

/// A line for each shortcut that could not be written: the install stands
/// without it. Windows is named only when it denied the write.
fn missing_lines(case: FinishCase, card: &mut Vec<Part>, catalog: &Catalog) {
    let missing = [
        (case.missing.start_menu, copy::START_MENU_BLOCKED, copy::START_MENU_MISSING),
        (case.missing.desktop, copy::DESKTOP_BLOCKED, copy::DESKTOP_MISSING),
    ];
    for (why, blocked, failed) in missing {
        let key = match why {
            Some(LinkMissing::Blocked) => blocked,
            Some(LinkMissing::Failed) => failed,
            None => continue,
        };
        card.push(line(catalog.text(key).to_owned(), LineLook::Reason));
    }
}

/// A line for what of the modules was not done, with what the person can do.
fn modules_lines(case: FinishCase, card: &mut Vec<Part>, catalog: &Catalog) {
    let undone = [
        (case.modules.not_added, copy::HEXBOARD_NOT_ADDED),
        (case.modules.left_out, copy::HEXBOARD_LEFT_OUT),
        (case.modules.history_left, copy::HISTORY_LEFT),
        (case.modules.history_linked, copy::HISTORY_LINKED),
    ];
    for (_, key) in undone.into_iter().filter(|(left, _)| *left) {
        card.push(line(catalog.text(key).to_owned(), LineLook::Reason));
    }
}
