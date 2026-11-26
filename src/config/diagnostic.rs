//! The loader's problem reports. The decoder, reader, key table, and resolver
//! push a `Diagnostic` per problem instead of printing, and only the loaders
//! print them, sorted by line and capped per file. The wording lives in
//! `diagnostic_message`.

// -- Crate Imports --
use super::decode::TextEncoding;
use super::diagnostic_message::DiagnosticText;
use super::start::StartProblem;

// ##############
// # Diagnostic #
// ##############

// At most this many line-level problems are printed per file; a file that is
// not a config at all faults on every line, and this many are enough to
// recognise it.
const MAXIMUM_PRINTED_DIAGNOSTICS: usize = 20;

/// One problem on one line of a file.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Diagnostic {
    pub(super) line_number: usize,
    pub(super) kind: DiagnosticKind,
}

impl Diagnostic {
    pub(super) fn new(line_number: usize, kind: DiagnosticKind) -> Diagnostic {
        Diagnostic { line_number, kind }
    }
}

/// Which file a report is worded for. `config.ini` is read only, so what it
/// cannot use is ignored; `settings.ini` is saved by Hexway, which keeps every
/// line it cannot use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum FilePolicy {
    ConfigFile,
    SettingsFile,
}

/// What a faulty line costs: the part of the file that is not used because of
/// it.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Consequence {
    /// A line outside any section: only the line itself.
    Line,
    /// The section the line sits in, named with its header line.
    EnclosingSection { name: String, line_number: usize },
    /// The line is a header: the section it opens.
    OpenedSection,
}

/// Why the renderer refuses a custom accent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccentRefusal {
    TooFaint,
    NoReadableText,
    TooCloseToAlert,
}

/// Every problem the loaders report.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum DiagnosticKind {
    // Reader.
    UndecodableLine {
        encoding: TextEncoding,
        consequence: Consequence,
    },
    UnterminatedSectionHeader,
    TextAfterSectionHeader,
    EmptySectionName,
    DuplicateSection {
        name: String,
        first_line_number: usize,
    },
    MissingAssignment {
        consequence: Consequence,
    },
    MissingKey {
        consequence: Consequence,
    },
    EntryOutsideSection {
        key: String,
    },
    DuplicateKey {
        section: String,
        key: String,
        first_line_number: usize,
    },
    // Mapping.
    UnknownSection {
        name: String,
    },
    /// The `[bar]` section of earlier versions, whose thickness moved.
    RetiredBarSection {
        name: String,
    },
    UnknownKey {
        section: String,
        key: String,
    },
    UnknownToken {
        section: String,
        key: String,
        token: String,
    },
    /// A zone list token that names no module of this build and no reserved
    /// one.
    UnknownModule {
        section: String,
        key: String,
        token: String,
    },
    /// A module a bar's lists name a second time; its first place is used.
    RepeatedModule {
        section: String,
        key: String,
        token: String,
    },
    LauncherWithoutTarget {
        section: String,
    },
    InvalidValue {
        section: String,
        key: String,
        value: String,
        expected: &'static str,
        used: String,
    },
    ValueOutOfRange {
        section: String,
        key: String,
        value: String,
        minimum: String,
        maximum: String,
        used: String,
    },
    /// A record (`[tile.x]`, `[pin.x]`, `[hive.x]` and the like) in
    /// `config.ini`, where it is never read.
    RecordInConfigFile {
        name: String,
    },
    /// A problem with one Start record in `settings.ini`.
    StartRecord {
        record: String,
        problem: StartProblem,
    },
    // Resolver.
    AccentRefused {
        section: String,
        key: String,
        value: String,
        reason: AccentRefusal,
        used: String,
    },
    /// A value of a section that is never echoed (the account's), named by
    /// its key alone.
    UnusablePrivateValue {
        section: String,
        key: String,
        expected: &'static str,
        used: &'static str,
    },
    /// A surface or text seed the renderer draws held in its range.
    SeedClamped {
        section: String,
        key: String,
        value: String,
        used: String,
    },
}

impl DiagnosticKind {
    /// Whether the problem sets a whole section aside: a broken header, or a
    /// broken line inside a section. A repeated section or key, and a line
    /// outside any section, cost only themselves.
    pub(super) fn sets_a_section_aside(&self) -> bool {
        match self {
            DiagnosticKind::UndecodableLine { consequence, .. }
            | DiagnosticKind::MissingAssignment { consequence }
            | DiagnosticKind::MissingKey { consequence } => *consequence != Consequence::Line,
            DiagnosticKind::UnterminatedSectionHeader
            | DiagnosticKind::TextAfterSectionHeader
            | DiagnosticKind::EmptySectionName => true,
            DiagnosticKind::DuplicateSection { .. }
            | DiagnosticKind::EntryOutsideSection { .. }
            | DiagnosticKind::DuplicateKey { .. }
            | DiagnosticKind::UnknownSection { .. }
            | DiagnosticKind::RetiredBarSection { .. }
            | DiagnosticKind::UnknownKey { .. }
            | DiagnosticKind::UnknownToken { .. }
            | DiagnosticKind::UnknownModule { .. }
            | DiagnosticKind::RepeatedModule { .. }
            | DiagnosticKind::LauncherWithoutTarget { .. }
            | DiagnosticKind::InvalidValue { .. }
            | DiagnosticKind::ValueOutOfRange { .. }
            | DiagnosticKind::RecordInConfigFile { .. }
            | DiagnosticKind::StartRecord { .. }
            | DiagnosticKind::AccentRefused { .. }
            | DiagnosticKind::UnusablePrivateValue { .. }
            | DiagnosticKind::SeedClamped { .. } => false,
        }
    }
}

