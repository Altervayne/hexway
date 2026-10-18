//! The installer window's inline confirms. Each takes the footer: its
//! question over two buttons, the one that acts in the critical colour and
//! named by its verb alone, since the focus opens on the safe answer and
//! Enter acts on the focus; the safe one keeps "Esc:". Each asks for a step
//! that cannot be walked back: stopping a run, ending a Hexway that will not
//! quit, going back to an older version, sending the settings to the bin.

// -- Crate Imports --
use super::copy;
use super::model::{InstallerFlow, InstallerModel};
use super::target::ButtonId;
use crate::locale::Catalog;

/// Which confirm asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) enum ConfirmId {
    /// Stop the run under way, everything put back.
    Cancel,
    /// End the Hexway that will not quit.
    End,
    /// Install the older version.
    Older,
    /// Uninstall and send the settings to the Recycle Bin.
    Remove,
}

impl ConfirmId {
    /// The footer button that opens it.
    pub(in crate::ui) fn opened_by(self) -> ButtonId {
        match self {
            ConfirmId::Cancel => ButtonId::Cancel,
            ConfirmId::End => ButtonId::End,
            ConfirmId::Older => ButtonId::Anyway,
            ConfirmId::Remove => ButtonId::Uninstall,
        }
    }
}

/// A confirm's words: the question, the button that acts, the one that
/// backs out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::ui) struct ConfirmWords {
    pub(in crate::ui) question: String,
    pub(in crate::ui) yes: String,
    pub(in crate::ui) no: String,
}

/// The words of confirm `id` over `model`.
pub(in crate::ui) fn confirm_words(id: ConfirmId, model: &InstallerModel, catalog: &Catalog) -> ConfirmWords {
    let facts = &model.facts;
    let keep = |key| catalog.fill(copy::CONFIRM_KEEP, [catalog.text(key)]);
    let no = || catalog.text(copy::CONFIRM_NO).to_owned();
    match id {
        ConfirmId::Cancel => {
            let installed = facts.installed.as_deref().unwrap_or(&facts.version);
            let (question, keep_going) = match model.flow {
                InstallerFlow::Update => (catalog.fill(copy::CANCEL_UPDATE, [installed]), copy::KEEP_UPDATING),
                InstallerFlow::Repair => (catalog.text(copy::CANCEL_REPAIR).to_owned(), copy::KEEP_REPAIRING),
                _ => (catalog.text(copy::CANCEL_INSTALL).to_owned(), copy::KEEP_INSTALLING),
            };
            ConfirmWords { question, yes: catalog.text(copy::STOP).to_owned(), no: keep(keep_going) }
        }
        ConfirmId::End => {
            // Ended during the guard, Bluetooth stays off: nothing restores
            // it later.
            let question = if facts.bluetooth_guard {
                copy::END_BLUETOOTH_QUESTION
            } else {
                copy::END_QUESTION
            };
            ConfirmWords {
                question: catalog.text(question).to_owned(),
                yes: catalog.text(copy::END_HEXWAY).to_owned(),
                no: no(),
            }
        }
        ConfirmId::Older => ConfirmWords {
            question: catalog.fill(copy::OLDER_QUESTION, [&facts.version]),
            yes: catalog.fill(copy::OLDER_VERB, [&facts.version]),
            no: no(),
        },
        ConfirmId::Remove => ConfirmWords {
            question: catalog.text(copy::REMOVE_QUESTION).to_owned(),
            yes: catalog.text(copy::REMOVE_VERB).to_owned(),
            no: keep(copy::KEEP_SETTINGS),
        },
    }
}
