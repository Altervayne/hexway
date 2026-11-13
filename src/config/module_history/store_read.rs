//! Reading a store's `history.ini`: `[history] schema`, then each
//! `[entry.<id>]`. A read never writes. Entries of a kind this build does
//! not read, with a required key that does not read, or with a line that
//! is not `key = value`, are listed by id only, so the caps still count and
//! can remove them; they stay in the file untouched. A repeated
//! `[entry.<id>]` goes with its first copy: removing the id removes both. A
//! file that does not decode, or has a line that does not, is broken: it
//! reads as holding nothing, and the next save sets it aside whole before
//! starting afresh. A file with no schema is schema 1; one whose schema is
//! not a number, or whose `[history]` has a bad line, counts as newer, so
//! it is never saved over.
//!
//! Two kinds of bookkeeping ride along under `[history]`. A removed entry
//! leaves a tombstone, `removed.<id> = <instant>`, so no leftover record or
//! payload brings it back. A spool record a fold applied or found stale is
//! listed, `held.<record name> = <instant>`, from the save that applies it
//! until its file is gone, so a record whose delete failed is never applied
//! again, whatever the clock said when it was written.

// -- Std Imports --
use std::io;
use std::path::Path;

// -- Crate Imports --
use super::entry::HistoryEntry;
use super::entry_fields::writable_instant;
use super::entry_id::{EntryId, RecordName};
use super::store_path;
use super::store_save::is_over_cap;
use crate::config::decode::decode;
use crate::config::ini::parse;
use crate::config::record_span::RecordHealth;
use crate::config::settings::{StoreOperation, read_settings_bytes};
use crate::config::state_file::{format_instant, parse_instant};

/// The schema this build reads and writes.
pub const SCHEMA: u32 = 1;
pub(super) const SECTION_HISTORY: &str = "history";
pub(super) const KEY_SCHEMA: &str = "schema";
// A removal's tombstone: `removed.<id> = <instant>`.
const REMOVED_PREFIX: &str = "removed.";
// A record folded whose file may still be there: `held.<name> = <instant>`.
const HELD_PREFIX: &str = "held.";

/// What a store's file held.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoreRead {
    pub condition: StoreCondition,
    pub schema: u32,
    /// The entries read, in file order.
    pub entries: Vec<HistoryEntry>,
    /// The entries this build does not read, kept in place.
    pub others: Vec<OtherEntry>,
    /// The ids removed, and when: no record or payload brings them back.
    pub removed: Vec<(EntryId, i64)>,
    /// The records already folded, never to be applied again.
    pub held: Vec<RecordName>,
}

/// Whether the file was there and read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StoreCondition {
    Absent,
    Read,
    /// It did not decode; it holds nothing until the next save sets it aside.
    Broken,
    /// It was broken and this save set it aside: it holds nothing, and its
    /// payloads are neither adopted nor deleted in this save.
    SetAside,
}

/// An entry this build does not read: its id, when it was made when that
/// reads, and whether its section is intact (so keys can be set in it).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OtherEntry {
    pub id: EntryId,
    pub created: Option<i64>,
    pub intact: bool,
}

impl StoreRead {
    pub(super) fn holding_nothing(condition: StoreCondition) -> StoreRead {
        StoreRead { condition, schema: SCHEMA, entries: Vec::new(), others: Vec::new(), removed: Vec::new(), held: Vec::new() }
    }

    /// Whether the record `name` was already folded.
    pub(super) fn is_held(&self, name: &RecordName) -> bool {
        self.held.contains(name)
    }

    /// The operation that lists the record `name` as folded at `now`.
    pub(super) fn hold(name: &RecordName, now: i64) -> StoreOperation {
        let value = format_instant(writable_instant(now)).unwrap_or_default();
        StoreOperation::SetKey { section: SECTION_HISTORY.to_owned(), key: format!("{HELD_PREFIX}{name}"), value }
    }

    /// The operation that takes the record `name` off the list.
    pub(super) fn release(name: &RecordName) -> StoreOperation {
        StoreOperation::RemoveKey { section: SECTION_HISTORY.to_owned(), key: format!("{HELD_PREFIX}{name}") }
    }

    /// Whether an entry with `id` is in the file, read or not.
    pub fn holds(&self, id: &EntryId) -> bool {
        self.entry(id).is_some() || self.others.iter().any(|other| other.id == *id)
    }

    /// Whether `id` was removed.
    pub fn is_removed(&self, id: &EntryId) -> bool {
        self.removed.iter().any(|(removed, _)| removed == id)
    }

    /// This read as the person sees it: the entries removed left out.
    pub fn without_removed(mut self) -> StoreRead {
        let removed = std::mem::take(&mut self.removed);
        let gone = |id: &EntryId| removed.iter().any(|(removed, _)| removed == id);
        self.entries.retain(|entry| !gone(&entry.id));
        self.others.retain(|other| !gone(&other.id));
        StoreRead { removed, ..self }
    }

