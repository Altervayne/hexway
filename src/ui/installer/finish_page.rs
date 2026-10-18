//! The end of a Setup run: installed, updated, repaired or an older version
//! in place, and whether Hexway runs again or opens on Finish. A start
//! Windows refused says so with the one way out it leaves: Try again, the
//! download page for a file an antivirus set aside, or the Windows Start menu
//! when Setup's job kept it from starting Hexway outside it.

// -- Crate Imports --
use super::copy;
use super::model::{FinishCase, FinishProblem, InstallerFacts, InstallerFlow, NotOpened};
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
            let key = if flow == InstallerFlow::Install { copy::BREAKAWAY_FRESH } else { copy::BREAKAWAY_UPDATE };
            page.card.push(line(catalog.text(key).to_owned(), LineLook::Reason));
            page.buttons = vec![close_primary()];
        }
        None if case.reopened => {
            page.card.push(line(catalog.text(copy::FINISH_RUNNING_AGAIN).to_owned(), LineLook::Plain));
            if case.ended {
                page.card.push(line(catalog.text(copy::FINISH_AFTER_END).to_owned(), LineLook::Reason));
            }
            page.buttons = vec![finish()];
        }
        None => {
            if flow == InstallerFlow::Install {
                let key = if case.settings_found { copy::FINISH_SETTINGS_FOUND } else { copy::FINISH_OPENS };
                page.card.push(line(catalog.text(key).to_owned(), LineLook::Plain));
                page.start = FooterStart::Language;
            }
            page.card.push(Part::Row {
                label: catalog.text(copy::FINISH_OPEN_NOW).to_owned(),
                help: Vec::new(),
                check: CheckId::OpenNow,
                on: choices.open_now,
                disabled: false,
                info: false,
                sheet: false,
            });
            page.buttons = vec![finish()];
        }
    }
    page
}
