//! The file's lines while a step's operations apply to them, one after the
//! other, without parsing the whole file again for each. The file is parsed
//! once for where every record sits; inserting or removing a record moves
//! the records after it, which is kept up to date by arithmetic, and a key set
//! or removed is applied to that record's own lines, parsed alone. Only a key
//! set in a section the file does not hold yet, which adds the section at the
//! end of the file, parses the whole file again. A step over hundreds of
//! records costs one parse, not hundreds.

// -- Crate Imports --
use super::edit::{EditRefused, set_key};
use super::operation::{Change, StoreOperation, live_value, remove_key};
use super::record_operation::{insert_record, remove_record};
use crate::config::decode::{DecodedLine, DecodedText, TextEncoding};
use crate::config::ini::{IniDocument, parse};
use crate::config::record_span::{RecordHealth, RecordSpan};
use crate::config::records::is_record_name;

/// Lines under edit and where every record in them sits.
pub(in crate::config) struct LineEditor {
    encoding: TextEncoding,
    lines: Vec<DecodedLine>,
    spans: Vec<RecordSpan>,
}

impl LineEditor {
    pub(in crate::config) fn new(encoding: TextEncoding, lines: Vec<DecodedLine>) -> LineEditor {
        let spans = parse_lines(encoding, &lines).spans().to_vec();
        LineEditor {
            encoding,
            lines,
            spans,
        }
    }

    pub(in crate::config) fn into_lines(self) -> Vec<DecodedLine> {
        self.lines
    }

    /// Whether any copy of `section`, of any health, is in the lines.
    pub(super) fn holds(&self, section: &str) -> bool {
        self.spans
            .iter()
            .any(|span| span.name.eq_ignore_ascii_case(section))
    }

    /// The name of every live record, in file order.
    pub(super) fn live_names(&self) -> Vec<String> {
        self.spans
            .iter()
            .filter(|span| span.health != RecordHealth::Duplicate)
            .map(|span| span.name.clone())
            .collect()
    }

    /// The value of `key` in the live copy of `section`.
    pub(super) fn value_of(&self, section: &str, key: &str) -> Option<String> {
        let (document, _) = self.record(section)?;
        live_value(&document, section, key)
    }

    /// The entries of the intact live copy of `section`, keys in lower case.
    pub(super) fn entries_of(&self, section: &str) -> Option<Vec<(String, String)>> {
        let (document, _) = self.record(section)?;
        let intact = document.section(section)?;
        Some(
            intact
                .entries()
                .iter()
                .map(|entry| (entry.key.to_ascii_lowercase(), entry.value.clone()))
                .collect(),
        )
    }

    /// Apply one operation. Returns what changed, or `None` when nothing
    /// needed to; a refused operation leaves the lines as they were.
    pub(in crate::config) fn apply(
        &mut self,
        operation: &StoreOperation,
    ) -> Result<Option<Change>, EditRefused> {
        match operation {
            StoreOperation::SetKey {
                section,
                key,
                value,
            } => self.set(section, key, value),
            StoreOperation::RemoveKey { section, key } => self
                .edit_record(section, |lines, document| {
                    remove_key(lines, document, section, key)
                }),
            StoreOperation::InsertRecord {
                section,
                lines: record,
                after,
            } => {
                let inserted = insert_record(
                    &mut self.lines,
                    &self.spans,
                    section,
                    record,
                    after.as_deref(),
                );
                let Some((change, placed)) = inserted else {
                    return Ok(None);
                };
                for span in &mut self.spans {
                    span.header_line = moved_by_insert(span.header_line, placed.at, placed.count);
                    span.last_entry_line = span
                        .last_entry_line
                        .map(|line| moved_by_insert(line, placed.at, placed.count));
                }
                let record: Vec<DecodedLine> = record
                    .iter()
                    .map(|line| DecodedLine::from_text(line.clone()))
                    .collect();
                let mut span = record_span(self.encoding, &record, section);
                span.header_line += placed.header;
                span.last_entry_line = span.last_entry_line.map(|line| line + placed.header);
                let index = self
                    .spans
                    .iter()
                    .position(|other| other.header_line > span.header_line)
                    .unwrap_or(self.spans.len());
                self.spans.insert(index, span);
                Ok(Some(change))
            }
            StoreOperation::RemoveRecord { section } => {
                let Some((change, removed)) = remove_record(&mut self.lines, &self.spans, section)
                else {
                    return Ok(None);
                };
                self.spans
                    .retain(|span| !span.name.eq_ignore_ascii_case(section));
                for span in &mut self.spans {
                    span.header_line = moved_by_removal(span.header_line, &removed);
                    span.last_entry_line = span
                        .last_entry_line
                        .map(|line| moved_by_removal(line, &removed));
                }
                Ok(Some(change))
            }
        }
    }

