//! The modules page, shown only when Setup carries a module. A fresh install
//! meets it with Next from the first page, and so does an update or a repair
//! when a module was never put before the person, or when an install stopped
//! halfway; otherwise those two open it with Change modules. A row per module,
//! its logo first, its help naming what it does, its size before the checkbox
//! when it has a program of its own. Ticked at first: what is installed, and
//! what was never offered and left files here, which the row says. Unticking
//! an installed one says under it what that takes away, with no confirm. While
//! Hexboard is unticked and its clipboard history is still on this PC, a box
//! under it, unticked, offers to delete that. A quiet line says Setup run
//! again changes them later. Back returns to the first page, whose boxes the
//! run takes with these.

// -- Crate Imports --
use super::copy;
use super::model::{InstallerFacts, InstallerFlow};
use super::page::{Choices, FooterButton, FooterStart, LineLook, PageSpec, Part, line, megabytes};
use super::target::{ButtonId, CheckId};
use crate::locale::{Catalog, TextKey};
use crate::ui::controls::ButtonKind;
use crate::ui::glyphs::ModuleLogo;

/// A module Setup carries, as its row on the modules page shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModuleOffer {
    /// Its record token, which picks its logo and its help line.
    pub token: &'static str,
    pub name: &'static str,
    /// What its program takes, in bytes; none for a module that is part of
    /// Hexway's own.
    pub size: Option<u64>,
    /// It is installed in the folder now.
    pub installed: bool,
    /// A Setup before put it before the person.
    pub offered: bool,
    /// An install that stopped halfway lists it, and it may have been on its
    /// way out: it counts as not installed, and the person is asked again.
    pub asks_again: bool,
    /// It left a file of its own on this PC.
    pub used_here: bool,
}

impl ModuleOffer {
    /// Whether it starts ticked only for the files it left here.
    fn ticked_by_its_files(&self) -> bool {
        self.used_here && !self.installed && !self.offered
    }
}

/// The record token of the module that keeps the clipboard history.
const HEXBOARD: &str = "hexboard";

/// Each module's logo and help line, by its record token.
const MODULE_ROWS: [(&str, ModuleLogo, TextKey); 4] = [
    ("hexpick", ModuleLogo::Hexpick, copy::TOOLS_HEXPICK),
    ("hexsnap", ModuleLogo::Hexsnap, copy::TOOLS_HEXSNAP),
    ("hexspan", ModuleLogo::Hexspan, copy::TOOLS_HEXSPAN),
    (HEXBOARD, ModuleLogo::Hexboard, copy::TOOLS_HEXBOARD),
];

/// Whether `flow` goes through the modules page rather than only offering
/// it. A run that ends marks every module offered, so once is enough.
pub(super) fn meets_modules(flow: InstallerFlow, facts: &InstallerFacts) -> bool {
    !facts.modules.is_empty()
        && match flow {
            InstallerFlow::Install => true,
            InstallerFlow::Update | InstallerFlow::Repair => {
                facts.unfinished || facts.modules.iter().any(|module| !module.offered)
            }
            InstallerFlow::Older | InstallerFlow::Uninstall => false,
        }
}

/// The modules' boxes as `flow` starts them: what is installed, which a run
/// that never shows the page keeps, and on a page the flow meets, what was
/// never offered and left files here.
pub(super) fn starting_modules(flow: InstallerFlow, facts: &InstallerFacts) -> u32 {
    let met = meets_modules(flow, facts);
    let ticked = facts.modules.iter().enumerate();
    let ticked = ticked.filter(|(_, module)| module.installed || (met && module.ticked_by_its_files()));
    ticked.fold(0, |bits, (index, _)| bits | 1 << index)
}

/// Whether the module at `index` of `facts` keeps the clipboard history.
pub(super) fn keeps_history(facts: &InstallerFacts, index: usize) -> bool {
    facts.modules.get(index).is_some_and(|module| module.token == HEXBOARD)
}

