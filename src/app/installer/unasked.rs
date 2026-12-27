//! `--update`, which a running Hexway passes to the Setup it downloaded: the
//! click on its card was the choice, so the update begins at once, with
//! everything as the install has it. What only a person can answer waits on
//! Setup's first page as ever, and a Setup that would update nothing says so
//! and changes nothing.

// -- Std Imports --
use std::ffi::OsString;

// -- Crate Imports --
use crate::ui::{InstallerAction, InstallerFacts, InstallerFlow, NoUpdate, begin_unasked};

/// The argument, alone.
const UPDATE_ARGUMENT: &str = "--update";

/// How a Setup opens.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Unasked {
    /// On its first page, for the person.
    Wait,
    /// By beginning the update, so.
    Begin(InstallerAction),
    Refuse(NoUpdate),
}

/// Whether `arguments`, less the program's own name, ask for the update:
/// that argument and nothing else.
pub(super) fn asked_to_update(arguments: impl IntoIterator<Item = OsString>) -> bool {
    arguments.into_iter().eq([OsString::from(UPDATE_ARGUMENT)])
}

/// How a Setup that found `flow` and `facts` opens.
pub(super) fn unasked(flow: InstallerFlow, facts: &InstallerFacts) -> Unasked {
    // Its page says what stands in the way, or what is left to finish.
    let held = facts.elevated || facts.unreachable.is_some() || facts.other_folder.is_some() || facts.unfinished || facts.way_back.is_some();
    if !facts.updating || held {
        return Unasked::Wait;
    }
    match flow {
        InstallerFlow::Update => begin_unasked(flow, facts).map_or(Unasked::Wait, Unasked::Begin),
        InstallerFlow::Repair => Unasked::Refuse(NoUpdate::Same),
        InstallerFlow::Older => Unasked::Refuse(NoUpdate::Newer),
        InstallerFlow::Install | InstallerFlow::Uninstall => Unasked::Refuse(NoUpdate::NotInstalled),
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Unasked, asked_to_update, unasked};
    use crate::ui::{InstallerAction, InstallerFacts, InstallerFlow, ModuleOffer, NoUpdate};

    /// An update with one module in the install and one left out, both offered
    /// before.
    fn facts() -> InstallerFacts {
        let module = |token, installed| ModuleOffer {
            token, name: token, size: None, installed, offered: true, asks_again: false, used_here: false,
        };
        InstallerFacts { updating: true, modules: vec![module("hexpick", true), module("hexsnap", false)], ..InstallerFacts::default() }
    }

    #[test]
    fn only_the_argument_alone_asks_for_the_update() {
        let asked = |words: &[&str]| asked_to_update(words.iter().map(Into::into));
        assert!(asked(&["--update"]));
        for other in [&[][..], &["--Update"], &["--update", "x"], &["x", "--update"], &["--updates"], &["--uninstall"]] {
            assert!(!asked(other), "{other:?}: Setup as ever");
        }
    }

    #[test]
    fn an_update_begins_with_the_modules_as_installed_and_deletes_no_history() {
        let Unasked::Begin(InstallerAction::Begin { modules, delete_history, .. }) = unasked(InstallerFlow::Update, &facts()) else {
            panic!("it begins at once");
        };
        assert_eq!((modules, delete_history), (0b01, false));
    }

    #[test]
    fn what_only_a_person_can_answer_waits_on_the_first_page() {
        let there = || Some(r"D:\Hexway".to_owned());
        let mut never_offered = facts();
        never_offered.modules[1].offered = false;
        let waiting = [
            InstallerFacts { updating: false, ..facts() },
            InstallerFacts { elevated: true, ..facts() },
            InstallerFacts { unreachable: there(), ..facts() },
            InstallerFacts { other_folder: there(), ..facts() },
            InstallerFacts { unfinished: true, ..facts() },
            InstallerFacts { way_back: Some("1.4.0".to_owned()), ..facts() },
            never_offered,
        ];
        for facts in waiting {
            assert_eq!(unasked(InstallerFlow::Update, &facts), Unasked::Wait, "{facts:?}");
        }
        let half_done = InstallerFacts { unfinished: true, ..facts() };
        assert_eq!(unasked(InstallerFlow::Repair, &half_done), Unasked::Wait, "this version, never finished");
    }

    #[test]
    fn the_same_an_older_or_no_install_is_refused() {
        let refused = [
            (InstallerFlow::Repair, NoUpdate::Same),
            (InstallerFlow::Older, NoUpdate::Newer),
            (InstallerFlow::Install, NoUpdate::NotInstalled),
        ];
        for (flow, reason) in refused {
            assert_eq!(unasked(flow, &facts()), Unasked::Refuse(reason));
            assert_eq!(unasked(flow, &InstallerFacts { updating: false, ..facts() }), Unasked::Wait, "Setup by hand");
        }
    }
}
