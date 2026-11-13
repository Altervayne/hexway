//! The modules' history off the UI thread: the entries each birth point
//! builds (`entries`, pure), the stills a newer capture replaced waiting
//! for their late answers (`replaced`, pure) and the one writer thread per
//! process that writes them to each module's store (`writer`). The UI thread's seam that
//! feeds it is `state::module_history`.

// Submodules.
mod entries;
mod file_facts;
mod replaced;
mod writer;
#[cfg(test)]
mod writer_tests;

// -- Crate Imports --
pub(in crate::app) use entries::{
    CaptureNote, CaptureWrite, NotePayload, entry_of_measure, entry_of_recording, entry_of_recovered, entry_of_text,
};
pub(in crate::app) use replaced::{LateAnswer, ReplacedCaptures};
pub(in crate::app) use writer::{ModuleHistoryWriter, StoreFolders, WriterCommand, WriterHands};
