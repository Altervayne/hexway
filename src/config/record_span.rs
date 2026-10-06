//! Where each record of an INI file sits: every header that parsed, intact or
//! not, with the last entry line under it. The reader records them as it
//! assembles sections; an editor places a change by them, so one assembler
//! serves both reading and writing.

// ###############
// # Record span #
// ###############

/// Where a record sits in the file: a header that parsed, and the last entry
/// line under it. An editor places a change by it; a reader ignores it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct RecordSpan {
    pub(super) name: String,
    pub(super) header_line: usize,
    pub(super) last_entry_line: Option<usize>,
    pub(super) health: RecordHealth,
}

/// Whether a record is the live one for its name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum RecordHealth {
    Intact,
    /// A line in it is broken, so the whole record is not used.
    Faulted,
    /// An earlier header already claimed the name.
    Duplicate,
}
