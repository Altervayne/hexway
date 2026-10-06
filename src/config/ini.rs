//! The INI reader, hand-rolled in std. It takes the decoded lines, classified one
//! at a time by `line_kind`, and assembles them into sections in file order. A
//! section is the unit of failure: a structural fault drops its whole section,
//! header and body, and nothing else, so a file with a dropped section reads
//! exactly as if that section were deleted. A fault never stops the scan, so one
//! read reports every problem. Duplicates resolve here, once: the first section
//! or key wins, compared ASCII case-insensitively, and every later copy is
//! reported. Section headers carry raw monitor device names with backslashes
//! (`[\\.\DISPLAY1]`) and are never unescaped. Values are the mapping's concern.

// -- Crate Imports --
use super::decode::{DecodedLine, DecodedText, TextEncoding};
use super::diagnostic::{Consequence, Diagnostic, DiagnosticKind};
use super::line_kind::{EntryFault, HeaderFault, LineKind, classify_line};
use super::record_span::{RecordHealth, RecordSpan};

// ############
// # Document #
// ############

/// The intact sections of a file, in file order. Deliberately not public: the
/// outside world consumes `ConfigFile` and the settings store, not the raw
/// document.
pub(super) struct IniDocument {
    sections: Vec<IniSection>,
    spans: Vec<RecordSpan>,
}

impl IniDocument {
    /// The section with a given name, ignoring ASCII case.
    pub(super) fn section(&self, name: &str) -> Option<&IniSection> {
        self.sections
            .iter()
            .find(|section| section.name.eq_ignore_ascii_case(name))
    }

    /// Every section, in the order the file declared them.
    pub(super) fn sections(&self) -> &[IniSection] {
        &self.sections
    }

    /// Where every header that parsed sits, intact or not, in file order.
    pub(super) fn spans(&self) -> &[RecordSpan] {
        &self.spans
    }
}

/// One `[name]` section and its entries. The name is the trimmed text between
/// the brackets in the person's own spelling, so a monitor device name keeps its
/// backslashes and a launcher label keeps its case.
pub(super) struct IniSection {
    pub(super) name: String,
    pub(super) line_number: usize,
    entries: Vec<IniEntry>,
}

impl IniSection {
    fn new(name: String, line_number: usize) -> IniSection {
        IniSection {
            name,
            line_number,
            entries: Vec::new(),
        }
    }

    /// The entry for a key, ignoring ASCII case. A repeated key never enters the
    /// section, so there is at most one match.
    pub(super) fn entry(&self, key: &str) -> Option<&IniEntry> {
        self.entries
            .iter()
            .find(|entry| entry.key.eq_ignore_ascii_case(key))
    }

    /// Every entry, in file order.
    pub(super) fn entries(&self) -> &[IniEntry] {
        &self.entries
    }
}

/// One `key = value` line, both trimmed, with its line number so the mapping can
/// cite a bad value.
pub(super) struct IniEntry {
    pub(super) key: String,
    pub(super) value: String,
    pub(super) line_number: usize,
}

// ############
// # Assembly #
// ############

/// The section currently being read.
enum OpenRecord {
    /// Before the first header: each line stands alone.
    NoRecord,
    Intact(IniSection),
    /// A section that will not be kept, whose further bad lines are still
    /// reported so one read lists them all.
    Faulted(IniSection),
    /// A section dropped for its header. Its body is not the person's content
    /// for any real section, so it is skipped without a report.
    Ignored,
}

/// Read a decoded file into its intact sections, pushing a diagnostic for every
/// faulty line.
pub(super) fn parse(text: &DecodedText, diagnostics: &mut Vec<Diagnostic>) -> IniDocument {
    let mut sections: Vec<IniSection> = Vec::new();
    // Every header that parsed claims its name, even when its section is later
    // dropped, so fixing an earlier copy never silently switches which one is
    // live.
    let mut claimed_names: Vec<(String, usize)> = Vec::new();
    let mut open_record = OpenRecord::NoRecord;
    let mut spans: Vec<RecordSpan> = Vec::new();
    let mut open_span: Option<usize> = None;

    for (line_index, line) in text.lines.iter().enumerate() {
        let line_number = line_index + 1;
        match classify_line(&line.text) {
            LineKind::Blank | LineKind::Comment => {}
            LineKind::Header(header) => {
                if let OpenRecord::Intact(section) = open_record {
                    sections.push(section);
                }
                let parsed_name = match &header {
                    Ok(name) if !line.is_damaged_within(name) => Some((*name).to_owned()),
                    _ => None,
                };
                open_record = open_header(
                    header,
                    line,
                    line_number,
                    text.encoding,
                    &mut claimed_names,
                    diagnostics,
                );
                open_span = parsed_name.map(|name| {
                    let health = match open_record {
                        OpenRecord::Intact(_) => RecordHealth::Intact,
                        _ => RecordHealth::Duplicate,
                    };
                    spans.push(RecordSpan {
                        name,
                        header_line: line_number,
                        last_entry_line: None,
                        health,
                    });
                    spans.len() - 1
                });
            }
            LineKind::Entry(entry) => {
                open_record = add_entry(
                    open_record,
                    entry,
                    line,
                    line_number,
                    text.encoding,
                    diagnostics,
                );
                if let Some(span) = open_span.and_then(|index| spans.get_mut(index)) {
                    span.last_entry_line = Some(line_number);
                    if matches!(open_record, OpenRecord::Faulted(_)) {
                        span.health = RecordHealth::Faulted;
                    }
                }
            }
        }
    }

    if let OpenRecord::Intact(section) = open_record {
        sections.push(section);
    }
    IniDocument { sections, spans }
}

