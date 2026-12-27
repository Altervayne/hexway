//! The shelf's record on this PC: what the person put on the shelf, newest
//! first, in `%LOCALAPPDATA%\Hexway\shelf.ini`, one `[item.<n>]` section each.
//! It holds links alone; one may be marked as a copy Hexway made in its own
//! folder beside it (`own_copy`), which is noted when it leaves the shelf until
//! it is cleared away (`left_copy`, with a mark of which file it was). Nothing here opens, moves, copies or
//! deletes a file it names. It never roams, and no setup file carries it. An item has a
//! `kind`; one of a kind this version does not know is kept line for line, so
//! a newer Hexway finds it again.

// Submodules.
mod change;
mod copies;
mod kinds;
mod record;
mod shelf_file;
#[cfg(test)]
mod shelf_file_tests;

pub use change::{MOST_SHELF_FILES, ShelfChange, Taken};
pub use copies::LeftCopy;
pub use kinds::{is_shelf_record, name_ending, runs_something, shelf_record, untrusted_shelf_file};
pub use record::{ShelfFile, ShelfRecord, TakenOff};
pub use shelf_file::{ShelfCopiesLock, ShelfStore, default_shelf_copies_folder, default_shelf_path};
