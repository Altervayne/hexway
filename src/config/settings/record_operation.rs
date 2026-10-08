//! Inserting and removing whole records on the file's lines. An insert lands
//! after the last record of its class, one blank line before its header, and
//! does nothing when any copy of its name exists, so a replay after a reload
//! never doubles it; a removal takes every copy of the name, interior comments
//! included, so a reported duplicate is never promoted to live.

// -- Crate Imports --
use super::operation::{Change, RecordLines};
use crate::config::decode::DecodedLine;
use crate::config::record_span::RecordSpan;
use crate::config::records::{header_parent, record_class_token};

/// Where an insert put its lines: the first of them, how many, and the
/// header's.
pub(super) struct Inserted {
    pub(super) at: usize,
    pub(super) count: usize,
    pub(super) header: usize,
}

/// Insert a record unless any copy of its name exists, one blank line before
/// its header. Lines are placed by `spans`, where every record sits in them.
pub(super) fn insert_record(
    lines: &mut Vec<DecodedLine>,
    spans: &[RecordSpan],
    section: &str,
    record: &[String],
    after: Option<&str>,
) -> Option<(Change, Inserted)> {
    let exists = spans
        .iter()
        .any(|span| span.name.eq_ignore_ascii_case(section));
    if exists || record.is_empty() {
        return None;
    }
    let anchor = after
        .and_then(|name| {
            spans
                .iter()
                .find(|span| span.name.eq_ignore_ascii_case(name))
        })
        .or_else(|| placement_anchor(spans, section));
    let position = anchor.map_or(lines.len(), |span| {
        span.last_entry_line.unwrap_or(span.header_line)
    });
    let mut inserted: Vec<DecodedLine> = Vec::new();
    let previous_is_blank = position == 0 || lines[position - 1].text.trim().is_empty();
    if !previous_is_blank {
        inserted.push(DecodedLine::from_text(String::new()));
    }
    inserted.extend(
        record
            .iter()
            .map(|line| DecodedLine::from_text(line.clone())),
    );
    let next_is_text = lines
        .get(position)
        .is_some_and(|line| !line.text.trim().is_empty());
    if next_is_text {
        inserted.push(DecodedLine::from_text(String::new()));
    }
    let placed = Inserted {
        at: position,
        count: inserted.len(),
        header: position + usize::from(!previous_is_blank),
    };
    lines.splice(position..position, inserted);
    let change = Change::Record {
        section: section.to_owned(),
        before: None,
        after: Some(RecordLines {
            lines: record.to_vec(),
            preceding: anchor.map(|span| span.name.clone()),
        }),
    };
    Some((change, placed))
}

/// Where a new record goes when no record is named: after the last record of
/// its class (a child after the last child of its class under the same parent,
/// else after the parent), else at the end of the file.
fn placement_anchor<'a>(spans: &'a [RecordSpan], section: &str) -> Option<&'a RecordSpan> {
    let class = record_class_token(section)?;
    if let Some(parent) = header_parent(section) {
        let parent_id = parent.split_once('.').map_or("", |(_, id)| id);
        let sibling_prefix = format!("{class}.{parent_id}.");
        return spans
            .iter()
            .rev()
            .find(|span| starts_with_ignoring_case(&span.name, &sibling_prefix))
            .or_else(|| {
                spans
                    .iter()
                    .find(|span| span.name.eq_ignore_ascii_case(&parent))
            });
    }
    spans
        .iter()
        .rev()
        .find(|span| record_class_token(&span.name) == Some(class))
}

fn starts_with_ignoring_case(text: &str, prefix: &str) -> bool {
    text.get(..prefix.len())
        .is_some_and(|start| start.eq_ignore_ascii_case(prefix))
}

/// Remove every copy of a record, header through last entry, interior
/// comments included. A comment above a header may introduce something else,
/// so it stays; a join that leaves two blank lines loses one. Returns what
/// changed and the indices the removed lines had, in order.
pub(super) fn remove_record(
    lines: &mut Vec<DecodedLine>,
    spans: &[RecordSpan],
    section: &str,
) -> Option<(Change, Vec<usize>)> {
    let original_length = lines.len();
    let mut origin: Vec<usize> = (0..original_length).collect();
    let copies: Vec<&RecordSpan> = spans
        .iter()
        .filter(|span| span.name.eq_ignore_ascii_case(section))
        .collect();
    let first = copies.first()?;
    let preceding = spans
        .iter()
        .take_while(|span| span.header_line < first.header_line)
        .filter(|span| !span.name.eq_ignore_ascii_case(section))
        .last()
        .map(|span| span.name.clone());
    let mut removed_lines: Vec<String> = Vec::new();
    for span in &copies {
        let end = span.last_entry_line.unwrap_or(span.header_line);
        removed_lines.extend(
            lines[span.header_line - 1..end]
                .iter()
                .map(|line| line.text.clone()),
        );
    }
    for span in copies.iter().rev() {
        let start = span.header_line - 1;
        let end = span.last_entry_line.unwrap_or(span.header_line);
        lines.drain(start..end);
        origin.drain(start..end);
        let blank = |index: usize| {
            lines
                .get(index)
                .is_some_and(|line| line.text.trim().is_empty())
        };
        let at_end = start == lines.len();
        if start > 0 && blank(start - 1) && (blank(start) || at_end) {
            lines.remove(start - 1);
            origin.remove(start - 1);
        } else if start == 0 && blank(0) {
            lines.remove(0);
            origin.remove(0);
        }
    }
    let mut kept = origin.into_iter().peekable();
    let removed: Vec<usize> = (0..original_length)
        .filter(|index| {
            if kept.peek() == Some(index) {
                kept.next();
                false
            } else {
                true
            }
        })
        .collect();
    let change = Change::Record {
        section: section.to_owned(),
        before: Some(RecordLines {
            lines: removed_lines,
            preceding,
        }),
        after: None,
    };
    Some((change, removed))
}
