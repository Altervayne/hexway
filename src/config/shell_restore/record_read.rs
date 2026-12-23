//! Reading `shell-restore.ini`, strictly. A record either reads whole or is
//! damaged; nothing is guessed. A held record needs every key from
//! `installation` to `taskbar_state_applied`, each in range; a released one
//! needs only `held = no`, and its other keys count when they read. Past
//! 64 KB, undecodable, or with no `[restore]` section, a file is damaged.

// -- Crate Imports --
use super::RESTORE_SCHEMA;
use crate::config::decode::decode;
use crate::config::ini::{IniDocument, parse};
use crate::config::state_file::parse_instant;

/// The largest record read.
const MOST_RECORD_BYTES: usize = 64 * 1024;
/// The bits `ABM_GETSTATE` answers with: auto-hide and always on top.
const MOST_TASKBAR_STATE: u32 = 3;

/// The key of how the hold in place ended, its give-back not checked, with
/// its holder's start time.
pub(super) const INTENDED_END: &str = "intended_end";

/// How the last hold ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LastEnd {
    Clean,
    /// The holder ended without putting the taskbar back.
    Crash,
    /// The holder stopped answering while it held.
    Hang,
    /// A hold was found at start with no sign of how it ended.
    Unknown,
}

impl LastEnd {
    pub(super) fn token(self) -> &'static str {
        match self {
            LastEnd::Clean => "clean",
            LastEnd::Crash => "crash",
            LastEnd::Hang => "hang",
            LastEnd::Unknown => "unknown",
        }
    }

    fn parse(text: &str) -> Option<LastEnd> {
        [LastEnd::Clean, LastEnd::Crash, LastEnd::Hang, LastEnd::Unknown]
            .into_iter()
            .find(|end| end.token().eq_ignore_ascii_case(text))
    }
}

/// A hold in place: who holds it, what Windows' taskbar was, and what Hexway
/// set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hold {
    pub owner_id: u32,
    /// The holder's creation time, as a FILETIME, so a reused process id is
    /// never taken for it.
    pub owner_started: u64,
    /// The `ABM_GETSTATE` bits found before the change: what to put back.
    pub before: u32,
    /// The bits Hexway set.
    pub applied: u32,
    /// When the hold began, in seconds since 1970 UTC; 0 when unknown.
    pub taken_at: i64,
}

/// What a record of this installation says.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RestoreRecord {
    /// `held = yes`, with what it holds.
    pub hold: Option<Hold>,
    pub last_end: Option<LastEnd>,
    /// How the hold in place ended, when its give-back could not be checked.
    pub intended_end: Option<LastEnd>,
    /// When the last unclean end was found, and the one before it, in
    /// seconds since 1970 UTC.
    pub unclean_at: Option<i64>,
    pub previous_unclean_at: Option<i64>,
}

/// What reading the record found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecordRead {
    /// No file.
    Absent,
    /// A record of this installation that reads.
    Here(RestoreRecord),
    /// A held record of a newer schema: its frozen keys, enough to restore.
    Newer(Hold),
    /// A held record of another installation: copied from another PC.
    Foreign,
    /// A hold may exist, but its original cannot be known.
    Damaged,
}

/// Read `bytes` as the record of `installation`.
pub(super) fn read_record(bytes: &[u8], installation: &str) -> RecordRead {
    if bytes.len() > MOST_RECORD_BYTES {
        return RecordRead::Damaged;
    }
    let Ok(text) = decode(bytes) else {
        return RecordRead::Damaged;
    };
    let document = parse(&text, &mut Vec::new());
    read_document(&document, installation)
}

fn read_document(document: &IniDocument, installation: &str) -> RecordRead {
    let Some(section) = document.section("restore") else {
        return RecordRead::Damaged;
    };
    let value = |key: &str| section.entry(key).map(|entry| entry.value.trim().to_owned());
    let number = |key: &str| value(key).and_then(|text| text.parse::<u64>().ok());
    let instant = |key: &str| value(key).and_then(|text| parse_instant(&text));
    let held = match value("held").map(|text| text.to_ascii_lowercase()).as_deref() {
        Some("yes") => true,
        Some("no") => false,
        _ => return RecordRead::Damaged,
    };
    let ours = value("installation").is_some_and(|text| text.eq_ignore_ascii_case(installation));
    let released = RestoreRecord {
        hold: None,
        last_end: value("last_end").and_then(|text| LastEnd::parse(&text)),
        intended_end: None,
        unclean_at: instant("unclean_at"),
        previous_unclean_at: instant("previous_unclean_at"),
    };
    if !held {
        // Another installation's released record says nothing about this one.
        return RecordRead::Here(if ours { released } else { RestoreRecord::default() });
    }
    let Some(schema) = number("schema").filter(|schema| *schema >= 1) else {
        return RecordRead::Damaged;
    };
    let installation_reads = value("installation").is_some_and(|text| text.len() == 16 && text.bytes().all(|byte| byte.is_ascii_hexdigit()));
    if !installation_reads {
        return RecordRead::Damaged;
    }
    let state = |key: &str| number(key).filter(|bits| *bits <= u64::from(MOST_TASKBAR_STATE)).map(|bits| bits as u32);
    let owner_id = number("owner_pid").and_then(|id| u32::try_from(id).ok()).filter(|id| *id != 0);
    let frozen = (owner_id, number("owner_started"), state("taskbar_state_before"), state("taskbar_state_applied"));
    let (Some(owner_id), Some(owner_started), Some(before), Some(applied)) = frozen else {
        return RecordRead::Damaged;
    };
    if !ours {
        return RecordRead::Foreign;
    }
    let hold = Hold { owner_id, owner_started, before, applied, taken_at: instant("taken_at").unwrap_or(0) };
    if schema > u64::from(RESTORE_SCHEMA) {
        return RecordRead::Newer(hold);
    }
    let intended_end = value(INTENDED_END).and_then(|text| end_of_hold(&text, owner_started));
    RecordRead::Here(RestoreRecord { hold: Some(hold), intended_end, ..released })
}

