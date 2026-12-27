//! Setup's first page, which changes with what is installed: a fresh install
//! (where it goes, with Change... and Default folder, the Start menu entry,
//! a desktop shortcut and Start with Windows), an update over an older
//! Hexway or another build of the same version (what the person will see
//! while it runs, and what a busy Hexway loses), a repair of the same
//! version (its folder, and the two shortcuts ticked as recorded), an older
//! version, whose primary button is Close, and an install whose folder
//! cannot be reached. Each says first when an install was left half done,
//! and a Setup run as administrator says so and installs nothing. The quiet
//! line a choice leaves sits under the last option, so no checkbox moves. A
//! fresh install, and once an update of an install that never answered, asks
//! whether Hexway looks for updates. An install and an update name the licence
//! last, with the button that opens it.
//! When the flow meets the modules page, Next takes the place of the button that
//! begins; an update and a repair that do not meet it offer Change modules, so
//! running Setup again adds or removes one.

// -- Crate Imports --
use super::copy;
use super::model::{InstallerFacts, InstallerFlow};
use super::page::{Choices, FooterButton, FooterStart, LineLook, PageSpec, Part, busy_line, line};
use super::target::{ButtonId, CheckId};
use super::tools_page::meets_modules;
use super::unasked::asks_updates;
use super::where_line::where_line;
use crate::locale::Catalog;
use crate::ui::controls::ButtonKind;

/// The first page of `flow`.
pub(in crate::ui) fn first_page(
    flow: InstallerFlow,
    facts: &InstallerFacts,
    choices: Choices,
    catalog: &Catalog,
) -> PageSpec {
    if let Some(folder) = facts.unreachable.as_ref().filter(|_| flow == InstallerFlow::Install) {
        return unreachable_page(folder, catalog);
    }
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
            let (title, installed_line) = if facts.other_build {
                (copy::UPDATE_TITLE_BUILD, copy::UPDATE_INSTALLED_BUILD)
            } else {
                (copy::UPDATE_TITLE, copy::UPDATE_INSTALLED)
            };
            card.push(line(catalog.fill(installed_line, [&installed]), LineLook::Plain));
            card.push(where_line(facts, false, false, catalog));
            card.push(line(catalog.text(copy::UPDATE_SETTINGS).to_owned(), LineLook::Plain));
            running_lines(facts, &mut card, catalog);
            card.extend(busy_line(facts.busy, catalog));
            (catalog.fill(title, [version]), copy::UPDATE, Vec::new())
        }
        InstallerFlow::Repair => {
            card.push(where_line(facts, false, false, catalog));
            card.push(line(catalog.text(copy::REPAIR_HELP).to_owned(), LineLook::Plain));
            card.extend(shortcut_checks(choices, facts.elevated, false, catalog));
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
    if asks_updates(flow, facts) {
        card.push(updates_check(choices.look_for_updates, catalog));
    }
    if matches!(flow, InstallerFlow::Install | InstallerFlow::Update) && !facts.elevated {
        card.push(Part::Licence(catalog.text(copy::LICENCE).to_owned()));
    }
    // A fresh install waits while its drive is short of room or the folder
    // shown was refused.
    let blocked = flow == InstallerFlow::Install
        && (facts.space_short || facts.refused.as_ref().is_some_and(|refused| refused.shown));
    let met = meets_modules(flow, facts);
    let (id, begin) = if met { (ButtonId::Next, copy::NEXT) } else { (ButtonId::Begin, begin) };
    let begin = FooterButton {
        id,
        label: catalog.text(begin).to_owned(),
        kind: ButtonKind::Accent,
        disabled: facts.elevated || blocked,
        primary: true,
        escape: false,
    };
    // A repair's way out is Close; elsewhere Cancel, or Close when Setup
    // refuses to run.
    let leave = if facts.elevated || flow == InstallerFlow::Repair { ButtonId::Close } else { ButtonId::Cancel };
    let leave_words = catalog.text(if leave == ButtonId::Close { copy::CLOSE } else { copy::CANCEL });
    let mut buttons = vec![plain(leave, leave_words, true), begin];
    if !met && !facts.modules.is_empty() && matches!(flow, InstallerFlow::Update | InstallerFlow::Repair) {
        let change = plain(ButtonId::ChangeTools, catalog.text(copy::TOOLS_CHANGE), false);
        buttons.insert(0, FooterButton { disabled: facts.elevated, ..change });
    }
    PageSpec { heading, leads, card, progress: None, failure: Vec::new(), start: FooterStart::Language, buttons }
}