    /// Set a key: in the live copy of its section, or, when the file has
    /// none, in a new section at the end.
    fn set(
        &mut self,
        section: &str,
        key: &str,
        value: &str,
    ) -> Result<Option<Change>, EditRefused> {
        if self.live(section).is_none() {
            if is_record_name(section) {
                return Err(EditRefused::RecordMissing {
                    record: section.to_owned(),
                });
            }
            let document = parse_lines(self.encoding, &self.lines);
            set_key(&mut self.lines, &document, section, key, value)?;
            self.spans = parse_lines(self.encoding, &self.lines).spans().to_vec();
            return Ok(Some(key_change(section, key, None, Some(value))));
        }
        self.edit_record(section, |lines, document| {
            let before = live_value(document, section, key);
            if before.as_deref() == Some(value) {
                return Ok(None);
            }
            set_key(lines, document, section, key, value)?;
            Ok(Some(key_change(section, key, before, Some(value))))
        })
    }

    /// Run `edit` on the live copy of `section`, alone, and put its lines
    /// back, moving the records after it by however many lines it gained or
    /// lost.
    fn edit_record(
        &mut self,
        section: &str,
        edit: impl FnOnce(&mut Vec<DecodedLine>, &IniDocument) -> Result<Option<Change>, EditRefused>,
    ) -> Result<Option<Change>, EditRefused> {
        let Some(index) = self.live(section) else {
            return Ok(None);
        };
        let span = self.spans[index].clone();
        let start = span.header_line - 1;
        let end = span.last_entry_line.unwrap_or(span.header_line);
        let Some((document, _)) = self.record(section) else {
            return Ok(None);
        };
        let mut record = self.lines[start..end].to_vec();
        let change = edit(&mut record, &document).map_err(|refused| match refused {
            EditRefused::SectionFaulted { header_line } => EditRefused::SectionFaulted {
                header_line: header_line + start,
            },
            other => other,
        })?;
        if change.is_none() {
            return Ok(None);
        }
        let reparsed = record_span(self.encoding, &record, section);
        let gained = record.len() as isize - (end - start) as isize;
        self.lines.splice(start..end, record);
        for (other_index, other) in self.spans.iter_mut().enumerate() {
            if other_index == index {
                other.last_entry_line = reparsed.last_entry_line.map(|line| line + start);
                other.health = reparsed.health;
            } else if other.header_line > span.header_line {
                other.header_line = other.header_line.saturating_add_signed(gained);
                other.last_entry_line = other
                    .last_entry_line
                    .map(|line| line.saturating_add_signed(gained));
            }
        }
        Ok(change)
    }

    /// The index of the live copy of `section`: the first that is not a
    /// duplicate.
    fn live(&self, section: &str) -> Option<usize> {
        self.spans.iter().position(|span| {
            span.name.eq_ignore_ascii_case(section) && span.health != RecordHealth::Duplicate
        })
    }

    /// The live copy of `section` parsed alone, and the index of its header.
    fn record(&self, section: &str) -> Option<(IniDocument, usize)> {
        let span = &self.spans[self.live(section)?];
        let start = span.header_line - 1;
        let end = span.last_entry_line.unwrap_or(span.header_line);
        Some((parse_lines(self.encoding, &self.lines[start..end]), start))
    }
}

/// Parse lines into a document, its diagnostics dropped.
pub(super) fn parse_lines(encoding: TextEncoding, lines: &[DecodedLine]) -> IniDocument {
    let text = DecodedText {
        encoding,
        lines: lines.to_vec(),
    };
    parse(&text, &mut Vec::new())
}

/// The span a record's own lines make, its header on line one.
fn record_span(encoding: TextEncoding, record: &[DecodedLine], section: &str) -> RecordSpan {
    parse_lines(encoding, record)
        .spans()
        .iter()
        .find(|span| span.name.eq_ignore_ascii_case(section))
        .cloned()
        .unwrap_or(RecordSpan {
            name: section.to_owned(),
            header_line: 1,
            last_entry_line: None,
            health: RecordHealth::Faulted,
        })
}

fn key_change(section: &str, key: &str, before: Option<String>, after: Option<&str>) -> Change {
    Change::Key {
        section: section.to_owned(),
        key: key.to_owned(),
        before,
        after: after.map(str::to_owned),
    }
}

/// A one-based line number after `count` lines went in at index `at`.
fn moved_by_insert(line: usize, at: usize, count: usize) -> usize {
    if line > at { line + count } else { line }
}

/// A one-based line number after the lines at the indices `removed` (in
/// order) went.
fn moved_by_removal(line: usize, removed: &[usize]) -> usize {
    line - removed.partition_point(|index| *index < line - 1)
}
