//! An entry as the keys of its `[entry.<id>]` section, and back. Every kind
//! writes `kind` and `created` first. A required key that is missing or does
//! not read makes the whole section one this build does not read: it stays
//! in the file as it is. An optional key that does not read is absent, and
//! nothing is reported. An update record names the keys it sets; an empty
//! value takes the key out.

// -- Std Imports --
use std::path::PathBuf;

// -- Crate Imports --
use super::entry::{
    CAPTURE_MODES, ENTRY_KINDS, EntryBody, EntryKind, FileId, FileReference, HistoryEntry, Measure, Payload,
    RULER_MODES, Recording, SOUNDS, Screenshot, TextRead, one_line, token_of, value_of,
};
use super::entry_id::EntryId;
use crate::config::ini::IniSection;
use crate::config::settings::StoreOperation;
use crate::config::state_file::{format_instant, parse_instant};
use crate::config::values::parse_bool;

const DROPPED: &str = "dropped";
// The first and last instants the calendar writes: 1900-01-01T00:00:00Z and
// 2200-12-31T23:59:59Z.
pub(super) const EARLIEST_WRITTEN: i64 = -2_208_988_800;
pub(super) const LATEST_WRITTEN: i64 = 7_289_654_399;

/// The keys an update record sets on one entry, each `(key, value)` in
/// lower case; an empty value takes the key out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EntryUpdate {
    pub id: EntryId,
    pub keys: Vec<(String, String)>,
}

impl EntryUpdate {
    /// The update that marks an entry's clipboard-only image as dropped.
    pub fn payload_dropped(id: &EntryId) -> EntryUpdate {
        let keys = [("payload", DROPPED), ("payload_bytes", "")];
        EntryUpdate {
            id: id.clone(),
            keys: keys.iter().map(|(key, value)| ((*key).to_owned(), (*value).to_owned())).collect(),
        }
    }

    /// The update that points a screenshot at `file`, the place it was
    /// saved to after all, and takes out the image it kept meanwhile: the
    /// fold then deletes that payload. Nothing for a path that is not valid
    /// Unicode.
    pub fn file_saved(id: &EntryId, file: &FileReference) -> Option<EntryUpdate> {
        let mut keys = Vec::new();
        file_fields(Some(file), &mut |key, value| keys.extend(value.map(|value| (key.to_owned(), value))));
        if keys.is_empty() {
            return None;
        }
        keys.extend(["payload", "payload_bytes"].map(|key| (key.to_owned(), String::new())));
        Some(EntryUpdate { id: id.clone(), keys })
    }

    /// The update that points an entry at `file`, where its file was found
    /// moved; everything else it keeps. Nothing for a path that is not
    /// valid Unicode.
    pub fn file_moved(id: &EntryId, file: &FileReference) -> Option<EntryUpdate> {
        let mut keys = Vec::new();
        file_fields(Some(file), &mut |key, value| keys.extend(value.map(|value| (key.to_owned(), value))));
        (!keys.is_empty()).then(|| EntryUpdate { id: id.clone(), keys })
    }

    /// The update that gives a recording the frame size and length read from
    /// its file, each when given; nothing when neither is.
    pub fn recording_facts(id: &EntryId, size: Option<(u32, u32)>, duration_ms: Option<u64>) -> Option<EntryUpdate> {
        let mut keys = Vec::new();
        if let Some((width, height)) = size {
            keys.extend([("width".to_owned(), width.to_string()), ("height".to_owned(), height.to_string())]);
        }
        keys.extend(duration_ms.map(|duration| ("duration_ms".to_owned(), duration.to_string())));
        (!keys.is_empty()).then(|| EntryUpdate { id: id.clone(), keys })
    }

    /// The store operations that apply it to the entry's section.
    pub fn operations(&self) -> Vec<StoreOperation> {
        let section = self.id.section();
        self.keys
            .iter()
            .map(|(key, value)| {
                if value.is_empty() {
                    StoreOperation::RemoveKey { section: section.clone(), key: key.clone() }
                } else {
                    StoreOperation::SetKey { section: section.clone(), key: key.clone(), value: value.clone() }
                }
            })
            .collect()
    }
}

