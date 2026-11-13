//! An entry's id, `yyyymmdd-hhmmss-<pid>-<counter>`: the UTC second it was
//! made, the process id as 8 hex digits and a per-process counter as 4, 29
//! characters in all, so it is a valid record id. Two processes never share
//! a pid and two ids of one process never share a counter within a second,
//! so ids are unique with no coordination. Written in lower case and
//! compared ignoring ASCII case.
//!
//! A spool record is named `<id>-<order>`, its order
//! `<written>-<writer>-<seq>`: the millisecond it was written (16 hex
//! digits), the writing process (8) and that process's sequence (8). Two
//! processes never share a name, and records sort by when they were
//! written, so a record written after a restart sorts after one left from
//! before, whatever their sequences.

// -- Std Imports --
use std::sync::atomic::{AtomicU32, Ordering};

// -- Crate Imports --
use crate::config::state_file::{format_instant, parse_instant};

const SECTION_PREFIX: &str = "entry.";
const ID_LENGTH: usize = 29;

// The counter of the ids this process made; it wraps at 4 hex digits.
static NEXT_COUNTER: AtomicU32 = AtomicU32::new(0);

/// An entry's id, in lower case.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct EntryId(String);

/// Where a record falls among all records: when it was written, then by
/// whom, then its writer's sequence.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct RecordOrder {
    /// Milliseconds since 1970 UTC.
    pub written: u64,
    /// The writing process id.
    pub writer: u32,
    pub sequence: u32,
}

/// The name of a spool record: the entry it names and its order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecordName {
    pub id: EntryId,
    pub order: RecordOrder,
}

impl EntryId {
    /// A new id for an entry made at `instant` (seconds since 1970 UTC) in
    /// this process; `None` for an instant outside the calendar's years,
    /// 1900 to 2200.
    pub fn allocate(instant: i64) -> Option<EntryId> {
        let counter = NEXT_COUNTER.fetch_add(1, Ordering::Relaxed) as u16;
        EntryId::from_parts(instant, std::process::id(), counter)
    }

    /// The id made at `instant` by `process` with `counter`.
    pub fn from_parts(instant: i64, process: u32, counter: u16) -> Option<EntryId> {
        let stamp = compact_instant(instant)?;
        Some(EntryId(format!("{stamp}-{process:08x}-{counter:04x}")))
    }

    /// The id `text` spells, in any case, or `None` when it has another shape.
    pub fn parse(text: &str) -> Option<EntryId> {
        let bytes = text.as_bytes();
        let shaped = bytes.len() == ID_LENGTH
            && bytes.iter().enumerate().all(|(index, byte)| match index {
                8 | 15 | 24 => *byte == b'-',
                0..=14 => byte.is_ascii_digit(),
                _ => byte.is_ascii_hexdigit(),
            });
        let id = shaped.then(|| EntryId(text.to_ascii_lowercase()))?;
        id.instant().map(|_| id)
    }

    /// The id a `[entry.<id>]` header names, or `None` for any other section.
    pub fn from_section(name: &str) -> Option<EntryId> {
        let prefix = name.get(..SECTION_PREFIX.len())?;
        prefix
            .eq_ignore_ascii_case(SECTION_PREFIX)
            .then(|| EntryId::parse(&name[SECTION_PREFIX.len()..]))?
    }

    #[cfg_attr(not(test), expect(dead_code, reason = "nothing outside the store spells an id: it is written through Display"))]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The section this entry is written under: `entry.<id>`.
    pub fn section(&self) -> String {
        format!("{SECTION_PREFIX}{}", self.0)
    }

    /// The UTC second the id was made at.
    pub fn instant(&self) -> Option<i64> {
        let text = &self.0;
        parse_instant(&format!(
            "{}-{}-{}T{}:{}:{}Z",
            &text[0..4],
            &text[4..6],
            &text[6..8],
            &text[9..11],
            &text[11..13],
            &text[13..15]
        ))
    }
}

impl std::fmt::Display for EntryId {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl RecordOrder {
    /// The order `text` spells, `<written>-<writer>-<seq>` in hex digits of
    /// exactly 16, 8 and 8, in any case.
    pub fn parse(text: &str) -> Option<RecordOrder> {
        let mut parts = text.split('-');
        let mut part = |length: usize| {
            let digits = parts.next().filter(|digits| digits.len() == length && digits.bytes().all(|byte| byte.is_ascii_hexdigit()))?;
            u64::from_str_radix(digits, 16).ok()
        };
        let order = RecordOrder {
            written: part(16)?,
            writer: u32::try_from(part(8)?).ok()?,
            sequence: u32::try_from(part(8)?).ok()?,
        };
        parts.next().is_none().then_some(order)
    }

    /// The order after this one from the same writer.
    pub fn next(self) -> RecordOrder {
        RecordOrder { sequence: self.sequence.wrapping_add(1), ..self }
    }
}

impl std::fmt::Display for RecordOrder {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{:016x}-{:08x}-{:08x}", self.written, self.writer, self.sequence)
    }
}

impl RecordName {
    /// The record name `text` spells, `<id>-<order>`.
    pub fn parse(text: &str) -> Option<RecordName> {
        let (id, order) = (text.get(..ID_LENGTH)?, text.get(ID_LENGTH..)?.strip_prefix('-')?);
        Some(RecordName { id: EntryId::parse(id)?, order: RecordOrder::parse(order)? })
    }
}

