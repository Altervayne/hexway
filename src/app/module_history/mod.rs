//! The modules' history off the UI thread: the entries each birth point
//! builds (`entries`, pure), the stills a newer capture replaced waiting
//! for their late answers (`replaced`, pure), the one writer thread per
//! process that writes them to each module's store (`writer`), and the
//! reader thread that reads the stores back, merges them (`feed`, pure) and
//! checks the files on screen (`reader`), with what its answers said
//! (`known`), and the thumbnail worker that decodes each entry's picture
//! for the device (`thumbs`), from the source and under the key
//! `thumb_source` decides, with the UI thread's book of what is asked and
//! held (`thumb_book`), and the worker that reads a still whole for the
//! clipboard (`image_copy`). What the person removes is purged by the writer
//! (`purge_order`), and a file they delete goes to the Recycle Bin from its
//! own worker (`recycler`). The UI thread's seam that feeds and asks them is
//! `state::module_history`.

// Submodules.
mod entries;
mod feed;
mod file_facts;
mod file_probe;
mod image_copy;
#[cfg(test)]
mod keep_text_tests;
mod known;
mod purge_order;
#[cfg(test)]
mod purge_order_tests;
mod reader;
#[cfg(test)]
mod reader_move_tests;
#[cfg(test)]
mod reader_tests;
mod recycler;
mod replaced;
mod store_gate;
mod store_watch;
mod thumb_book;
mod thumb_source;
mod thumbs;
#[cfg(test)]
mod two_writers_tests;
mod writer;
#[cfg(test)]
mod writer_tests;

// -- Crate Imports --
pub(in crate::app) use entries::{
    CaptureNote, CaptureWrite, NotePayload, entry_of_measure, entry_of_recording, entry_of_recovered, text_note,
};
#[cfg(test)]
pub(in crate::app) use entries::entry_of_text;
pub(in crate::app) use feed::{FeedItem, UNTIMED};
pub(in crate::app) use file_facts::file_facts;
pub(in crate::app) use image_copy::{CopyJob, CopyRead, StillReader};
pub(in crate::app) use known::KnownHistory;
pub(in crate::app) use purge_order::{PurgeDone, PurgeOrder};
pub(in crate::app) use recycler::{FileRecycler, RecycleAnswer};
pub(in crate::app) use thumb_book::ThumbBook;
pub(in crate::app) use thumb_source::{ThumbKey, ThumbPlan, thumb_source};
pub(in crate::app) use thumbs::{ThumbRequest, ThumbWorker};
pub(in crate::app) use reader::{ModuleHistoryReader, ReadRequest, ReadSources, ReaderHands};
#[cfg(test)]
pub(in crate::app) use reader::ReadAnswer;
pub(in crate::app) use replaced::{LateAnswer, ReplacedCaptures};
pub(in crate::app) use writer::{ModuleHistoryWriter, StoreFolders, WriterCommand, WriterHands};
