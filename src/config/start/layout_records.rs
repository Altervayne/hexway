//! Pages, folders and tiles as `settings.ini` writes them, read one record at
//! a time. Structure comes from `parent` and `order`; grid positions are never
//! stored. A record that cannot be placed is not used; a tile whose target
//! cannot be read keeps its slot and shows as unavailable, so a newer build's
//! tile kinds never shift anyone else's tiles.

// -- Crate Imports --
use super::StartRecordSink;
use super::appearance::TileAppearance;
use super::icon::{ICON_KEYS, check_icon_keys};
use super::names::{RecordName, StartClass, parse_reference};
use super::problem::StartProblem;
use super::size::TileSize;
use super::target::{TargetFault, TileTarget};
use crate::config::ini::IniSection;
use crate::config::trust::canonical_text;
use crate::config::values::{non_empty_value, read_value, report_unknown_keys};

// ###########
// # Records #
// ###########

/// A page as written.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::config) struct PageRecord {
    pub(in crate::config) id: String,
    pub(in crate::config) order: Option<u32>,
    pub(in crate::config) name: Option<String>,
}

/// A folder as written. Its parent is always a page.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::config) struct FolderRecord {
    pub(in crate::config) id: String,
    pub(in crate::config) page: String,
    pub(in crate::config) order: Option<u32>,
    pub(in crate::config) size: TileSize,
    pub(in crate::config) name: Option<String>,
    pub(in crate::config) line_number: usize,
}

/// Where a tile sits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::config) enum TileParent {
    Page(String),
    Folder(String),
}

/// A tile as written. `target` is `None` when it is missing or unreadable.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::config) struct TileRecord {
    pub(in crate::config) id: String,
    pub(in crate::config) parent: TileParent,
    pub(in crate::config) order: Option<u32>,
    pub(in crate::config) size: TileSize,
    pub(in crate::config) target: Option<TileTarget>,
    pub(in crate::config) label: Option<String>,
    /// The program an app tile's shortcut pointed at when it was pinned.
    pub(in crate::config) target_path: Option<String>,
    /// Its canonical text, which the fingerprint of what it runs builds on.
    pub(in crate::config) canonical: String,
    pub(in crate::config) appearance: TileAppearance,
    pub(in crate::config) line_number: usize,
}

// ###########
// # Readers #
// ###########

const PAGE_KEYS: [&str; 2] = ["order", "name"];
const FOLDER_KEYS: [&str; 4] = ["parent", "order", "size", "name"];
const TILE_KEYS: [&str; 8] = [
    "parent",
    "order",
    "size",
    "target",
    "target_path",
    "label",
    "migrated_from",
    "origin",
];

pub(in crate::config) fn read_page(
    section: &IniSection,
    name: &RecordName,
    sink: &mut StartRecordSink<'_>,
) -> PageRecord {
    report_unknown_keys(section, &PAGE_KEYS, sink.diagnostics);
    PageRecord {
        id: name.id.clone(),
        order: read_order(section, sink),
        name: non_empty_value(section, "name"),
    }
}

/// A folder, or `None` when it has no usable page to sit on.
pub(in crate::config) fn read_folder(
    section: &IniSection,
    name: &RecordName,
    sink: &mut StartRecordSink<'_>,
) -> Option<FolderRecord> {
    report_known_keys(section, &FOLDER_KEYS, sink);
    let page = match non_empty_value(section, "parent") {
        None => {
            sink.problem(section, StartProblem::MissingKey { key: "parent" });
            return None;
        }
        Some(parent) => match parse_reference(&parent, StartClass::Page) {
            Some(page) => page,
            None if parse_reference(&parent, StartClass::Folder).is_some() => {
                sink.problem(section, StartProblem::FolderInFolder { parent });
                return None;
            }
            None => {
                sink.problem(section, StartProblem::BadParent { value: parent });
                return None;
            }
        },
    };
    Some(FolderRecord {
        id: name.id.clone(),
        page,
        order: read_order(section, sink),
        // A folder is never small: its icons would blur.
        size: match read_size(section, sink) {
            TileSize::Small => TileSize::Medium,
            size => size,
        },
        name: non_empty_value(section, "name"),
        line_number: section.line_number,
    })
}

/// A tile, or `None` when it has no usable parent.
pub(in crate::config) fn read_tile(
    section: &IniSection,
    name: &RecordName,
    sink: &mut StartRecordSink<'_>,
) -> Option<TileRecord> {
    report_known_keys(section, &TILE_KEYS, sink);
    let parent = match non_empty_value(section, "parent") {
        None => {
            sink.problem(section, StartProblem::MissingKey { key: "parent" });
            return None;
        }
        Some(parent) => {
            if let Some(page) = parse_reference(&parent, StartClass::Page) {
                TileParent::Page(page)
            } else if let Some(folder) = parse_reference(&parent, StartClass::Folder) {
                TileParent::Folder(folder)
            } else {
                sink.problem(section, StartProblem::BadParent { value: parent });
                return None;
            }
        }
    };
    let target = match non_empty_value(section, "target") {
        None => {
            sink.problem(section, StartProblem::MissingTarget);
            None
        }
        Some(value) => match TileTarget::parse(&value) {
            Ok(target) => Some(target),
            Err(TargetFault::UnknownKind { drive }) => {
                sink.problem(section, StartProblem::UnknownTarget { value, drive });
                None
            }
            Err(TargetFault::Empty) => {
                sink.problem(
                    section,
                    StartProblem::UnknownTarget {
                        value,
                        drive: false,
                    },
                );
                None
            }
        },
    };
    let label = non_empty_value(section, "label");
    if label.is_some() && matches!(target, Some(TileTarget::Launcher(_))) {
        sink.problem(section, StartProblem::LauncherLabelIgnored);
    }
    Some(TileRecord {
        id: name.id.clone(),
        parent,
        order: read_order(section, sink),
        size: read_size(section, sink),
        label,
        target_path: non_empty_value(section, "target_path"),
        canonical: canonical_text("tile", section),
        appearance: TileAppearance::read(section),
        target,
        line_number: section.line_number,
    })
}

// ###########
// # Helpers #
// ###########

/// Report every key the class does not know, the icon keys counting as known,
/// and check the icon keys' values.
pub(in crate::config) fn report_known_keys(
    section: &IniSection,
    keys: &[&str],
    sink: &mut StartRecordSink<'_>,
) {
    let known: Vec<&str> = keys.iter().chain(ICON_KEYS.iter()).copied().collect();
    report_unknown_keys(section, &known, sink.diagnostics);
    check_icon_keys(section, sink.diagnostics);
}

/// `order`: a whole number, 0 or more. A bad value counts as absent.
pub(in crate::config) fn read_order(
    section: &IniSection,
    sink: &mut StartRecordSink<'_>,
) -> Option<u32> {
    read_value(
        section,
        "order",
        |value| {
            value
                .parse::<u32>()
                .map_err(|_| "a whole number, 0 or more")
        },
        "its place in the file",
        sink.diagnostics,
    )
    .map(|(order, _)| order)
}

/// `size`, medium when absent or unreadable.
fn read_size(section: &IniSection, sink: &mut StartRecordSink<'_>) -> TileSize {
    read_value(section, "size", TileSize::parse, "medium", sink.diagnostics)
        .map_or(TileSize::Medium, |(size, _)| size)
}
