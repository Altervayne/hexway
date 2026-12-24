//! What can be wrong with a Start record, worded for `settings.ini`: Hexway
//! saves that file and never throws a line away, so whatever it cannot use is
//! kept in the file. A value problem uses the shared wording instead; these
//! are the problems of a whole record, and the sink they go to while a file
//! is read.

// -- Std Imports --
use std::fmt::{self, Display, Formatter};

// -- Crate Imports --
use crate::config::diagnostic::{Diagnostic, DiagnosticKind};
use crate::config::ini::{IniEntry, IniSection};

/// A record-level problem. The record's name comes with it in the diagnostic.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StartProblem {
    /// The class is a Start class but the rest is not a usable name.
    BadName,
    /// A required key is missing or blank.
    MissingKey { key: &'static str },
    /// The tile shows in its slot as unavailable for want of a target.
    MissingTarget,
    /// `parent` names no page, tab or folder the record can sit in.
    BadParent { value: String },
    /// A folder names a folder: folders sit on pages and in tabs only.
    FolderInFolder { parent: String },
    /// A tab panel names a tab, a tab panel or a folder: panels sit on
    /// pages only.
    PanelInPanel { parent: String },
    /// A target with no kind Hexway knows; `drive` when it starts like a path.
    UnknownTarget { value: String, drive: bool },
    /// A record that runs something sets a key twice.
    RepeatedKey { key: String },
    /// A command or step value Hexway will not guess around.
    BadExecutableValue { key: String },
    /// A routine is not used because of one of its steps.
    RoutineStepUnusable { step: String },
    /// A ring item on a slot an earlier one of its ring holds.
    SlotTaken,
    /// A key that does nothing on a ring item of its kind.
    RingKeyIgnored { key: &'static str },
    /// A ring item whose target ends the session.
    RingEndsSession { value: String },
    /// A ring item whose target is of no kind Hexway knows.
    RingUnknownTarget { value: String },
    /// A step whose routine does not exist.
    OrphanStep { routine: String },
    /// Records whose page or folder is missing or not used.
    OrphansOf { count: usize },
    /// A label on a `config.ini` launcher's tile, whose label `config.ini` owns.
    LauncherLabelIgnored,
    /// A pin whose target is not an `app:` or `path:` target.
    PinTarget { value: String },
    /// A pin of a target an earlier pin already holds.
    DuplicatePin,
    /// A step key that does nothing on this step: placement keys with
    /// `wait = none`, or window keys on a step that opens no window.
    StepKeyIgnored { key: String, why: &'static str },
    /// A reference to a record the file does not hold.
    Dangling { key: &'static str, value: String },
    /// A hive member with no clause that names its app.
    MemberWithoutApp,
    /// An arrangement for the same screens as an earlier one of its hive.
    SameScreensAsEarlier,
    /// A bar on a screen an earlier bar already sits on.
    SecondBarOnScreen,
    /// A bar naming itself main after an earlier bar did.
    SecondMain,
    /// `col` without `row`, or `row` without `col`.
    HalfCell,
    /// A cell that leaves the grid, or one an earlier tile on the page holds.
    CellMoved { taken: bool },
    /// No room on its page: it shows on this later page, counted from 1.
    NoRoom { page: usize },
    /// An app icon for an app an earlier one is already for.
    SecondAppIcon,
    /// An app icon whose target is no `app:` or `path:` target.
    AppIconWithoutApp,
    /// An app icon with no icon Hexway can show.
    AppIconWithoutIcon,
    /// An exclusion for a program an earlier one names.
    DuplicateExclusion,
    /// The first exclusion past the cap; it and the rest are unused.
    ExclusionsOverCap,
    /// A tray icon record for an icon an earlier record is for.
    SecondTrayIcon,
    /// The first tray icon record past the cap; it and the rest are unused.
    TrayIconsOverCap,
    /// A tray icon record naming both a GUID and an id: the GUID names it.
    TrayIdBesideGuid,
    /// A tray icon record with no place: the icon takes its default place.
    NoTrayPlace,
}

/// Where record problems go while a file is read.
pub(in crate::config) struct StartRecordSink<'a> {
    pub(in crate::config) diagnostics: &'a mut Vec<Diagnostic>,
}

impl StartRecordSink<'_> {
    /// A problem with the record `section` opens.
    pub(in crate::config) fn problem(&mut self, section: &IniSection, problem: StartProblem) {
        self.problem_at(section.line_number, &section.name, problem);
    }

    pub(in crate::config) fn problem_at(&mut self, line_number: usize, record: &str, problem: StartProblem) {
        self.diagnostics.push(Diagnostic::new(
            line_number,
            DiagnosticKind::StartRecord {
                record: record.to_owned(),
                problem,
            },
        ));
    }

    /// A key the record's class does not know.
    pub(in crate::config) fn unknown_key(&mut self, section: &IniSection, entry: &IniEntry) {
        self.diagnostics.push(Diagnostic::new(
            entry.line_number,
            DiagnosticKind::UnknownKey {
                section: section.name.clone(),
                key: entry.key.clone(),
            },
        ));
    }
}

impl Display for StartProblem {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        const KEPT: &str = "not used (kept in the file)";
        match self {
            StartProblem::BadName => write!(
                formatter,
                "is not a usable name (an id is letters, digits, - and _); {KEPT}"
            ),
            StartProblem::MissingKey { key } => write!(formatter, "has no {key}; {KEPT}"),
            StartProblem::MissingTarget => {
                formatter.write_str("has no target; the tile shows as unavailable")
            }
            StartProblem::BadParent { value } => write!(
                formatter,
                "parent '{value}' is not a place this record can sit; {KEPT}"
            ),
            StartProblem::FolderInFolder { parent } => write!(
                formatter,
                "is inside {parent}; folders sit on pages and in tabs only; {KEPT}"
            ),
            StartProblem::PanelInPanel { parent } => write!(
                formatter,
                "is inside {parent}; tab panels sit on pages only; {KEPT}"
            ),
            StartProblem::UnknownTarget { value, drive: true } => write!(
                formatter,
                "target '{value}' has no kind; write path:{value}"
            ),
            StartProblem::UnknownTarget {
                value,
                drive: false,
            } => write!(
                formatter,
                "target '{value}' is not a kind of target Hexway knows; the tile shows as \
                 unavailable"
            ),
            StartProblem::RepeatedKey { key } => write!(formatter, "sets {key} twice; {KEPT}"),
            StartProblem::BadExecutableValue { key } => write!(
                formatter,
                "{key} cannot be read, and Hexway never guesses what to run; {KEPT}"
            ),
            StartProblem::RoutineStepUnusable { step } => write!(
                formatter,
                "is not used: its step {step} cannot be read (kept in the file)"
            ),
            StartProblem::SlotTaken => {
                write!(formatter, "is on a slot an earlier item holds; {KEPT}")
            }
            StartProblem::RingKeyIgnored { key: "name" } => formatter
                .write_str("name is ignored: only an item with no target opens a second ring (kept in the file)"),
            StartProblem::RingKeyIgnored { key } => {
                write!(formatter, "{key} is ignored: a second ring shows its name (kept in the file)")
            }
            StartProblem::RingEndsSession { value } => write!(
                formatter,
                "target '{value}' ends the session, which the quick ring never does; {KEPT}"
            ),
            StartProblem::RingUnknownTarget { value } => write!(
                formatter,
                "target '{value}' is not a kind of target Hexway knows; the item shows as unavailable"
            ),
            StartProblem::OrphanStep { routine } => write!(
                formatter,
                "belongs to {routine}, which does not exist; {KEPT}"
            ),
            StartProblem::OrphansOf { count } => {
                let (noun, verb) = if *count == 1 {
                    ("record", "is")
                } else {
                    ("records", "are")
                };
                write!(
                    formatter,
                    "is missing or cannot be read, so the {count} {noun} inside it {verb} not \
                     shown (kept in the file)"
                )
            }
            StartProblem::LauncherLabelIgnored => formatter.write_str(
                "label is not used: a config.ini launcher's tile takes its label from config.ini",
            ),
            StartProblem::PinTarget { value } => write!(
                formatter,
                "target '{value}' is not an app: or path: target, the only kinds a bar pin \
                 holds; {KEPT}"
            ),
            StartProblem::DuplicatePin => write!(
                formatter,
                "pins a target an earlier pin already holds; not shown (kept in the file)"
            ),
            StartProblem::StepKeyIgnored { key, why } => {
                write!(formatter, "{key} is ignored: {why} (kept in the file)")
            }
            StartProblem::Dangling { key, value } => write!(
                formatter,
                "{key} '{value}' names nothing in the file; it is ignored (kept in the file)"
            ),
            StartProblem::MemberWithoutApp => write!(
                formatter,
                "names no app (match_aumid, match_process, match_process_path or \
                 match_explorer_folder); {KEPT}"
            ),
            StartProblem::SameScreensAsEarlier => write!(
                formatter,
                "arranges the same screens as an earlier arrangement of its hive; {KEPT}"
            ),
            StartProblem::SecondBarOnScreen => write!(
                formatter,
                "sits on a screen an earlier bar already sits on; one bar per screen; {KEPT}"
            ),
            StartProblem::SecondMain => write!(
                formatter,
                "names itself main after an earlier bar does; the earlier one is the main bar"
            ),
            StartProblem::HalfCell => formatter.write_str(
                "names a col or a row but not both; it takes a free place (kept in the file)",
            ),
            StartProblem::CellMoved { taken: true } => formatter.write_str(
                "names a cell an earlier tile on its page holds; it shows at the nearest free \
                 place on its page (kept in the file)",
            ),
            StartProblem::CellMoved { taken: false } => formatter.write_str(
                "names a cell off the 12 x 8 grid; it shows at the nearest free place on its \
                 page (kept in the file)",
            ),
            StartProblem::NoRoom { page } => write!(
                formatter,
                "has no room on its page; it shows on page {page} until Start is next edited \
                 (kept in the file)"
            ),
            StartProblem::SecondAppIcon => {
                write!(formatter, "is for an app an earlier app icon is for; {KEPT}")
            }
            StartProblem::AppIconWithoutApp => {
                write!(formatter, "has no app: or path: target; {KEPT}")
            }
            StartProblem::AppIconWithoutIcon => {
                write!(formatter, "has no icon Hexway can show; {KEPT}")
            }
            StartProblem::DuplicateExclusion => {
                write!(formatter, "names a program an earlier exclusion names; {KEPT}")
            }
            StartProblem::ExclusionsOverCap => write!(
                formatter,
                "and every exclusion after it are past the 200 Hexboard uses; not used (kept in the file)"
            ),
            StartProblem::SecondTrayIcon => {
                write!(formatter, "is for a tray icon an earlier record is for; {KEPT}")
            }
            StartProblem::TrayIconsOverCap => write!(
                formatter,
                "and every tray icon record after it are past the 256 Hexway uses; not used (kept in the file)"
            ),
            StartProblem::TrayIdBesideGuid => {
                formatter.write_str("uid is ignored beside guid, which names the icon (kept in the file)")
            }
            StartProblem::NoTrayPlace => {
                formatter.write_str("has no place; the icon takes its default place (kept in the file)")
            }
        }
    }
}