/// The text `INTENDED_END` holds: `end`, of the hold whose holder started at
/// `owner_started`.
pub(super) fn intended_end_text(end: LastEnd, owner_started: u64) -> String {
    format!("{} {owner_started}", end.token())
}

/// The end `text` gives, when it is of the hold whose holder started at
/// `owner_started`: a version that does not know the key leaves an earlier
/// hold's behind.
fn end_of_hold(text: &str, owner_started: u64) -> Option<LastEnd> {
    let (end, started) = text.split_once(' ')?;
    LastEnd::parse(end).filter(|_| started.trim().parse() == Ok(owner_started))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Hold, LastEnd, RecordRead, RestoreRecord, read_record};

    const HERE: &str = "5d1f0c8a93b7e214";

    fn held(extra: &str) -> String {
        format!(
            "[restore]\nschema = 1\ninstallation = {HERE}\nheld = yes\nowner_pid = 14212\nowner_started = 134045964123456789\n\
             taskbar_state_before = 2\ntaskbar_state_applied = 3\ntaken_at = 2026-10-12T10:41:07Z\n{extra}"
        )
    }

    #[test]
    fn a_whole_held_record_reads_with_what_to_put_back() {
        let RecordRead::Here(record) = read_record(held("last_end = clean\n").as_bytes(), HERE) else {
            panic!("a hold of this installation");
        };
        let hold = record.hold.expect("held");
        assert_eq!((hold.owner_id, hold.owner_started), (14212, 134_045_964_123_456_789));
        assert_eq!((hold.before, hold.applied), (2, 3));
        assert_eq!(hold.taken_at, 1_791_801_667);
        assert_eq!(record.last_end, Some(LastEnd::Clean));
    }

    #[test]
    fn a_held_record_missing_any_frozen_key_is_damaged() {
        let whole = held("");
        for key in ["schema", "installation", "owner_pid", "owner_started", "taskbar_state_before", "taskbar_state_applied"] {
            let broken: String = whole.lines().filter(|line| !line.starts_with(key)).map(|line| format!("{line}\n")).collect();
            assert_eq!(read_record(broken.as_bytes(), HERE), RecordRead::Damaged, "{key}");
        }
        let out_of_range = whole.replace("taskbar_state_before = 2", "taskbar_state_before = 4");
        assert_eq!(read_record(out_of_range.as_bytes(), HERE), RecordRead::Damaged);
        let no_owner = whole.replace("owner_pid = 14212", "owner_pid = 0");
        assert_eq!(read_record(no_owner.as_bytes(), HERE), RecordRead::Damaged);
        let unsure = whole.replace("held = yes", "held = maybe");
        assert_eq!(read_record(unsure.as_bytes(), HERE), RecordRead::Damaged, "a hold that may exist");
        assert_eq!(read_record(b"[notes]\nheld = no\n", HERE), RecordRead::Damaged, "no [restore] section");
        assert_eq!(read_record(&[0xFF, 0xFE, 0x00], HERE), RecordRead::Damaged, "undecodable");
        let huge = format!("{whole}; {}\n", "x".repeat(70 * 1024));
        assert_eq!(read_record(huge.as_bytes(), HERE), RecordRead::Damaged, "over 64 KB");
        let no_time = whole.replace("taken_at = 2026-10-12T10:41:07Z", "taken_at = later");
        assert!(matches!(read_record(no_time.as_bytes(), HERE), RecordRead::Here(_)), "taken_at is not frozen");
    }

    #[test]
    fn another_installation_s_hold_is_foreign_and_a_newer_schema_keeps_its_frozen_keys() {
        assert_eq!(read_record(held("").as_bytes(), "0000000000000000"), RecordRead::Foreign);
        let newer = held("colour = blue\n").replace("schema = 1", "schema = 7");
        let expected = Hold { owner_id: 14212, owner_started: 134_045_964_123_456_789, before: 2, applied: 3, taken_at: 1_791_801_667 };
        assert_eq!(read_record(newer.as_bytes(), HERE), RecordRead::Newer(expected));
        let foreign_released = "[restore]\ninstallation = 0000000000000000\nheld = no\nlast_end = crash\n";
        assert_eq!(read_record(foreign_released.as_bytes(), HERE), RecordRead::Here(RestoreRecord::default()));
    }

    #[test]
    fn a_released_record_keeps_how_the_last_hold_ended() {
        let text = format!(
            "[restore]\nschema = 1\ninstallation = {HERE}\nheld = no\nlast_end = Crash\nunclean_at = 2026-10-11T08:02:51Z\n\
             previous_unclean_at = 2026-10-11T08:00:00Z\n"
        );
        let RecordRead::Here(record) = read_record(text.as_bytes(), HERE) else { panic!("released") };
        assert_eq!(record.hold, None);
        assert_eq!(record.last_end, Some(LastEnd::Crash));
        assert_eq!(record.unclean_at.zip(record.previous_unclean_at).map(|(last, before)| last - before), Some(171));
        let odd = "[restore]\nheld = no\nlast_end = sideways\n";
        assert_eq!(read_record(odd.as_bytes(), HERE), RecordRead::Here(RestoreRecord::default()));
    }
}
