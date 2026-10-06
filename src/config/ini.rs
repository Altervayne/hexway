//! A complete INI reader, hand-rolled in std. The reader is whole, not a subset:
//! it strips whole-line `#`/`;` comments, tracks `[section]` headers, splits
//! `key = value` on the first `=`, trims surrounding whitespace, and absorbs a
//! leading byte-order mark and CRLF line endings. Section headers carry raw
//! monitor device names with backslashes (`[\\.\DISPLAY1]`) and are never
//! unescaped. Only a structurally malformed document (an unterminated header, a
//! line that is neither comment, header, nor assignment) is an `Error`, which the
//! loader turns into defaults so a bad file still runs. Broken values are the
//! mapping's concern, not the reader's.

// -- Std Imports --
use std::error::Error as StandardError;
use std::fmt::{self, Display, Formatter};

// ##############
// # Ini reader #
// ##############

/// A parsed INI file: its sections in file order, each holding its entries in
/// file order. Entries before the first header live in a leading nameless
/// section. Deliberately not public: the outside world consumes `AppConfig`, not
/// the raw document.
pub(super) struct IniDocument {
    sections: Vec<IniSection>,
}

impl IniDocument {
    /// The section with a given name, if the file declared one.
    pub(super) fn section(&self, name: &str) -> Option<&IniSection> {
        self.sections
            .iter()
            .find(|section| section.name == name)
    }

    /// Every section, in the order the file declared them.
    pub(super) fn sections(&self) -> &[IniSection] {
        &self.sections
    }
}

/// One `[name]` section and the `key = value` entries under it. The name is the
/// text between the brackets verbatim, so a monitor device name keeps its
/// backslashes.
pub(super) struct IniSection {
    pub(super) name: String,
    entries: Vec<(String, String)>,
}

impl IniSection {
    fn new(name: String) -> IniSection {
        IniSection {
            name,
            entries: Vec::new(),
        }
    }

    /// The value for a key, if present. The last assignment wins: the
    /// conventional resolution when a file repeats a key.
    pub(super) fn value(&self, key: &str) -> Option<&str> {
        self.entries
            .iter()
            .rev()
            .find(|(candidate, _)| candidate == key)
            .map(|(_, value)| value.as_str())
    }
}

/// Read an INI document from text. Fails only on a structurally malformed line;
/// broken *values* are the mapping's concern, not the reader's.
pub(super) fn parse(contents: &str) -> Result<IniDocument, Error> {
    let mut sections: Vec<IniSection> = Vec::new();
    let mut current = IniSection::new(String::new());

    for (line_index, raw_line) in contents.lines().enumerate() {
        // A UTF-8 byte-order mark survives `read_to_string` as a leading U+FEFF on
        // the first line; strip it there so the first real line parses. `lines()`
        // already splits on `\n` and drops a trailing `\r`, so CRLF files need no
        // special handling here.
        let line = if line_index == 0 {
            strip_byte_order_mark(raw_line)
        } else {
            raw_line
        };
        let trimmed = line.trim();
        let line_number = line_index + 1;

        // A blank line or a whole-line comment carries nothing to record. Only a
        // leading `#`/`;` opens a comment: a value may legitimately contain those
        // characters (a path, a label), so an inline occurrence is never one.
        if trimmed.is_empty() || is_comment_line(trimmed) {
            continue;
        }

        // A section header. The text between the brackets is the section name,
        // taken verbatim: monitor device names are the headers and carry
        // backslashes (`\\.\DISPLAY1`), which nothing here unescapes.
        if let Some(after_open_bracket) = trimmed.strip_prefix('[') {
            let Some(name) = after_open_bracket.strip_suffix(']') else {
                return Err(Error::UnterminatedSectionHeader { line_number });
            };
            sections.push(current);
            current = IniSection::new(name.trim().to_owned());
            continue;
        }

        // Otherwise a `key = value` entry, split on the first `=` so the value may
        // itself contain one.
        let Some((key, value)) = trimmed.split_once('=') else {
            return Err(Error::EntryOutsideAssignment { line_number });
        };
        let key = key.trim();
        if key.is_empty() {
            return Err(Error::EntryWithEmptyKey { line_number });
        }
        current
            .entries
            .push((key.to_owned(), value.trim().to_owned()));
    }

    // Close the final (or only) section, the leading nameless one when the file
    // has no headers at all.
    sections.push(current);
    Ok(IniDocument { sections })
}

/// Strip a leading UTF-8 byte-order mark, if present.
fn strip_byte_order_mark(line: &str) -> &str {
    line.strip_prefix('\u{FEFF}').unwrap_or(line)
}

/// Whether a trimmed line is a whole-line comment.
fn is_comment_line(trimmed_line: &str) -> bool {
    trimmed_line.starts_with('#') || trimmed_line.starts_with(';')
}

// #########
// # Error #
// #########
//
// The reader's error enum, for structural faults only. It stays internal to
// `config`: it is deliberately NOT composed into `crate::Error`, so a future
// `load(path)?` cannot compile and a bad config can never abort startup; the
// loader must handle it into defaults by hand.

#[derive(Debug)]
pub(super) enum Error {
    UnterminatedSectionHeader { line_number: usize },
    EntryOutsideAssignment { line_number: usize },
    EntryWithEmptyKey { line_number: usize },
}

impl Display for Error {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Error::UnterminatedSectionHeader { line_number } => write!(
                formatter,
                "line {line_number}: section header is missing its closing ']'"
            ),
            Error::EntryOutsideAssignment { line_number } => write!(
                formatter,
                "line {line_number}: expected a 'key = value' entry, a section header, or a comment"
            ),
            Error::EntryWithEmptyKey { line_number } => {
                write!(formatter, "line {line_number}: assignment has no key before '='")
            }
        }
    }
}

impl StandardError for Error {}
