//! The screen tools page, shown only when Setup carries a module: a fresh
//! install reaches it with Next from the first page, an update with Change
//! screen tools. A row per module, its help naming what it holds, its size
//! before the checkbox; a fresh install starts each unticked, an update as
//! installed, and unticking an installed one says under it what that
//! removes, with no confirm. Back returns to the first page, whose boxes the
//! run takes with these.

// -- Crate Imports --
use super::copy;
use super::model::{InstallerFacts, InstallerFlow};
use super::page::{Choices, FooterButton, FooterStart, PageSpec, Part, megabytes};
use super::target::{ButtonId, CheckId};
use crate::locale::{Catalog, TextKey};
use crate::ui::controls::ButtonKind;

/// A module Setup carries, as its row on the screen tools page shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModuleOffer {
    /// Its record token, which picks its help line.
    pub token: &'static str,
    pub name: &'static str,
    /// What its program takes, in bytes.
    pub size: u64,
    /// It is installed in the folder now.
    pub installed: bool,
}

/// Each module's help line, by its record token.
const MODULE_HELP: [(&str, TextKey); 1] = [("hexpick", copy::TOOLS_HEXPICK)];

/// The screen tools page of `flow`.
pub(in crate::ui) fn tools_page(
    flow: InstallerFlow,
    facts: &InstallerFacts,
    choices: Choices,
    catalog: &Catalog,
) -> PageSpec {
    let card = facts
        .modules
        .iter()
        .enumerate()
        .map(|(index, module)| {
            let ticked = choices.modules & (1 << index) != 0;
            let help = MODULE_HELP.iter().filter(|(token, _)| *token == module.token);
            Part::Row {
                label: module.name.to_owned(),
                help: help.map(|(_, key)| catalog.text(*key).to_owned()).collect(),
                check: CheckId::Module(index),
                on: ticked,
                disabled: facts.elevated,
                info: false,
                sheet: false,
                size: Some(megabytes(module.size, catalog)),
                state: (module.installed && !ticked).then(|| catalog.fill(copy::TOOLS_REMOVES, [module.name])),
            }
        })
        .collect();
    let fresh = flow == InstallerFlow::Install;
    // A fresh install waits while its drive is short of room or the folder
    // shown was refused, as on the first page.
    let blocked = fresh && (facts.space_short || facts.refused.as_ref().is_some_and(|refused| refused.shown));
    let plain = |id, key| FooterButton {
        id,
        label: catalog.text(key).to_owned(),
        kind: ButtonKind::Plain,
        disabled: false,
        primary: false,
        escape: id == ButtonId::Cancel,
    };
    let begin = FooterButton {
        kind: ButtonKind::Accent,
        disabled: facts.elevated || blocked,
        primary: true,
        ..plain(ButtonId::Begin, if fresh { copy::INSTALL } else { copy::UPDATE })
    };
    PageSpec {
        heading: catalog.text(copy::TOOLS_TITLE).to_owned(),
        leads: vec![(catalog.text(copy::TOOLS_LEAD).to_owned(), true)],
        card,
        progress: None,
        failure: Vec::new(),
        start: FooterStart::Language,
        buttons: vec![plain(ButtonId::Back, copy::BACK), plain(ButtonId::Cancel, copy::CANCEL), begin],
    }
}
