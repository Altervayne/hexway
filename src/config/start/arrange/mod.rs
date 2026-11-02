//! Start's layout edits as steps of store operations. An edit names what it
//! touches by the place Start shows it in, with the record it expects there,
//! so an edit made against a layout the file has since changed is refused
//! rather than applied to the wrong tile. The edit runs on a tree of the
//! layout (`tree`, `operations`), and the edited tree is written as the
//! operations that turn the records into it (`diff`). Everything shown that
//! has no record yet (the seed, the launchers no tile names, the tab a panel
//! with none shows) is written in the same step, exactly as shown, so after
//! any edit the file says what the person sees; undoing that step makes them
//! recordless again.

// Submodules.
mod address;
mod applied;
#[cfg(test)]
mod arrange_tests;
mod cells;
#[cfg(test)]
mod cells_tests;
mod diff;
mod diff_fields;
mod diff_items;
mod edits;
#[cfg(test)]
mod freeform_tests;
#[cfg(test)]
mod group_label_tests;
mod handover_tiles;
mod holders;
mod label_edits;
mod layout_edit;
mod operations;
mod page_edits;
mod paging;
mod panel_edits;
#[cfg(test)]
mod panel_tests;
mod places;
#[cfg(test)]
mod screen_fit_tests;
#[cfg(test)]
mod session_tests;
mod tree;
mod tree_build;
mod tree_pages;
mod tree_panels;
mod words;

// -- Crate Imports --
use super::StartRecords;
use super::record_id::{IdDrawer, IdSource};
use crate::config::config_file::LauncherEntry;
use crate::config::settings::{BackupPin, StoreOperation};
use tree::NodeId;

pub use address::{ItemAddress, PageAddress, TabAddress, TabSpot};
pub use handover_tiles::{launcher_tile_operations, materialize_layout};
pub use layout_edit::{ArrangeRefusal, LayoutEdit};
pub use words::{EditLabel, EditSaid};

// ###############
// # Arrangement #
// ###############

/// An edit as a step: the operations to commit, the step's label, what to
/// announce, the backup it calls for, and where Start looks afterwards.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Arrangement {
    pub operations: Vec<StoreOperation>,
    pub label: EditLabel,
    /// Said in Start's footer with Undo; empty for a plain move.
    pub announcement: Vec<EditSaid>,
    pub pin: Option<BackupPin>,
    /// The page to show.
    pub page: Option<usize>,
    /// Where the edited item is now.
    pub focus: Option<ItemAddress>,
    /// A group or a label the edit made, its name field opened on it.
    pub to_name: Option<ItemAddress>,
    /// A tab the edit made, its name field opened on it, and shown.
    pub to_name_tab: Option<TabAddress>,
}

/// Build the step for `edit` against `records` and the `config.ini`
/// launchers, as Start shows them on the whole stored grid. New ids come
/// from `source`, avoiding every record's and every id in `held_ids`. What
/// the step says names an app tile with no label of its own by `app_name`,
/// the installed app's name for a parsing name.
#[cfg(test)]
pub fn arrange(
    records: &StartRecords,
    launchers: &[LauncherEntry],
    edit: &LayoutEdit,
    source: &mut dyn IdSource,
    held_ids: &[String],
    app_name: &dyn Fn(&str) -> Option<String>,
) -> Result<Arrangement, ArrangeRefusal> {
    arrange_shown(records, launchers, edit, super::GRID_ROWS, source, held_ids, app_name)
}

/// `arrange`, as a screen showing `rows` rows shows the layout: an edit
/// names what it touches where that screen shows it, places within those
/// rows, and writes an item shown away from home only when it moves it. An
/// edit to whole pages runs on them as they are stored.
pub fn arrange_shown(
    records: &StartRecords,
    launchers: &[LauncherEntry],
    edit: &LayoutEdit,
    rows: u32,
    source: &mut dyn IdSource,
    held_ids: &[String],
    app_name: &dyn Fn(&str) -> Option<String>,
) -> Result<Arrangement, ArrangeRefusal> {
    if let LayoutEdit::SetAppIcon { target, icon, name } = edit {
        let icon = icon.as_ref().map(|(icon, shape)| (icon, *shape));
        let operations = super::app_icon_operations(records, target, icon, source, held_ids);
        if operations.is_empty() {
            return Err(ArrangeRefusal::NothingChanged);
        }
        return Ok(Arrangement {
            operations,
            label: EditLabel::ChangeLook(super::ItemName::Own(name.clone())),
            announcement: Vec::new(),
            pin: None,
            page: None,
            focus: None,
            to_name: None,
            to_name_tab: None,
        });
    }
    if *edit == LayoutEdit::Reset {
        let arrangement = page_edits::reset(records);
        if arrangement.operations.is_empty() {
            return Err(ArrangeRefusal::NothingChanged);
        }
        return Ok(arrangement);
    }
    let mut before = tree::build_tree(records, launchers);
    // A deleted or moved page takes its own children wherever they show, and
    // a page holding only items shown away from home is not empty.
    let pages_as_stored = matches!(
        edit,
        LayoutEdit::DeletePage { .. } | LayoutEdit::MovePage { .. } | LayoutEdit::DropEmptyPages { .. }
    );
    if rows < super::GRID_ROWS && !pages_as_stored {
        tree::fit_tree(&mut before, rows);
    }
    places::name_apps(&mut before, app_name);
    let mut after = before.clone();
    let applied = edits::apply(&mut after, edit)?;
    let mut ids = IdDrawer::new(source, &records.span_names, held_ids);
    let (operations, drawn) = diff::diff(&before, &after, &mut ids);
    if operations.is_empty() {
        return Err(ArrangeRefusal::NothingChanged);
    }
    // A node written for the first time is addressed by its new record.
    let section_of = |id: Option<&NodeId>| {
        drawn
            .iter()
            .find(|(drawn_id, _)| Some(drawn_id) == id)
            .map(|(_, section)| section.clone())
    };
    let written = |address: Option<ItemAddress>| {
        address.map(|mut address| {
            if let Some(section) = section_of(applied.focus_id.as_ref()) {
                address.record = Some(section);
            }
            address
        })
    };
    let to_name_tab = applied.to_name_tab.map(|(mut tab, tab_id)| {
        if let Some(section) = section_of(applied.focus_id.as_ref()) {
            tab.panel.record = Some(section);
        }
        if let Some(section) = section_of(Some(&tab_id)) {
            tab.record = Some(section);
        }
        tab
    });
    Ok(Arrangement {
        operations,
        label: applied.label,
        announcement: applied.announcement,
        pin: None,
        page: applied.page,
        focus: written(applied.focus),
        to_name: written(applied.to_name),
        to_name_tab,
    })
}
