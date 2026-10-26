//! What an editor window holds, and how a request opens it: a routine or
//! quick command by its section, a hive by its id, or a routine or quick
//! command not written yet, which is written on its first real change.

/// What an editor window holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RecordOpen {
    /// A routine or quick command, by its section.
    Record(String),
    /// A hive, by its id.
    Hive(String),
    NewRoutine,
    NewCommand,
}

impl RecordOpen {
    /// Whether it is written yet.
    pub fn is_new(&self) -> bool {
        matches!(self, RecordOpen::NewRoutine | RecordOpen::NewCommand)
    }

    /// Whether it is a routine, written or not.
    pub fn is_routine(&self) -> bool {
        match self {
            RecordOpen::Record(section) => section.starts_with("routine."),
            RecordOpen::NewRoutine => true,
            RecordOpen::Hive(_) | RecordOpen::NewCommand => false,
        }
    }
}

/// A request to open the editor window: what it holds, where a record made
/// in it lands as a tile, whether it lands at the side panel's end, whether
/// the quick command made in it becomes the one Terminal opens, the step
/// that opens expanded, by its place, and the hive member whose name field
/// opens, by its id.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecordRequest {
    pub open: RecordOpen,
    pub pin_page: Option<usize>,
    pub to_side: bool,
    pub for_terminal: bool,
    pub step: Option<usize>,
    pub rename_member: Option<String>,
}

impl RecordRequest {
    /// A plain request for `open`.
    pub fn of(open: RecordOpen) -> RecordRequest {
        RecordRequest {
            open,
            pin_page: None,
            to_side: false,
            for_terminal: false,
            step: None,
            rename_member: None,
        }
    }
}
