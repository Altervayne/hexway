//! One spool record as it is written and read: `[add]` with a whole entry's
//! keys, or `[update]` with the keys it sets (an empty value takes a key
//! out), under a one-line comment. Every key and value is cleaned on the way
//! in and out: a key is letters, digits and `_`, a value is trimmed and
//! holds no control character, and anything else is left out, so no record
//! can carry a line the store's editor would refuse. A file with both
//! sections, neither, or one of ours with a bad line does not read; one
//! holding only sections of a newer format is not ours to judge.

// -- Std Imports --
use std::sync::atomic::{AtomicU32, Ordering};

// -- Crate Imports --
use super::entry::HistoryEntry;
use super::entry_fields::EntryUpdate;
use super::entry_id::{EntryId, RecordName, RecordOrder};
use crate::config::decode::decode;
use crate::config::ini::parse;

const SECTION_ADD: &str = "add";
const SECTION_UPDATE: &str = "update";
const HEADER: &str = "; A history record: folded into history.ini, then deleted.";

// The sequence of the records this process wrote.
static NEXT_SEQUENCE: AtomicU32 = AtomicU32::new(0);

/// Whether a record adds an entry or updates one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecordAction {
    Add,
    Update,
}

/// One spool record: its name, what it does and its cleaned keys.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpoolRecord {
    pub name: RecordName,
    pub action: RecordAction,
    pub keys: Vec<(String, String)>,
}

/// The order of the next record this process writes at `written`
/// (milliseconds since 1970 UTC).
pub fn next_order(written: u64) -> RecordOrder {
    RecordOrder { written, writer: std::process::id(), sequence: NEXT_SEQUENCE.fetch_add(1, Ordering::Relaxed) }
}

impl SpoolRecord {
    /// The record that adds `entry`.
    pub fn add(entry: &HistoryEntry, order: RecordOrder) -> SpoolRecord {
        let keys = entry.fields().into_iter().filter_map(|(key, value)| clean(key, &value, false)).collect();
        SpoolRecord { name: RecordName { id: entry.id.clone(), order }, action: RecordAction::Add, keys }
    }

    /// The record that applies `update`.
    pub fn update(update: &EntryUpdate, order: RecordOrder) -> SpoolRecord {
        let keys = update.keys.iter().filter_map(|(key, value)| clean(key, value, true)).collect();
        SpoolRecord { name: RecordName { id: update.id.clone(), order }, action: RecordAction::Update, keys }
    }

    pub fn id(&self) -> &EntryId {
        &self.name.id
    }

    /// The entry an add holds, or `None` for an update or keys this build
    /// does not read.
    pub(super) fn entry(&self) -> Option<HistoryEntry> {
        (self.action == RecordAction::Add).then(|| HistoryEntry::from_keys(self.name.id.clone(), &self.keys))?
    }

    pub(super) fn as_update(&self) -> EntryUpdate {
        EntryUpdate { id: self.name.id.clone(), keys: self.keys.clone() }
    }

    /// The section lines an add inserts into the store.
    pub(super) fn record_lines(&self) -> Vec<String> {
        let header = format!("[{}]", self.name.id.section());
        std::iter::once(header).chain(self.keys.iter().map(|(key, value)| format!("{key} = {value}"))).collect()
    }

    /// The file's text.
    pub(super) fn text(&self) -> String {
        let section = match self.action {
            RecordAction::Add => SECTION_ADD,
            RecordAction::Update => SECTION_UPDATE,
        };
        let mut lines = vec![HEADER.to_owned(), format!("[{section}]")];
        lines.extend(self.keys.iter().map(|(key, value)| format!("{key} = {value}").trim_end().to_owned()));
        lines.iter().map(|line| format!("{line}\r\n")).collect()
    }

    /// The record a file named `name` holds: `Ok(None)` for a file of a
    /// newer format, `Err(())` for one that does not read at all.
    pub(super) fn from_bytes(name: RecordName, bytes: &[u8]) -> Result<Option<SpoolRecord>, ()> {
        let text = decode(bytes).map_err(|_| ())?;
        if !text.lines.iter().all(|line| line.is_valid()) {
            return Err(());
        }
        let document = parse(&text, &mut Vec::new());
        let (add, update) = (document.section(SECTION_ADD), document.section(SECTION_UPDATE));
        let ours = |name: &str| name.eq_ignore_ascii_case(SECTION_ADD) || name.eq_ignore_ascii_case(SECTION_UPDATE);
        let (action, section) = match (add, update) {
            (Some(section), None) => (RecordAction::Add, section),
            (None, Some(section)) => (RecordAction::Update, section),
            (None, None) if document.spans().iter().any(|span| ours(&span.name)) => return Err(()),
            (None, None) if !document.spans().is_empty() => return Ok(None),
            _ => return Err(()),
        };
        let updating = action == RecordAction::Update;
        let keys = section.entries().iter().filter_map(|entry| clean(&entry.key, &entry.value, updating)).collect();
        Ok(Some(SpoolRecord { name, action, keys }))
    }
}

/// `key` and `value` as a record carries them, or `None` when either
/// cannot: an empty value is kept only by an update, where it takes the
/// key out.
fn clean(key: &str, value: &str, updating: bool) -> Option<(String, String)> {
    let key_fits = !key.is_empty() && key.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'_');
    let value = value.trim();
    let value_fits = !value.chars().any(char::is_control) && (updating || !value.is_empty());
    (key_fits && value_fits).then(|| (key.to_ascii_lowercase(), value.to_owned()))
}