    /// The operation that writes `id`'s tombstone at `now`, a clock outside
    /// the calendar's years written as the nearer end.
    pub(super) fn tombstone(id: &EntryId, now: i64) -> StoreOperation {
        let key = format!("{REMOVED_PREFIX}{id}");
        let value = format_instant(writable_instant(now)).unwrap_or_default();
        StoreOperation::SetKey { section: SECTION_HISTORY.to_owned(), key, value }
    }

    /// The operation that drops `id`'s tombstone.
    pub(super) fn drop_tombstone(id: &EntryId) -> StoreOperation {
        StoreOperation::RemoveKey { section: SECTION_HISTORY.to_owned(), key: format!("{REMOVED_PREFIX}{id}") }
    }

    /// Whether a newer build wrote it: it reads, but is never saved.
    pub fn is_newer(&self) -> bool {
        self.schema > SCHEMA
    }

    /// The entry with `id`.
    pub fn entry(&self, id: &EntryId) -> Option<&HistoryEntry> {
        self.entries.iter().find(|entry| entry.id == *id)
    }

    /// Every entry's id and the instant it sorts by, read or not: when it
    /// was made, or else the second its id names.
    pub fn every_entry(&self) -> Vec<(EntryId, i64)> {
        let read = self.entries.iter().map(|entry| (entry.id.clone(), entry.created));
        let others = self.others.iter().map(|other| (other.id.clone(), other.created.or(other.id.instant()).unwrap_or(0)));
        read.chain(others).collect()
    }

    /// What `bytes` hold; `None` is a store with no file yet.
    pub(super) fn from_bytes(bytes: Option<&[u8]>) -> StoreRead {
        let Some(bytes) = bytes else {
            return StoreRead::holding_nothing(StoreCondition::Absent);
        };
        let text = match decode(bytes) {
            Ok(text) if text.lines.iter().all(|line| line.is_valid()) => text,
            _ => return StoreRead::holding_nothing(StoreCondition::Broken),
        };
        let document = parse(&text, &mut Vec::new());
        let history_faulted = document
            .spans()
            .iter()
            .find(|span| span.name.eq_ignore_ascii_case(SECTION_HISTORY))
            .is_some_and(|span| span.health != RecordHealth::Intact);
        let schema = match document.section(SECTION_HISTORY).and_then(|section| section.entry(KEY_SCHEMA)) {
            _ if history_faulted => u32::MAX,
            Some(entry) => entry.value.parse().unwrap_or(u32::MAX),
            None => SCHEMA,
        };
        let mut read = StoreRead { schema, ..StoreRead::holding_nothing(StoreCondition::Read) };
        let history = document.section(SECTION_HISTORY).map(|section| section.entries()).unwrap_or_default();
        for entry in history {
            if let Some(id) = after_prefix(&entry.key, REMOVED_PREFIX).and_then(EntryId::parse) {
                read.removed.push((id, parse_instant(&entry.value).unwrap_or(0)));
            } else if let Some(name) = after_prefix(&entry.key, HELD_PREFIX).and_then(RecordName::parse) {
                read.held.push(name);
            }
        }
        for section in document.sections() {
            let Some(id) = EntryId::from_section(&section.name) else {
                continue;
            };
            match HistoryEntry::from_section(id.clone(), section) {
                Some(entry) => read.entries.push(entry),
                None => read.others.push(OtherEntry {
                    id,
                    created: section.entry("created").and_then(|entry| parse_instant(&entry.value)),
                    intact: true,
                }),
            }
        }
        for span in document.spans() {
            let Some(id) = EntryId::from_section(&span.name) else {
                continue;
            };
            if !read.holds(&id) {
                read.others.push(OtherEntry { id, created: None, intact: false });
            }
        }
        read
    }
}

/// The rest of `key` after `prefix`, ignoring ASCII case.
fn after_prefix<'key>(key: &'key str, prefix: &str) -> Option<&'key str> {
    key.get(..prefix.len()).filter(|start| start.eq_ignore_ascii_case(prefix)).map(|_| &key[prefix.len()..])
}

/// Read the store in `folder`. A missing file holds nothing; one over the
/// 8 MB cap is broken; one that cannot be read at all is an error and is
/// never saved over.
pub fn read_store(folder: &Path) -> io::Result<StoreRead> {
    match read_settings_bytes(&store_path(folder)) {
        Ok(bytes) => Ok(StoreRead::from_bytes(bytes.as_deref())),
        Err(error) if is_over_cap(&error) => Ok(StoreRead::holding_nothing(StoreCondition::Broken)),
        Err(error) => Err(error),
    }
}