/// Open the record a header line starts, or an ignored one when the header is
/// faulty, undecodable, or a repeated name.
fn open_header(
    header: Result<&str, HeaderFault>,
    line: &DecodedLine,
    line_number: usize,
    encoding: TextEncoding,
    claimed_names: &mut Vec<(String, usize)>,
    diagnostics: &mut Vec<Diagnostic>,
) -> OpenRecord {
    // Only damage inside the name costs the section: the structure is ASCII and
    // survives replacement, and a trailing comment carries no data.
    let kind = match header {
        Err(HeaderFault::Unterminated) => DiagnosticKind::UnterminatedSectionHeader,
        Err(HeaderFault::TextAfter) => DiagnosticKind::TextAfterSectionHeader,
        Err(HeaderFault::EmptyName) => DiagnosticKind::EmptySectionName,
        Ok(name) if line.is_damaged_within(name) => DiagnosticKind::UndecodableLine {
            encoding,
            consequence: Consequence::OpenedSection,
        },
        Ok(name) => match claimed_names
            .iter()
            .find(|(claimed, _)| claimed.eq_ignore_ascii_case(name))
        {
            Some((_, first_line_number)) => DiagnosticKind::DuplicateSection {
                name: name.to_owned(),
                first_line_number: *first_line_number,
            },
            None => {
                claimed_names.push((name.to_owned(), line_number));
                return OpenRecord::Intact(IniSection::new(name.to_owned(), line_number));
            }
        },
    };
    diagnostics.push(Diagnostic::new(line_number, kind));
    OpenRecord::Ignored
}

/// Add an entry line to the open record, faulting the record when the line is
/// broken.
fn add_entry(
    open_record: OpenRecord,
    entry: Result<(&str, &str), EntryFault>,
    line: &DecodedLine,
    line_number: usize,
    encoding: TextEncoding,
    diagnostics: &mut Vec<Diagnostic>,
) -> OpenRecord {
    let (mut section, is_faulted) = match open_record {
        OpenRecord::Ignored => return OpenRecord::Ignored,
        OpenRecord::NoRecord => {
            let kind = match (line.is_valid(), entry) {
                (false, _) => DiagnosticKind::UndecodableLine {
                    encoding,
                    consequence: Consequence::Line,
                },
                (true, Err(fault)) => entry_fault_kind(fault, Consequence::Line),
                (true, Ok((key, _))) => DiagnosticKind::EntryOutsideSection {
                    key: key.to_owned(),
                },
            };
            diagnostics.push(Diagnostic::new(line_number, kind));
            return OpenRecord::NoRecord;
        }
        OpenRecord::Intact(section) => (section, false),
        OpenRecord::Faulted(section) => (section, true),
    };

    let consequence = Consequence::EnclosingSection {
        name: section.name.clone(),
        line_number: section.line_number,
    };
    let fault_kind = match (line.is_valid(), entry) {
        (false, _) => Some(DiagnosticKind::UndecodableLine {
            encoding,
            consequence,
        }),
        (true, Err(fault)) => Some(entry_fault_kind(fault, consequence)),
        (true, Ok((key, value))) => {
            match section.entry(key) {
                Some(first) => diagnostics.push(Diagnostic::new(
                    line_number,
                    DiagnosticKind::DuplicateKey {
                        section: section.name.clone(),
                        key: key.to_owned(),
                        first_line_number: first.line_number,
                    },
                )),
                None => section.entries.push(IniEntry {
                    key: key.to_owned(),
                    value: value.to_owned(),
                    line_number,
                }),
            }
            None
        }
    };

    match fault_kind {
        Some(kind) => {
            diagnostics.push(Diagnostic::new(line_number, kind));
            OpenRecord::Faulted(section)
        }
        None if is_faulted => OpenRecord::Faulted(section),
        None => OpenRecord::Intact(section),
    }
}