impl HistoryEntry {
    /// The keys it is written as, in order.
    pub fn fields(&self) -> Vec<(&'static str, String)> {
        let kind = token_of(&ENTRY_KINDS, self.kind());
        let created = format_instant(writable_instant(self.created)).unwrap_or_default();
        let mut fields = vec![("kind", kind.to_owned()), ("created", created)];
        let mut put = |key: &'static str, value: Option<String>| fields.extend(value.map(|value| (key, value)));
        match &self.body {
            EntryBody::Screenshot(shot) => {
                put("mode", Some(shot.mode.token().to_owned()));
                put("width", Some(shot.width.to_string()));
                put("height", Some(shot.height.to_string()));
                file_fields(shot.file.as_ref(), &mut put);
                put("payload_bytes", shot.payload.and_then(|payload| match payload {
                    Payload::Kept { bytes } => Some(bytes.to_string()),
                    Payload::Dropped => None,
                }));
                put("payload", (shot.payload == Some(Payload::Dropped)).then(|| DROPPED.to_owned()));
                put("edited", shot.edited.and_then(format_instant));
                put("thumb_rev", (shot.thumb_rev != 0).then(|| shot.thumb_rev.to_string()));
            }
            EntryBody::Recording(recording) => {
                file_fields(recording.file.as_ref(), &mut put);
                put("width", recording.width.map(|width| width.to_string()));
                put("height", recording.height.map(|height| height.to_string()));
                put("duration_ms", recording.duration_ms.map(|duration| duration.to_string()));
                put("sound", Some(token_of(&SOUNDS, recording.sound).to_owned()));
                put("recovered", recording.recovered.then(|| "true".to_owned()));
                put("edited", recording.edited.and_then(format_instant));
                put("thumb_rev", (recording.thumb_rev != 0).then(|| recording.thumb_rev.to_string()));
            }
            EntryBody::Text(text) => {
                put("characters", Some(text.characters.to_string()));
                put("lines", Some(text.lines.to_string()));
                put("text_kept", text.text_kept.then(|| "true".to_owned()));
                put("text_too_long", text.too_long.then(|| "true".to_owned()));
            }
            EntryBody::Measure(measure) => {
                put("mode", Some(measure.mode.token().to_owned()));
                put("width", Some(measure.width.to_string()));
                put("height", Some(measure.height.to_string()));
                put("copied", Some(one_line(&measure.copied)));
            }
        }
        fields
    }

    /// Its whole section, header first, for a new entry.
    pub fn record_lines(&self) -> Vec<String> {
        let header = format!("[{}]", self.id.section());
        let keys = self.fields().into_iter().map(|(key, value)| format!("{key} = {value}"));
        std::iter::once(header).chain(keys).collect()
    }

    /// The entry with `update`'s keys set and taken out, or `None` when the
    /// result no longer reads.
    pub fn updated(&self, update: &EntryUpdate) -> Option<HistoryEntry> {
        let mut keys: Vec<(String, String)> =
            self.fields().into_iter().map(|(key, value)| (key.to_owned(), value)).collect();
        for (key, value) in &update.keys {
            keys.retain(|(kept, _)| !kept.eq_ignore_ascii_case(key));
            if !value.is_empty() {
                keys.push((key.clone(), value.clone()));
            }
        }
        HistoryEntry::from_keys(self.id.clone(), &keys)
    }

    /// The entry `keys` hold, or `None` when they do not read as one.
    pub(super) fn from_keys(id: EntryId, keys: &[(String, String)]) -> Option<HistoryEntry> {
        let lookup = |wanted: &str| keys.iter().find(|(key, _)| key.eq_ignore_ascii_case(wanted)).map(|(_, value)| value.as_str());
        entry_of(id, lookup)
    }

    /// The entry a section's keys hold, or `None` when it is of a kind this
    /// build does not read or a required key does not read.
    pub(super) fn from_section(id: EntryId, section: &IniSection) -> Option<HistoryEntry> {
        entry_of(id, |key| section.entry(key).map(|entry| entry.value.as_str()))
    }
}

