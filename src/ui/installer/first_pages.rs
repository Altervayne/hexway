//! Setup's first page, which changes with what is installed: a fresh install
//! (where it goes, shown not asked, and Start with Windows), an update over
//! an older Hexway (what the person will see while it runs, and what a busy
//! Hexway loses), a repair of the same version, and an older version, whose
//! primary button is Close. Each says first when an install was left half
//! done, and a Setup run as administrator says so and installs nothing.

// -- Crate Imports --
use super::copy;
use super::model::{InstallerFacts, InstallerFlow};
use super::page::{
    Choices, FooterButton, FooterStart, LineLook, PageSpec, Part, busy_line, line, megabytes,
};
use super::target::{ButtonId, CheckId};
use crate::locale::Catalog;
use crate::ui::controls::ButtonKind;

/// The first page of `flow`.
pub(in crate::ui) fn first_page(
    flow: InstallerFlow,
    facts: &InstallerFacts,
    choices: Choices,
    catalog: &Catalog,
) -> PageSpec {
    let version = facts.version.as_str();
    let installed = facts.installed.clone().unwrap_or_default();
    let mut card = Vec::new();
    if facts.unfinished {
        card.push(line(catalog.text(copy::UNFINISHED).to_owned(), LineLook::Reason));
    }
    if facts.elevated {
        card.push(line(catalog.text(copy::ELEVATED).to_owned(), LineLook::Critical));
    }
    let (heading, begin, leads) = match flow {
        InstallerFlow::Update => {
            card.push(line(catalog.fill(copy::UPDATE_INSTALLED, [&installed]), LineLook::Plain));
            card.push(line(catalog.text(copy::UPDATE_SETTINGS).to_owned(), LineLook::Plain));
            running_lines(facts, &mut card, catalog);
            card.extend(busy_line(facts.busy, catalog));
            (catalog.fill(copy::UPDATE_TITLE, [version]), copy::UPDATE, Vec::new())
        }
        InstallerFlow::Repair => {
            card.push(line(catalog.text(copy::REPAIR_HELP).to_owned(), LineLook::Plain));
            if facts.running {
                card.push(line(catalog.text(copy::UPDATE_RUNNING).to_owned(), LineLook::Plain));
            }
            if facts.holding {
                card.push(line(catalog.text(copy::UPDATE_HOLDING).to_owned(), LineLook::Plain));
            }
            (catalog.fill(copy::REPAIR_TITLE, [version]), copy::REPAIR, Vec::new())
        }
        InstallerFlow::Older => {
            card.push(line(catalog.fill(copy::OLDER_VERSIONS, [&installed, version]), LineLook::Plain));
            card.push(line(catalog.text(copy::OLDER_SCHEMA).to_owned(), LineLook::Plain));
            return older_page(card, facts, catalog);
        }
        InstallerFlow::Install | InstallerFlow::Uninstall => {
            install_card(facts, choices, &mut card, catalog);
            let leads = vec![
                (catalog.text(copy::INSTALL_WHAT).to_owned(), false),
                (catalog.text(copy::INSTALL_PROMISE).to_owned(), true),
            ];
            (catalog.fill(copy::INSTALL_TITLE, [version]), copy::INSTALL, leads)
        }
    };
    let begin = FooterButton {
        id: ButtonId::Begin,
        label: catalog.text(begin).to_owned(),
        kind: ButtonKind::Accent,
        disabled: facts.elevated || (flow == InstallerFlow::Install && facts.space_short),
        primary: true,
        escape: false,
    };
    // A repair's way out is Close; elsewhere Cancel, or Close when Setup
    // refuses to run.
    let leave = if facts.elevated || flow == InstallerFlow::Repair { ButtonId::Close } else { ButtonId::Cancel };
    let leave_words = catalog.text(if leave == ButtonId::Close { copy::CLOSE } else { copy::CANCEL });
    PageSpec {
        heading,
        leads,
        card,
        progress: None,
        failure: Vec::new(),
        start: FooterStart::Language,
        buttons: vec![plain(leave, leave_words, true), begin],
    }
}

fn plain(id: ButtonId, label: &str, escape: bool) -> FooterButton {
    FooterButton { id, label: label.to_owned(), kind: ButtonKind::Plain, disabled: false, primary: false, escape }
}

/// The fresh install's facts: where it goes and what it adds, a copy
/// running elsewhere, and Start with Windows.
fn install_card(facts: &InstallerFacts, choices: Choices, card: &mut Vec<Part>, catalog: &Catalog) {
    let size = megabytes(facts.size, catalog);
    let refusal = facts.space_short.then(|| {
        let free = megabytes(facts.free.unwrap_or(0), catalog);
        catalog.fill(copy::SPACE, [&size, &facts.drive, &free])
    });
    card.push(Part::Line {
        text: catalog.fill(copy::INSTALL_WHERE, [&facts.folder, &size]),
        look: LineLook::Plain,
        refusal,
        paths: Vec::new(),
    });
    card.push(line(catalog.text(copy::INSTALL_ADDS).to_owned(), LineLook::Plain));
    if let Some(folder) = &facts.other_folder {
        card.push(line(catalog.fill(copy::OTHER_FOLDER, [folder]), LineLook::Plain));
    }
    let mut help = vec![catalog.text(copy::START_WITH_WINDOWS_HELP).to_owned()];
    // A value the person turned on for another copy: kept on, pointed at
    // this install.
    if facts.run_other && choices.start_with_windows {
        help.push(catalog.text(copy::RUN_REPOINTED).to_owned());
    }
    card.push(Part::Row {
        label: catalog.text(copy::START_WITH_WINDOWS).to_owned(),
        help,
        check: CheckId::StartWithWindows,
        on: choices.start_with_windows,
        disabled: facts.elevated,
        info: false,
        sheet: false,
    });
}

/// What the person sees of the running Hexway during an update: a copy
/// running elsewhere gives way to the installed one, and Start with Windows
/// follows it.
fn running_lines(facts: &InstallerFacts, card: &mut Vec<Part>, catalog: &Catalog) {
    if let Some(folder) = &facts.other_folder {
        card.push(line(catalog.fill(copy::OTHER_FOLDER, [folder]), LineLook::Plain));
    } else if facts.running {
        card.push(line(catalog.text(copy::UPDATE_RUNNING).to_owned(), LineLook::Plain));
    }
    if facts.run_other {
        card.push(line(catalog.text(copy::RUN_REPOINTED).to_owned(), LineLook::Quiet));
    }
    if facts.holding {
        card.push(line(catalog.text(copy::UPDATE_HOLDING).to_owned(), LineLook::Plain));
    }
}

/// An older version: Close is the primary, and installing it anyway asks.
fn older_page(card: Vec<Part>, facts: &InstallerFacts, catalog: &Catalog) -> PageSpec {
    let anyway = FooterButton {
        disabled: facts.elevated,
        ..plain(ButtonId::Anyway, &catalog.fill(copy::OLDER_ANYWAY, [&facts.version]), false)
    };
    let close = FooterButton {
        kind: ButtonKind::Accent,
        primary: true,
        ..plain(ButtonId::Close, catalog.text(copy::CLOSE), true)
    };
    PageSpec {
        heading: catalog.text(copy::OLDER_TITLE).to_owned(),
        leads: Vec::new(),
        card,
        progress: None,
        failure: Vec::new(),
        start: FooterStart::Language,
        buttons: vec![anyway, close],
    }
}
