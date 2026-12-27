//! The pages that come before the first one: the program Setup carries is
//! damaged, Hexway started it for an update there is nothing to do for, or the
//! last update's version never started and the one before can go back.

// -- Crate Imports --
use super::copy;
use super::model::{InstallerFacts, NoUpdate};
use super::page::{FooterStart, LineLook, PageSpec, button, empty_page, line};
use super::stop_copy;
use super::target::ButtonId;
use crate::locale::Catalog;
use crate::ui::controls::ButtonKind;

pub(super) fn damaged_page(facts: &InstallerFacts, catalog: &Catalog) -> PageSpec {
    let mut page = empty_page(catalog.text(copy::STOPPED_TITLE).to_owned());
    page.card = vec![
        line(catalog.text(copy::DAMAGED).to_owned(), LineLook::Critical),
        line(catalog.text(copy::NOTHING_INSTALLED).to_owned(), LineLook::Quiet),
    ];
    if facts.download_page {
        page.buttons.push(button(ButtonId::DownloadPage, catalog.text(copy::OPEN_DOWNLOAD_PAGE), ButtonKind::Plain));
    }
    page.buttons.push(button(ButtonId::Close, catalog.text(copy::CLOSE), ButtonKind::Accent).primary().escape());
    page.start = FooterStart::Language;
    page
}

/// Why there is nothing to update, and that nothing changed.
pub(super) fn no_update_page(reason: NoUpdate, facts: &InstallerFacts, catalog: &Catalog) -> PageSpec {
    let mut page = empty_page(catalog.text(stop_copy::NO_UPDATE_TITLE).to_owned());
    let installed = facts.installed.as_deref().unwrap_or_default();
    let why = match reason {
        NoUpdate::Same => catalog.fill(stop_copy::NO_UPDATE_SAME, [&facts.version]),
        NoUpdate::Newer => catalog.fill(stop_copy::NO_UPDATE_NEWER, [installed, &facts.version]),
        NoUpdate::NotInstalled => catalog.text(stop_copy::NO_UPDATE_NOT_INSTALLED).to_owned(),
    };
    let unchanged = catalog.text(stop_copy::NOTHING_CHANGED).to_owned();
    page.card = vec![line(why, LineLook::Reason), line(unchanged, LineLook::Quiet)];
    page.buttons = vec![button(ButtonId::Close, catalog.text(copy::CLOSE), ButtonKind::Accent).primary().escape()];
    page.start = FooterStart::Language;
    page
}

/// The installed version never started since its update: put the one before
/// back, or go on to the first page. Closing keeps it for the next time.
pub(super) fn way_back_page(facts: &InstallerFacts, catalog: &Catalog) -> PageSpec {
    let installed = facts.installed.as_deref().unwrap_or_default();
    let kept = facts.way_back.as_deref().unwrap_or_default();
    let mut page = empty_page(catalog.fill(stop_copy::WAY_BACK_TITLE, [kept]));
    page.card = vec![
        line(catalog.fill(stop_copy::WAY_BACK, [installed]), LineLook::Reason),
        line(catalog.fill(stop_copy::WAY_BACK_NEXT, [kept]), LineLook::Plain),
    ];
    page.buttons = vec![
        button(ButtonId::Close, catalog.text(copy::CLOSE), ButtonKind::Plain).escape(),
        button(ButtonId::GoOn, catalog.text(stop_copy::GO_ON), ButtonKind::Plain),
        button(ButtonId::PutBack, &catalog.fill(stop_copy::PUT_BACK, [kept]), ButtonKind::Accent).primary(),
    ];
    page
}