/// The diagnostic for a broken entry line.
fn entry_fault_kind(fault: EntryFault, consequence: Consequence) -> DiagnosticKind {
    match fault {
        EntryFault::MissingAssignment => DiagnosticKind::MissingAssignment { consequence },
        EntryFault::MissingKey => DiagnosticKind::MissingKey { consequence },
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::super::decode::decode;
    use super::super::diagnostic::{Consequence, Diagnostic, DiagnosticKind};
    use super::super::record_span::{RecordHealth, RecordSpan};
    use super::{IniDocument, parse};

    // Decode bytes and read them, returning the document and the diagnostics in
    // line order.
    fn read(bytes: &[u8]) -> (IniDocument, Vec<Diagnostic>) {
        let text = decode(bytes).expect("the fixture decodes");
        let mut diagnostics = Vec::new();
        let document = parse(&text, &mut diagnostics);
        diagnostics.sort_by_key(|diagnostic| diagnostic.line_number);
        (document, diagnostics)
    }

    fn section_names(document: &IniDocument) -> Vec<&str> {
        document
            .sections()
            .iter()
            .map(|section| section.name.as_str())
            .collect()
    }

    #[test]
    fn every_parsed_header_has_a_span_with_its_last_entry_and_health() {
        let (document, _) = read(
            b"stray = 1\n[look]\nform = docked\n; note\n\n[colors]\nbroken\n[Look]\nform = x\n\
              [bad\n[hexway]\n",
        );
        let span = |name: &str, header_line, last_entry_line, health| RecordSpan {
            name: name.to_owned(),
            header_line,
            last_entry_line,
            health,
        };
        assert_eq!(
            document.spans(),
            [
                span("look", 2, Some(3), RecordHealth::Intact),
                span("colors", 6, Some(7), RecordHealth::Faulted),
                span("Look", 8, Some(9), RecordHealth::Duplicate),
                span("hexway", 11, None, RecordHealth::Intact),
            ]
        );
    }

    fn section_ignored(name: &str, line_number: usize) -> Consequence {
        Consequence::EnclosingSection {
            name: name.to_owned(),
            line_number,
        }
    }

    #[test]
    fn bad_line_drops_only_its_section() {
        let (document, diagnostics) = read(
            b"[bar]\nthickness_logical_pixels = 60\n[monitoring]\nsample_interval 500\n\
              [launcher.A]\ntarget = a.exe\n",
        );
        assert_eq!(section_names(&document), vec!["bar", "launcher.A"]);
        assert_eq!(
            diagnostics,
            vec![Diagnostic::new(
                4,
                DiagnosticKind::MissingAssignment {
                    consequence: section_ignored("monitoring", 3),
                },
            )]
        );
    }

    #[test]
    fn unterminated_header_does_not_merge_into_previous_section() {
        let (document, diagnostics) = read(
            b"[bar]\nthickness_logical_pixels = 60\n[monitoring\nsample_interval = 500\n\
              [launcher.A]\ntarget = a.exe\n",
        );
        assert_eq!(section_names(&document), vec!["bar", "launcher.A"]);
        let bar = document.section("bar").unwrap();
        let keys: Vec<&str> = bar
            .entries()
            .iter()
            .map(|entry| entry.key.as_str())
            .collect();
        assert_eq!(keys, vec!["thickness_logical_pixels"]);
        assert_eq!(
            diagnostics,
            vec![Diagnostic::new(
                3,
                DiagnosticKind::UnterminatedSectionHeader
            )]
        );
    }

    #[test]
    fn text_after_header_is_reported_distinctly() {
        let (document, diagnostics) = read(b"[bar] main bar\nthickness_logical_pixels = 60\n");
        assert!(document.sections().is_empty());
        assert_eq!(
            diagnostics,
            vec![Diagnostic::new(1, DiagnosticKind::TextAfterSectionHeader)]
        );
    }

    #[test]
    fn comment_after_header_is_accepted() {
        for header in ["[bar] ; main bar", "[bar] # main bar", "[bar];main bar"] {
            let contents = format!("{header}\nthickness_logical_pixels = 60\n");
            let (document, diagnostics) = read(contents.as_bytes());
            assert_eq!(section_names(&document), vec!["bar"], "{header}");
            assert!(diagnostics.is_empty(), "{header}");
        }
    }

    #[test]
    fn empty_section_name_is_reported() {
        let (document, diagnostics) = read(b"[ ]\nkey = value\n");
        assert!(document.sections().is_empty());
        assert_eq!(
            diagnostics,
            vec![Diagnostic::new(1, DiagnosticKind::EmptySectionName)]
        );
    }

    #[test]
    fn entry_before_first_header_is_reported() {
        let (document, diagnostics) = read(b"thickness_logical_pixels = 60\n[bar]\n");
        assert_eq!(section_names(&document), vec!["bar"]);
        assert!(document.section("bar").unwrap().entries().is_empty());
        assert_eq!(
            diagnostics,
            vec![Diagnostic::new(
                1,
                DiagnosticKind::EntryOutsideSection {
                    key: "thickness_logical_pixels".to_owned(),
                },
            )]
        );
    }

    #[test]
    fn every_bad_line_in_a_faulted_section_is_reported() {
        let (document, diagnostics) = read(b"[bar]\nfoo\nbaz\n");
        assert!(document.sections().is_empty());
        let fault = DiagnosticKind::MissingAssignment {
            consequence: section_ignored("bar", 1),
        };
        assert_eq!(
            diagnostics,
            vec![Diagnostic::new(2, fault.clone()), Diagnostic::new(3, fault)]
        );
    }

    #[test]
    fn body_of_an_ignored_header_is_not_reported() {
        let (_, diagnostics) = read(b"[bar\nfoo\nbaz\n");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].line_number, 1);
    }

    #[test]
    fn invalid_bytes_in_a_comment_are_harmless() {
        let (document, diagnostics) = read(b"# caf\xE9\n[bar]\nthickness_logical_pixels = 60\n");
        assert_eq!(section_names(&document), vec!["bar"]);
        assert!(diagnostics.is_empty());
    }

    #[test]
    fn invalid_header_line_drops_its_section() {
        let (document, diagnostics) =
            read(b"[launcher.Caf\xE9]\ntarget = a.exe\n[bar]\nthickness_logical_pixels = 60\n");
        assert_eq!(section_names(&document), vec!["bar"]);
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].line_number, 1);
        assert!(matches!(
            diagnostics[0].kind,
            DiagnosticKind::UndecodableLine {
                consequence: Consequence::OpenedSection,
                ..
            }
        ));
    }

    #[test]
    fn invalid_entry_line_drops_its_section() {
        let (document, diagnostics) = read(b"[launcher.A]\nlabel = Caf\xE9\ntarget = a.exe\n");
        assert!(document.sections().is_empty());
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].line_number, 2);
        assert!(matches!(
            &diagnostics[0].kind,
            DiagnosticKind::UndecodableLine { consequence, .. }
                if *consequence == section_ignored("launcher.A", 1)
        ));
    }

    #[test]
    fn values_keep_hash_semicolon_and_equals() {
        let (document, _) = read(b"[launcher.A]\ntarget = C:\\a;b#c=d.exe\n");
        let target = document
            .section("launcher.A")
            .unwrap()
            .entry("target")
            .unwrap();
        assert_eq!(target.value, "C:\\a;b#c=d.exe");
    }

    #[test]
    fn unterminated_section_header_is_reported_and_dropped() {
        let (document, diagnostics) = read(b"[bar\n");
        assert!(document.sections().is_empty());
        assert_eq!(
            diagnostics,
            vec![Diagnostic::new(
                1,
                DiagnosticKind::UnterminatedSectionHeader
            )]
        );
    }

    #[test]
    fn line_without_assignment_is_reported_and_dropped() {
        let (document, diagnostics) = read(b"not an entry\n");
        assert!(document.sections().is_empty());
        assert_eq!(
            diagnostics,
            vec![Diagnostic::new(
                1,
                DiagnosticKind::MissingAssignment {
                    consequence: Consequence::Line,
                },
            )]
        );
    }

    #[test]
    fn assignment_without_key_is_reported_and_dropped() {
        let (document, diagnostics) = read(b"= orphan value\n");
        assert!(document.sections().is_empty());
        assert_eq!(
            diagnostics,
            vec![Diagnostic::new(
                1,
                DiagnosticKind::MissingKey {
                    consequence: Consequence::Line,
                },
            )]
        );
    }

    #[test]
    fn invalid_bytes_in_a_header_comment_are_harmless() {
        let (document, diagnostics) = read(b"[bar] ; caf\xE9\nthickness_logical_pixels = 72\n");
        assert_eq!(section_names(&document), vec!["bar"]);
        assert!(diagnostics.is_empty());
    }

    #[test]
    fn invalid_bytes_in_a_header_name_drop_it_despite_a_comment() {
        let (document, diagnostics) = read(b"[launcher.Caf\xE9] ; note\ntarget = a.exe\n");
        assert!(document.sections().is_empty());
        assert_eq!(diagnostics.len(), 1);
        assert!(matches!(
            diagnostics[0].kind,
            DiagnosticKind::UndecodableLine {
                consequence: Consequence::OpenedSection,
                ..
            }
        ));
    }
}
