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

// -- Std Imports --
use std::io;
use std::path::Path;

// -- Crate Imports --
use super::entry::HistoryEntry;
use super::entry_id::EntryId;
use super::store_path;
use crate::config::decode::decode;
use crate::config::ini::parse;
use crate::config::record_span::RecordHealth;
use crate::config::settings::read_settings_bytes;
use crate::config::state_file::parse_instant;

/// The schema this build reads and writes.
pub const SCHEMA: u32 = 1;
pub(super) const SECTION_HISTORY: &str = "history";
pub(super) const KEY_SCHEMA: &str = "schema";

/// What a store's file held.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoreRead {
    pub condition: StoreCondition,
    pub schema: u32,
    /// The entries read, in file order.
    pub entries: Vec<HistoryEntry>,
    /// The entries this build does not read, kept in place.
    pub others: Vec<OtherEntry>,
}

/// Whether the file was there and read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StoreCondition {
    Absent,
    Read,
    /// It did not decode; it holds nothing until the next save sets it aside.
    Broken,
}

/// An entry this build does not read: its id, and when it was made when
/// that reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OtherEntry {
    pub id: EntryId,
    pub created: Option<i64>,
}

impl StoreRead {
    fn holding_nothing(condition: StoreCondition) -> StoreRead {
        StoreRead { condition, schema: SCHEMA, entries: Vec::new(), others: Vec::new() }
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
        for section in document.sections() {
            let Some(id) = EntryId::from_section(&section.name) else {
                continue;
            };
            match HistoryEntry::from_section(id.clone(), section) {
                Some(entry) => read.entries.push(entry),
                None => read.others.push(OtherEntry {
                    id,
                    created: section.entry("created").and_then(|entry| parse_instant(&entry.value)),
                }),
            }
        }
        for span in document.spans() {
            let Some(id) = EntryId::from_section(&span.name) else {
                continue;
            };
            let listed = read.entries.iter().any(|entry| entry.id == id) || read.others.iter().any(|other| other.id == id);
            if !listed {
                read.others.push(OtherEntry { id, created: None });
            }
        }
        read
    }
}

/// Read the store in `folder`. A missing file holds nothing; one that cannot
/// be read at all is an error and is never saved over.
pub fn read_store(folder: &Path) -> io::Result<StoreRead> {
    let bytes = read_settings_bytes(&store_path(folder))?;
    Ok(StoreRead::from_bytes(bytes.as_deref()))
}
