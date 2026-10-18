//! The four operations every in-app change to `settings.ini` is made of: set a
//! key, remove a key, insert a record, remove a record. Each works on the
//! file's own lines, so every line outside it survives exactly as written,
//! and each is safe to replay after a reload: a set on a record the file no
//! longer holds is refused rather than leaving a stray fragment, an insert of
//! a record that already exists does nothing, and a removal takes every copy
//! of what it removes, so a reported duplicate is never promoted to live. Each
//! applied operation reports what it changed, with the text it replaced, for
//! undo.

// -- Crate Imports --
use super::edit::EditRefused;
use crate::config::decode::DecodedLine;
use crate::config::ini::IniDocument;
use crate::config::line_kind::{LineKind, classify_line};
use crate::config::look::SettingKey;
use crate::config::record_span::{RecordHealth, RecordSpan};
use crate::config::records::is_record_name;

// ##############
// # Operations #
// ##############

/// One change to the file's lines.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StoreOperation {
    SetKey {
        section: String,
        key: String,
        value: String,
    },
    RemoveKey {
        section: String,
        key: String,
    },
    /// `lines` hold the whole record, its header first. `after` names the
    /// record it goes after when that one is still there.
    InsertRecord {
        section: String,
        lines: Vec<String>,
        after: Option<String>,
    },
    RemoveRecord {
        section: String,
    },
}

impl StoreOperation {
    /// What a report names the operation by: the key of a setting, the
    /// record itself for a record.
    pub fn subject(&self) -> &str {
        match self {
            StoreOperation::SetKey { section, key, .. }
            | StoreOperation::RemoveKey { section, key } => {
                if is_record_name(section) {
                    section
                } else {
                    key
                }
            }
            StoreOperation::InsertRecord { section, .. }
            | StoreOperation::RemoveRecord { section } => section,
        }
    }

    /// Whether it sets or removes the setting `setting`.
    pub fn names_setting(&self, setting: SettingKey) -> bool {
        match self {
            StoreOperation::SetKey { section, key, .. } | StoreOperation::RemoveKey { section, key } => {
                section.eq_ignore_ascii_case(setting.section()) && key.eq_ignore_ascii_case(setting.name())
            }
            StoreOperation::InsertRecord { .. } | StoreOperation::RemoveRecord { .. } => false,
        }
    }
}

/// A record's lines as they were, and the record that came before it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecordLines {
    pub lines: Vec<String>,
    pub preceding: Option<String>,
}

impl RecordLines {
    /// The entries the lines hold, keys in lower case, in order.
    pub(super) fn entries(&self) -> Vec<(String, String)> {
        self.lines
            .iter()
            .filter_map(|line| match classify_line(line) {
                LineKind::Entry(Ok((key, value))) => {
                    Some((key.to_ascii_lowercase(), value.to_owned()))
                }
                _ => None,
            })
            .collect()
    }

    pub(super) fn text_length(&self) -> usize {
        self.lines.iter().map(String::len).sum()
    }
}

/// What one applied operation changed: the raw text before and after.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change {
    Key {
        section: String,
        key: String,
        before: Option<String>,
        after: Option<String>,
    },
    Record {
        section: String,
        before: Option<RecordLines>,
        after: Option<RecordLines>,
    },
}

impl Change {
    /// The record or section the change touched.
    pub fn section(&self) -> &str {
        match self {
            Change::Key { section, .. } | Change::Record { section, .. } => section,
        }
    }

    /// Whether the change leaves things as they were.
    pub(super) fn is_unchanged(&self) -> bool {
        match self {
            Change::Key { before, after, .. } => before == after,
            Change::Record { before, after, .. } => before == after,
        }
    }

    /// The pictures the change's text names, before and after.
    pub(super) fn image_names(&self, names: &mut Vec<String>) {
        let mut texts: Vec<&str> = Vec::new();
        match self {
            Change::Key { before, after, .. } => {
                texts.extend(before.as_deref());
                texts.extend(after.as_deref());
            }
            Change::Record { before, after, .. } => {
                for lines in before.iter().chain(after) {
                    texts.extend(lines.lines.iter().map(String::as_str));
                }
            }
        }
        for text in texts {
            crate::config::image_names_in(text, names);
        }
    }

    /// The text the change holds, for the history's bound.
    pub(super) fn text_length(&self) -> usize {
        match self {
            Change::Key { before, after, .. } => {
                before.as_ref().map_or(0, String::len) + after.as_ref().map_or(0, String::len)
            }
            Change::Record { before, after, .. } => {
                before.as_ref().map_or(0, RecordLines::text_length)
                    + after.as_ref().map_or(0, RecordLines::text_length)
            }
        }
    }
}

// ############
// # Applying #
// ############

/// The value of `key` in the live copy of `section`, if it has one.
pub(super) fn live_value(document: &IniDocument, section: &str, key: &str) -> Option<String> {
    document
        .section(section)
        .and_then(|intact| intact.entry(key))
        .map(|entry| entry.value.clone())
}

/// The first copy of `section` that is not a duplicate.
fn live_span<'a>(document: &'a IniDocument, section: &str) -> Option<&'a RecordSpan> {
    document.spans().iter().find(|span| {
        span.name.eq_ignore_ascii_case(section) && span.health != RecordHealth::Duplicate
    })
}

/// Remove every entry of `key` in the live copy of `section`.
pub(super) fn remove_key(
    lines: &mut Vec<DecodedLine>,
    document: &IniDocument,
    section: &str,
    key: &str,
) -> Result<Option<Change>, EditRefused> {
    let Some(span) = live_span(document, section) else {
        return Ok(None);
    };
    if span.health == RecordHealth::Faulted {
        return Err(EditRefused::SectionFaulted {
            header_line: span.header_line,
        });
    }
    let before = live_value(document, section, key);
    let Some(last) = span.last_entry_line else {
        return Ok(None);
    };
    let mut removed = false;
    // Line numbers are one-based: the entries sit after the header line.
    for index in (span.header_line..last).rev() {
        let is_key = matches!(
            classify_line(&lines[index].text),
            LineKind::Entry(Ok((found, _))) if found.eq_ignore_ascii_case(key)
        );
        if is_key {
            lines.remove(index);
            removed = true;
        }
    }
    Ok(removed.then(|| Change::Key {
        section: section.to_owned(),
        key: key.to_owned(),
        before,
        after: None,
    }))
}