fn plain(id: ButtonId, label: &str, escape: bool) -> FooterButton {
    FooterButton { id, label: label.to_owned(), kind: ButtonKind::Plain, disabled: false, primary: false, escape }
}

/// The fresh install's facts: where it goes, a copy running elsewhere, and the
/// three options.
fn install_card(facts: &InstallerFacts, choices: Choices, card: &mut Vec<Part>, catalog: &Catalog) {
    card.push(where_line(facts, true, facts.elevated, catalog));
    if let Some(folder) = &facts.other_folder {
        card.push(line(catalog.fill(copy::OTHER_FOLDER, [folder]), LineLook::Plain));
    }
    card.extend(shortcut_checks(choices, facts.elevated, true, catalog));
    if let Some(Part::Check { below, .. }) = card.last_mut() {
        // A value the person turned on for another copy: kept on, pointed
        // at this install.
        if facts.run_other && choices.start_with_windows {
            below.insert(0, catalog.text(copy::RUN_REPOINTED).to_owned());
        }
    }
}

/// Whether Hexway looks for updates: ticked, what that asks of GitHub, and
/// unticked, where to turn it on later.
fn updates_check(on: bool, catalog: &Catalog) -> Part {
    let aside = if on { copy::LOOK_FOR_UPDATES_ON } else { copy::LOOK_FOR_UPDATES_OFF };
    Part::Check {
        label: catalog.text(copy::LOOK_FOR_UPDATES).to_owned(),
        aside: Some(catalog.text(aside).to_owned()),
        below: Vec::new(),
        check: CheckId::LookForUpdates,
        on,
        disabled: false,
        under_logo: false,
    }
}

/// The shortcut lines, then Start with Windows on a fresh install, the quiet
/// line a choice leaves under the last of them.
fn shortcut_checks(choices: Choices, disabled: bool, with_sign_in: bool, catalog: &Catalog) -> Vec<Part> {
    let check = |label, check, on, aside: Option<&str>| Part::Check {
        label: catalog.text(label).to_owned(),
        aside: aside.map(str::to_owned),
        below: Vec::new(),
        check,
        on,
        disabled,
        under_logo: false,
    };
    let mut checks = vec![
        check(copy::START_MENU, CheckId::StartMenu, choices.start_menu, None),
        check(copy::DESKTOP, CheckId::Desktop, choices.desktop, None),
    ];
    if with_sign_in {
        let help = catalog.text(copy::START_WITH_WINDOWS_HELP);
        checks.push(check(copy::START_WITH_WINDOWS, CheckId::StartWithWindows, choices.start_with_windows, Some(help)));
    }
    let quiet = if choices.start_menu {
        None
    } else if with_sign_in && !choices.desktop && !choices.start_with_windows {
        Some(copy::NO_WAY_IN)
    } else {
        Some(copy::START_MENU_OFF)
    };
    if let (Some(key), Some(Part::Check { below, .. })) = (quiet, checks.last_mut()) {
        below.push(catalog.text(key).to_owned());
    }
    checks
}

/// What the person sees of the running Hexway during an update: a copy
/// running elsewhere gives way to the installed one, and Start with Windows
/// follows it.
fn running_lines(facts: &InstallerFacts, card: &mut Vec<Part>, catalog: &Catalog) {
    if let Some(folder) = &facts.other_folder {
        card.push(line(catalog.fill(copy::OTHER_FOLDER, [folder]), LineLook::Plain));
        if facts.run_other {
            card.push(line(catalog.text(copy::RUN_REPOINTED).to_owned(), LineLook::Quiet));
        }
    } else if facts.running {
        card.push(line(catalog.text(copy::UPDATE_RUNNING).to_owned(), LineLook::Plain));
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

/// The install's folder cannot be reached: try again once its drive is
/// back, or install again in the default folder.
fn unreachable_page(folder: &str, catalog: &Catalog) -> PageSpec {
    let try_again = FooterButton {
        kind: ButtonKind::Accent,
        primary: true,
        ..plain(ButtonId::TryAgain, catalog.text(copy::TRY_AGAIN), false)
    };
    PageSpec {
        heading: catalog.text(copy::UNREACHABLE_TITLE).to_owned(),
        leads: Vec::new(),
        card: vec![line(catalog.fill(copy::UNREACHABLE_LINE, [folder]), LineLook::Reason)],
        progress: None,
        failure: Vec::new(),
        start: FooterStart::Language,
        buttons: vec![
            plain(ButtonId::Cancel, catalog.text(copy::CANCEL), true),
            plain(ButtonId::InstallAgain, catalog.text(copy::INSTALL_AGAIN), false),
            try_again,
        ],
    }
}
