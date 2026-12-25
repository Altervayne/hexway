//! Labels: text on a page that takes cells, as a heading over a row of
//! tiles, or a divider when it holds no text. A label sits on a page or in a
//! tab, never in a group; it names its cell as a page's tiles do, and its size within
//! the label's bounds. Its text is kept as written when read (never cut); an
//! edit or an import writes it through one normalization, so a pasted line
//! break can never become a line of the file.

// -- Crate Imports --
use super::StartRecordSink;
use super::footprint::{Footprint, LABEL_FOOTPRINTS, read_footprint};
use super::grid::Anchor;
use super::item_parent::{TileParent, read_parent};
use super::layout_records::{read_cell, read_order, report_known_keys};
use super::names::{RecordName, StartClass};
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

/// A label as written. Its parent is a page or a tab.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::config) struct LabelRecord {
    pub(in crate::config) id: String,
    pub(in crate::config) parent: TileParent,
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

/// A label, or `None` when it has no page or tab to sit on.
pub(in crate::config) fn read_label(
    section: &IniSection,
    name: &RecordName,
    sink: &mut StartRecordSink<'_>,
) -> Option<LabelRecord> {
    report_known_keys(section, &LABEL_KEYS, sink);
    let parent = read_parent(section, sink, StartClass::Label)?;
    Some(LabelRecord {
        id: name.id.clone(),
        parent,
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
/// character and direction mark a space, the ends trimmed, at most `LABEL_TEXT_CAP` characters.
/// Empty means the label holds no text.
pub fn normalize_label_text(text: &str) -> String {
    let spaced: String = text
        .chars()
        .map(|character| if character.is_control() || turns_direction(character) { ' ' } else { character })
        .collect();
    spaced.trim().chars().take(LABEL_TEXT_CAP).collect::<String>().trim_end().to_owned()
}

/// Whether `character` changes the direction the text after it is shown in,
/// which can make a name or a path read as another. No language needs one to
/// display.
fn turns_direction(character: char) -> bool {
    matches!(character, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

/// `text` with every character that turns its direction a space.
pub(in crate::config) fn without_direction_marks(text: &str) -> String {
    text.replace(turns_direction, " ").trim().to_owned()
}

/// `text` with every character that turns its direction spelled out, for a
/// place that shows what runs: such as `[U+202E]`.
pub fn direction_marks_shown(text: &str) -> String {
    let mut shown = String::with_capacity(text.len());
    for character in text.chars() {
        if turns_direction(character) {
            shown.push_str(&format!("[U+{:04X}]", u32::from(character)));
        } else {
            shown.push(character);
        }
    }
    shown
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{LABEL_TEXT_CAP, LabelAlign, direction_marks_shown, normalize_label_text, without_direction_marks};

    #[test]
    fn a_direction_mark_never_stays_in_a_name_and_is_spelled_out_where_what_runs_is_shown() {
        for mark in ['\u{202a}', '\u{202b}', '\u{202c}', '\u{202d}', '\u{202e}', '\u{2066}', '\u{2067}', '\u{2068}', '\u{2069}'] {
            let text = format!("a{mark}b");
            assert_eq!((normalize_label_text(&text), without_direction_marks(&text)), ("a b".to_owned(), "a b".to_owned()));
            assert_eq!(direction_marks_shown(&text), format!("a[U+{:04X}]b", u32::from(mark)));
        }
        // Hebrew and Arabic need none.
        let plain = "\u{5e9}\u{5dc}\u{5d5}\u{5dd} \u{633}\u{644}\u{627}\u{645}";
        assert_eq!((normalize_label_text(plain), direction_marks_shown(plain)), (plain.to_owned(), plain.to_owned()));
    }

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
