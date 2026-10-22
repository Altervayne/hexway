//! Where a layout item sits, as its `parent` names it: a page, a tab of a
//! tab panel, or (for a tile only) a folder. The allowed places are closed,
//! so no record can sit inside itself and none sits deeper than a tile in a
//! group in a tab: a folder never names a folder, and nothing but a tab
//! names a tab panel. A record naming anything else is not used, said once.

// -- Crate Imports --
use super::StartRecordSink;
use super::names::{StartClass, parse_reference};
use super::problem::StartProblem;
use crate::config::ini::IniSection;
use crate::config::values::non_empty_value;

/// Where a tile, a folder or a label sits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::config) enum TileParent {
    Page(String),
    Folder(String),
    Tab(String),
}

impl TileParent {
    /// The section it names, in lower case: `page.<id>`, `tab.<id>`.
    pub(in crate::config) fn section(&self) -> String {
        match self {
            TileParent::Page(page) => format!("page.{page}"),
            TileParent::Folder(folder) => format!("folder.{folder}"),
            TileParent::Tab(tab) => format!("tab.{tab}"),
        }
    }
}

/// The `parent` of a record of `class` (a tile, a folder or a label): a
/// page or a tab, or for a tile a folder too; `None`, said, when it names
/// none.
pub(in crate::config) fn read_parent(
    section: &IniSection,
    sink: &mut StartRecordSink<'_>,
    class: StartClass,
) -> Option<TileParent> {
    let Some(parent) = non_empty_value(section, "parent") else {
        sink.problem(section, StartProblem::MissingKey { key: "parent" });
        return None;
    };
    if let Some(page) = parse_reference(&parent, StartClass::Page) {
        return Some(TileParent::Page(page));
    }
    if let Some(tab) = parse_reference(&parent, StartClass::Tab) {
        return Some(TileParent::Tab(tab));
    }
    match (parse_reference(&parent, StartClass::Folder), class) {
        (Some(folder), StartClass::Tile) => Some(TileParent::Folder(folder)),
        (Some(_), StartClass::Folder) => {
            sink.problem(section, StartProblem::FolderInFolder { parent });
            None
        }
        _ => {
            sink.problem(section, StartProblem::BadParent { value: parent });
            None
        }
    }
}
