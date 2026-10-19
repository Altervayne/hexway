//! Labels: text on a page that takes cells, as a heading over a row of
//! tiles, or a divider when it holds no text. A label sits on a page, never
//! in a group; it names its cell as a page's tiles do, and its size within
//! the label's bounds. Its text is kept as written when read (never cut); an
//! edit or an import writes it through one normalization, so a pasted line
//! break can never become a line of the file.

// -- Crate Imports --
use super::StartRecordSink;
use super::footprint::{Footprint, LABEL_FOOTPRINTS, read_footprint};
use super::grid::Anchor;
use super::layout_records::{read_cell, read_order, report_known_keys};
use super::names::{RecordName, StartClass, parse_reference};
use super::problem::StartProblem;
use crate::config::ini::IniSection;
use crate::config::look::parse_token;
use crate::config::values::{non_empty_value, read_value};

/// The most characters an edit or an import writes into a label.
pub const LABEL_TEXT_CAP: usize = 80;

/// Where a label's text sits across its cells.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LabelAlign {
    #[default]
    Left,
    Center,
    Right,
}

impl LabelAlign {
    const TOKENS: [(LabelAlign, &'static str); 3] = [
        (LabelAlign::Left, "left"),
        (LabelAlign::Center, "center"),
        (LabelAlign::Right, "right"),
    ];

    /// The token `settings.ini` writes.
    pub fn token(self) -> &'static str {
        Self::TOKENS
            .iter()
            .find(|(align, _)| *align == self)
            .map_or("left", |(_, token)| token)
    }

    fn parse(raw_value: &str) -> Result<LabelAlign, &'static str> {
        parse_token(raw_value, &Self::TOKENS, "left, center, or right")
    }
}

/// A label as Start shows it: text over cells, or a divider with none.
#[derive(Clone, Debug, PartialEq)]
pub struct StartLabel {
    /// Its text as written; empty for a divider.
    pub text: String,
    pub size: Footprint,
    pub align: LabelAlign,
    /// Its record, `label.<id>`.
    pub record: String,
}

/// A label as written. Its parent is always a page.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::config) struct LabelRecord {
    pub(in crate::config) id: String,
    pub(in crate::config) page: String,
    pub(in crate::config) order: Option<u32>,
    pub(in crate::config) size: Footprint,
    /// Its text as written; `None` for a divider.
    pub(in crate::config) text: Option<String>,
    pub(in crate::config) align: LabelAlign,
    /// The cell it names on its page, `col` then `row`.
    pub(in crate::config) cell: Option<Anchor>,
    pub(in crate::config) line_number: usize,
}

const LABEL_KEYS: [&str; 7] = ["parent", "order", "col", "row", "size", "text", "align"];

/// A label, or `None` when it has no page to sit on.
pub(in crate::config) fn read_label(
    section: &IniSection,
    name: &RecordName,
    sink: &mut StartRecordSink<'_>,
) -> Option<LabelRecord> {
    report_known_keys(section, &LABEL_KEYS, sink);
    let page = match non_empty_value(section, "parent") {
        None => {
            sink.problem(section, StartProblem::MissingKey { key: "parent" });
            return None;
        }
        Some(parent) => match parse_reference(&parent, StartClass::Page) {
            Some(page) => page,
            None => {
                sink.problem(section, StartProblem::BadParent { value: parent });
                return None;
            }
        },
    };
    Some(LabelRecord {
        id: name.id.clone(),
        page,
        order: read_order(section, sink),
        size: read_footprint(section, sink, LABEL_FOOTPRINTS),
        text: non_empty_value(section, "text"),
        align: read_value(section, "align", LabelAlign::parse, "left", sink.diagnostics)
            .map_or(LabelAlign::Left, |(align, _)| align),
        cell: read_cell(section, sink),
        line_number: section.line_number,
    })
}

/// A label's text as an edit or an import writes it: every control
/// character a space, the ends trimmed, at most `LABEL_TEXT_CAP` characters.
/// Empty means the label holds no text.
pub fn normalize_label_text(text: &str) -> String {
    let spaced: String = text
        .chars()
        .map(|character| if character.is_control() { ' ' } else { character })
        .collect();
    spaced.trim().chars().take(LABEL_TEXT_CAP).collect::<String>().trim_end().to_owned()
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{LABEL_TEXT_CAP, LabelAlign, normalize_label_text};

    #[test]
    fn label_text_loses_line_breaks_tabs_and_padding_and_stops_at_the_cap() {
        assert_eq!(normalize_label_text("  Work\r\n\tand\u{0}play  "), "Work   and play");
        assert_eq!(normalize_label_text("\n\n"), "");
        let long = "x".repeat(LABEL_TEXT_CAP + 10);
        assert_eq!(normalize_label_text(&long).chars().count(), LABEL_TEXT_CAP);
        assert_eq!(normalize_label_text("caf\u{E9} \u{1F44D}"), "caf\u{E9} \u{1F44D}");
    }

    #[test]
    fn alignments_read_their_tokens_and_default_to_left() {
        assert_eq!(LabelAlign::parse("Center"), Ok(LabelAlign::Center));
        assert!(LabelAlign::parse("middle").is_err());
        assert_eq!(LabelAlign::default().token(), "left");
    }
}
