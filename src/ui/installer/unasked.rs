//! The boxes a page starts with, and the run they begin: what the button does,
//! and what an update Hexway asked for does with nobody on the page.

// -- Crate Imports --
use super::model::{InstallerFacts, InstallerFlow};
use super::page::Choices;
use super::target::InstallerAction;
use super::tools_page::{meets_modules, starting_modules};

/// The boxes as `flow` starts them.
pub(super) fn starting_choices(flow: InstallerFlow, facts: &InstallerFacts) -> Choices {
    Choices {
        start_menu: true,
        start_with_windows: facts.run_other,
        open_now: true,
        look_for_updates: facts.updates_answer.unwrap_or(true),
        modules: starting_modules(flow, facts),
        ..Choices::default()
    }
}

/// Whether the first page of `flow` asks if Hexway looks for updates: a fresh
/// install, and once an update of an install that never answered. An update
/// Hexway itself started never asks.
pub(super) fn asks_updates(flow: InstallerFlow, facts: &InstallerFacts) -> bool {
    match flow {
        InstallerFlow::Install => !facts.elevated,
        InstallerFlow::Update => !facts.elevated && !facts.updating && facts.updates_answer.is_none(),
        InstallerFlow::Repair | InstallerFlow::Older | InstallerFlow::Uninstall => false,
    }
}

/// Begin `flow` with the boxes as `choices` has them.
pub(super) fn begin_with(flow: InstallerFlow, facts: &InstallerFacts, choices: Choices) -> InstallerAction {
    InstallerAction::Begin {
        start_with_windows: choices.start_with_windows,
        start_menu: choices.start_menu,
        desktop: choices.desktop,
        modules: choices.modules,
        delete_history: choices.delete_history,
        look_for_updates: asks_updates(flow, facts).then_some(choices.look_for_updates),
    }
}

/// Begin `flow` with nobody asked, its boxes as they start; `None` when its
/// modules page has a question for the person.
pub fn begin_unasked(flow: InstallerFlow, facts: &InstallerFacts) -> Option<InstallerAction> {
    (!meets_modules(flow, facts)).then(|| begin_with(flow, facts, starting_choices(flow, facts)))
}