/// The modules page of `flow`.
pub(in crate::ui) fn tools_page(
    flow: InstallerFlow,
    facts: &InstallerFacts,
    choices: Choices,
    catalog: &Catalog,
) -> PageSpec {
    let mut card = Vec::new();
    for (index, module) in facts.modules.iter().enumerate() {
        let ticked = choices.modules & (1 << index) != 0;
        card.push(module_row(index, module, facts, choices, catalog));
        if keeps_history(facts, index) && !ticked && facts.history_there {
            card.push(Part::Check {
                label: catalog.text(copy::TOOLS_DELETE_HISTORY).to_owned(),
                aside: None,
                below: vec![catalog.text(copy::TOOLS_DELETE_HISTORY_HELP).to_owned()],
                check: CheckId::DeleteHistory,
                on: choices.delete_history,
                disabled: facts.elevated,
                under_logo: true,
            });
        }
    }
    card.push(line(catalog.text(copy::TOOLS_LATER).to_owned(), LineLook::Quiet));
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
        ..plain(ButtonId::Begin, match flow {
            InstallerFlow::Install => copy::INSTALL,
            InstallerFlow::Repair => copy::REPAIR,
            _ => copy::UPDATE,
        })
    };
    PageSpec {
        heading: catalog.text(copy::TOOLS_TITLE).to_owned(),
        leads: vec![(lead(flow, facts, catalog), true)],
        card,
        progress: None,
        failure: Vec::new(),
        start: FooterStart::Language,
        buttons: vec![plain(ButtonId::Back, copy::BACK), plain(ButtonId::Cancel, copy::CANCEL), begin],
    }
}

/// The line under the title: what the page is, that the choice begins with
/// this version when no Setup asked before, or which modules are new.
fn lead(flow: InstallerFlow, facts: &InstallerFacts, catalog: &Catalog) -> String {
    if flow == InstallerFlow::Install {
        return catalog.text(copy::TOOLS_LEAD).to_owned();
    }
    let new: Vec<&str> = facts.modules.iter().filter(|module| !module.offered).map(|module| module.name).collect();
    if new.is_empty() {
        catalog.text(copy::TOOLS_LEAD_CHANGE).to_owned()
    } else if new.len() == facts.modules.len() {
        catalog.text(copy::TOOLS_LEAD_FIRST).to_owned()
    } else {
        catalog.fill(copy::TOOLS_LEAD_NEW, [&new.join(", ")])
    }
}

/// The row of `module`, at `index` of the facts.
fn module_row(index: usize, module: &ModuleOffer, facts: &InstallerFacts, choices: Choices, catalog: &Catalog) -> Part {
    let ticked = choices.modules & (1 << index) != 0;
    let row = MODULE_ROWS.iter().find(|(token, ..)| *token == module.token);
    let mut help: Vec<String> = row.iter().map(|(_, _, key)| catalog.text(*key).to_owned()).collect();
    if ticked && module.ticked_by_its_files() {
        help.push(catalog.text(copy::TOOLS_USED_HERE).to_owned());
    }
    // What the box as it stands takes away.
    let state = if ticked {
        None
    } else if module.asks_again {
        Some(catalog.fill(copy::TOOLS_ASKS_AGAIN, [module.name]))
    } else if !module.installed {
        None
    } else if !keeps_history(facts, index) {
        Some(catalog.fill(copy::TOOLS_REMOVES, [module.name]))
    } else {
        let key = match (facts.history_there, choices.delete_history) {
            (false, _) => copy::TOOLS_STOPS_KEEPING,
            (true, false) => copy::TOOLS_HISTORY_STAYS,
            (true, true) => copy::TOOLS_HISTORY_GOES,
        };
        Some(catalog.text(key).to_owned())
    };
    Part::Row {
        logo: row.map(|(_, logo, _)| *logo),
        label: module.name.to_owned(),
        help,
        check: CheckId::Module(index),
        on: ticked,
        disabled: facts.elevated,
        info: false,
        sheet: false,
        size: module.size.map(|bytes| megabytes(bytes, catalog)),
        state,
    }
}