/// The entry `lookup`'s keys hold; a key looked up by its lower-case name.
fn entry_of<'a>(id: EntryId, lookup: impl Fn(&str) -> Option<&'a str>) -> Option<HistoryEntry> {
    let number = |key: &str| lookup(key).and_then(|value| value.parse::<u64>().ok());
    let size = |key: &str| number(key).and_then(|value| u32::try_from(value).ok());
    let flag = |key: &str| lookup(key).and_then(|value| parse_bool(value).ok()).unwrap_or(false);
    let kind = value_of(&ENTRY_KINDS, lookup("kind")?)?;
    let created = parse_instant(lookup("created")?)?;
    let body = match kind {
        EntryKind::Screenshot => EntryBody::Screenshot(Screenshot {
            mode: CAPTURE_MODES.into_iter().find(|mode| lookup("mode").is_some_and(|text| text.eq_ignore_ascii_case(mode.token())))?,
            width: size("width")?,
            height: size("height")?,
            file: file_reference(&lookup),
            payload: match lookup("payload") {
                Some(value) if value.eq_ignore_ascii_case(DROPPED) => Some(Payload::Dropped),
                _ => number("payload_bytes").map(|bytes| Payload::Kept { bytes }),
            },
            edited: lookup("edited").and_then(parse_instant),
            thumb_rev: size("thumb_rev").unwrap_or(0),
        }),
        EntryKind::Recording => {
            let recovered = flag("recovered");
            let duration_ms = number("duration_ms");
            if duration_ms.is_none() && !recovered {
                return None;
            }
            EntryBody::Recording(Recording {
                file: file_reference(&lookup),
                width: size("width"),
                height: size("height"),
                duration_ms,
                sound: value_of(&SOUNDS, lookup("sound")?)?,
                recovered,
                edited: lookup("edited").and_then(parse_instant),
                thumb_rev: size("thumb_rev").unwrap_or(0),
            })
        }
        EntryKind::Text => EntryBody::Text(TextRead {
            characters: size("characters")?,
            lines: size("lines")?,
            text_kept: flag("text_kept"),
            too_long: flag("text_too_long"),
        }),
        EntryKind::Measure => EntryBody::Measure(Measure {
            mode: RULER_MODES.into_iter().find(|mode| lookup("mode").is_some_and(|text| text.eq_ignore_ascii_case(mode.token())))?,
            width: size("width")?,
            height: size("height")?,
            copied: one_line(lookup("copied")?),
        }),
    };
    Some(HistoryEntry { id, created, body })
}

/// `instant` within the calendar's years, the only ones an instant is
/// written in: a time outside is written as the nearer end, so the entry
/// still reads.
pub(in crate::config) fn writable_instant(instant: i64) -> i64 {
    instant.clamp(EARLIEST_WRITTEN, LATEST_WRITTEN)
}

/// Write a file reference's keys; nothing for none, or for a path that is
/// not valid Unicode.
pub(super) fn file_fields(file: Option<&FileReference>, put: &mut impl FnMut(&'static str, Option<String>)) {
    let Some((file, path)) = file.and_then(|file| Some((file, file.path.to_str()?))) else {
        return;
    };
    put("file", Some(path.to_owned()));
    put("size", Some(file.size.to_string()));
    put("written", Some(file.written.to_string()));
    put("file_id", file.file_id.map(|file_id| {
        let id: String = file_id.id.iter().map(|byte| format!("{byte:02x}")).collect();
        format!("{:016x}-{id}", file_id.volume)
    }));
    put("volume", file.volume.map(|serial| format!("{serial:08x}")));
}

/// The file reference `lookup` holds: the path, size and write time all
/// read, the file id and the volume serial when they read.
fn file_reference<'a>(lookup: &impl Fn(&str) -> Option<&'a str>) -> Option<FileReference> {
    let number = |key: &str| lookup(key).and_then(|value| value.parse::<u64>().ok());
    let hex = |text: &str| text.len() == 8 && text.bytes().all(|byte| byte.is_ascii_hexdigit());
    let serial = |text: &str| hex(text).then(|| u32::from_str_radix(text, 16).ok()).flatten();
    Some(FileReference {
        path: PathBuf::from(lookup("file").filter(|path| !path.is_empty())?),
        size: number("size")?,
        written: number("written")?,
        file_id: lookup("file_id").and_then(parse_file_id),
        volume: lookup("volume").and_then(serial),
    })
}

/// `<volume 16 hex>-<id 32 hex>`, in any case.
fn parse_file_id(text: &str) -> Option<FileId> {
    let (volume, id) = text.split_once('-')?;
    let hex = |part: &str| part.bytes().all(|byte| byte.is_ascii_hexdigit());
    if volume.len() != 16 || id.len() != 32 || !hex(volume) || !hex(id) {
        return None;
    }
    let mut bytes = [0u8; 16];
    for (index, byte) in bytes.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&id[index * 2..index * 2 + 2], 16).ok()?;
    }
    Some(FileId { volume: u64::from_str_radix(volume, 16).ok()?, id: bytes })
}
