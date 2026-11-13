//! The modules' history off the UI thread: the entries each birth point
//! builds (`entries`, pure), the stills a newer capture replaced waiting
//! for their late answers (`replaced`, pure), the one writer thread per
//! process that writes them to each module's store (`writer`), and the
//! reader thread that reads the stores back, merges them (`feed`, pure) and
//! checks the files on screen (`reader`), with what its answers said
//! (`known`). The UI thread's seam that feeds and asks them is
//! `state::module_history`.

// Submodules.
mod entries;
mod feed;
mod file_facts;
mod file_probe;
mod known;
mod reader;
#[cfg(test)]
mod reader_move_tests;
#[cfg(test)]
mod reader_tests;
mod replaced;
mod store_watch;
mod writer;
#[cfg(test)]
mod writer_tests;

// -- Crate Imports --
pub(in crate::app) use entries::{
    CaptureNote, CaptureWrite, NotePayload, entry_of_measure, entry_of_recording, entry_of_recovered, entry_of_text,
};
pub(in crate::app) use known::KnownHistory;
pub(in crate::app) use reader::{ModuleHistoryReader, ReadRequest, ReadSources, ReaderHands};
pub(in crate::app) use replaced::{LateAnswer, ReplacedCaptures};
pub(in crate::app) use writer::{ModuleHistoryWriter, StoreFolders, WriterCommand, WriterHands};