impl std::fmt::Display for RecordName {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}-{}", self.id, self.order)
    }
}

/// An instant as `yyyymmdd-hhmmss`, for a name that cannot hold a colon;
/// `None` outside the calendar's years.
pub(super) fn compact_instant(instant: i64) -> Option<String> {
    let written = format_instant(instant)?;
    let digits: String = written.chars().filter(char::is_ascii_digit).collect();
    let fits = digits.len() == 14 && !written.starts_with('-');
    fits.then(|| format!("{}-{}", &digits[..8], &digits[8..]))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{EntryId, RecordName, RecordOrder, compact_instant};
    use std::collections::HashSet;

    // 2026-11-09T14:52:04Z.
    const AT: i64 = 1_794_235_924;

    #[test]
    fn an_id_is_the_utc_second_the_pid_and_the_counter_in_29_characters() {
        let id = EntryId::from_parts(AT, 0x1A2C, 0x0001).expect("in range");
        assert_eq!(id.as_str(), "20261109-145204-00001a2c-0001");
        assert_eq!(id.as_str().len(), 29);
        assert!(crate::config::start::is_record_id(id.as_str()), "a valid record id");
        assert_eq!(id.section(), "entry.20261109-145204-00001a2c-0001");
        assert_eq!(id.instant(), Some(AT));
        assert_eq!(compact_instant(AT).as_deref(), Some("20261109-145204"));
        assert!(EntryId::from_parts(-1, 1, 1).is_some(), "1969 has an id");
        assert_eq!(EntryId::from_parts(-2_208_988_801, 1, 1), None, "before 1900 has none");
        assert_eq!(EntryId::from_parts(7_289_654_400, 1, 1), None, "after 2200 has none");
    }

    #[test]
    fn ids_differ_across_pids_and_counters_and_compare_ignoring_case() {
        let made = [
            EntryId::from_parts(AT, 1, 0),
            EntryId::from_parts(AT, 2, 0),
            EntryId::from_parts(AT, 1, 1),
            EntryId::from_parts(AT + 1, 1, 0),
        ];
        let unique: HashSet<_> = made.iter().cloned().collect();
        assert_eq!(unique.len(), made.len());
        let upper = EntryId::parse("20261109-145204-00001A2C-00FF").expect("upper case reads");
        assert_eq!(upper, EntryId::from_parts(AT, 0x1A2C, 0xFF).unwrap());
        assert_eq!(EntryId::from_section("ENTRY.20261109-145204-00001a2c-00ff"), Some(upper));
        for wrong in ["20261109-145204-00001a2c-001", "20261109-145204-00001a2g-0001", "20261309-145204-00001a2c-0001", "20261109_145204-00001a2c-0001"] {
            assert_eq!(EntryId::parse(wrong), None, "{wrong}");
        }
        assert_eq!(EntryId::from_section("history"), None);
        assert_eq!(EntryId::from_section("entry"), None);
    }

    #[test]
    fn ids_made_on_many_threads_at_one_second_are_all_different() {
        let threads: Vec<_> = (0..8)
            .map(|_| std::thread::spawn(|| (0..500).map(|_| EntryId::allocate(AT).expect("in range")).collect::<Vec<_>>()))
            .collect();
        let mut seen = HashSet::new();
        for thread in threads {
            for id in thread.join().expect("the thread ends") {
                assert!(id.as_str().contains(&format!("-{:08x}-", std::process::id())));
                assert!(seen.insert(id), "an id was made twice");
            }
        }
        assert_eq!(seen.len(), 4000);
    }

    #[test]
    fn a_record_is_named_by_its_entry_and_its_writer_and_sorts_by_when_it_was_written() {
        let id = EntryId::from_parts(AT, 7, 3).unwrap();
        let order = RecordOrder { written: 1_794_235_924_123, writer: 0x1A2C, sequence: 12 };
        let name = RecordName { id: id.clone(), order };
        assert_eq!(name.to_string(), "20261109-145204-00000007-0003-000001a1c0cb7e9b-00001a2c-0000000c");
        assert_eq!(RecordName::parse(&name.to_string()), Some(name.clone()));
        assert_eq!(RecordName::parse(&name.to_string().to_ascii_uppercase()), Some(name));
        let after_restart = RecordOrder { written: order.written + 1, writer: 0x0001, sequence: 0 };
        assert!(after_restart > order, "written later sorts later, whatever the sequence");
        assert!(order.next() > order && order.next().written == order.written);
        let wrong_orders = [
            "",
            "000001a1c5a7b29b-00001a2c",
            "000001a1c5a7b29b-00001a2c-0000000c-1",
            "00001a1c5a7b29b-00001a2c-0000000c",
            "000001a1c5a7b29b-+0001a2c-0000000c",
            "000001a1c5a7b29b-00001a2c-0000000g",
        ];
        for wrong in wrong_orders {
            assert_eq!(RecordOrder::parse(wrong), None, "{wrong}");
            assert_eq!(RecordName::parse(&format!("{id}-{wrong}")), None, "{wrong}");
        }
    }
}