/// Whether one of `diagnostics` set the section `name` aside.
pub(super) fn sets_section_aside(diagnostics: &[Diagnostic], name: &str) -> bool {
    diagnostics.iter().any(|diagnostic| match &diagnostic.kind {
        DiagnosticKind::UndecodableLine { consequence, .. }
        | DiagnosticKind::MissingAssignment { consequence }
        | DiagnosticKind::MissingKey { consequence } => {
            matches!(consequence, Consequence::EnclosingSection { name: set_aside, .. } if set_aside.eq_ignore_ascii_case(name))
        }
        _ => false,
    })
}

/// The lines a loader prints for one file: sorted by line number (stable, so
/// problems on one line keep the order they were found in), capped, prefixed
/// with the file name, and worded for the file.
pub(super) fn report_lines(
    file_name: &str,
    policy: FilePolicy,
    mut diagnostics: Vec<Diagnostic>,
) -> Vec<String> {
    diagnostics.sort_by_key(|diagnostic| diagnostic.line_number);
    let mut lines: Vec<String> = diagnostics
        .iter()
        .take(MAXIMUM_PRINTED_DIAGNOSTICS)
        .map(|diagnostic| format!("hexway: {file_name} {}", DiagnosticText(diagnostic, policy)))
        .collect();
    let hidden_count = diagnostics
        .len()
        .saturating_sub(MAXIMUM_PRINTED_DIAGNOSTICS);
    if hidden_count > 0 {
        let noun = if hidden_count == 1 {
            "problem"
        } else {
            "problems"
        };
        lines.push(format!(
            "hexway: {file_name}: {hidden_count} more {noun} not shown"
        ));
    }
    lines
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Diagnostic, DiagnosticKind, FilePolicy, MAXIMUM_PRINTED_DIAGNOSTICS};

    fn report_lines(file_name: &str, diagnostics: Vec<Diagnostic>) -> Vec<String> {
        super::report_lines(file_name, FilePolicy::ConfigFile, diagnostics)
    }


    #[test]
    fn report_is_sorted_by_line_and_capped() {
        let diagnostics: Vec<Diagnostic> = (1..=MAXIMUM_PRINTED_DIAGNOSTICS + 5)
            .rev()
            .map(|line_number| Diagnostic::new(line_number, DiagnosticKind::EmptySectionName))
            .collect();
        let lines = report_lines("config.ini", diagnostics);
        assert_eq!(lines.len(), MAXIMUM_PRINTED_DIAGNOSTICS + 1);
        assert_eq!(
            lines[0],
            "hexway: config.ini line 1: empty section name; this section is ignored"
        );
        assert_eq!(
            lines[MAXIMUM_PRINTED_DIAGNOSTICS],
            "hexway: config.ini: 5 more problems not shown"
        );
    }

    #[test]
    fn one_hidden_problem_is_singular() {
        let diagnostics: Vec<Diagnostic> = (1..=MAXIMUM_PRINTED_DIAGNOSTICS + 1)
            .map(|line_number| Diagnostic::new(line_number, DiagnosticKind::EmptySectionName))
            .collect();
        let lines = report_lines("config.ini", diagnostics);
        assert_eq!(lines.len(), MAXIMUM_PRINTED_DIAGNOSTICS + 1);
        assert_eq!(
            lines[MAXIMUM_PRINTED_DIAGNOSTICS],
            "hexway: config.ini: 1 more problem not shown"
        );
    }

    #[test]
    fn report_at_the_cap_hides_nothing() {
        let diagnostics: Vec<Diagnostic> = (1..=MAXIMUM_PRINTED_DIAGNOSTICS)
            .map(|line_number| Diagnostic::new(line_number, DiagnosticKind::EmptySectionName))
            .collect();
        let lines = report_lines("config.ini", diagnostics);
        assert_eq!(lines.len(), MAXIMUM_PRINTED_DIAGNOSTICS);
        assert!(lines.iter().all(|line| !line.contains("not shown")));
    }
    #[test]
    fn each_file_is_capped_on_its_own_wording() {
        let lines = super::report_lines(
            "settings.ini",
            FilePolicy::SettingsFile,
            vec![Diagnostic::new(1, DiagnosticKind::EmptySectionName)],
        );
        assert_eq!(
            lines,
            ["hexway: settings.ini line 1: empty section name; this section is not used (kept \
              in the file)"]
        );
    }
}
