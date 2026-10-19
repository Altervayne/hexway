//! Start's layout edits as steps of store operations. An edit names what it
//! touches by the place Start shows it in, with the record it expects there,
//! so an edit made against a layout the file has since changed is refused
//! rather than applied to the wrong tile. The edit runs on a tree of the
//! layout (`tree`, `operations`), and the edited tree is written as the
//! operations that turn the records into it (`diff`). Everything shown that
//! has no record yet (the seed, the launchers no tile names) is written in
//! the same step, exactly as shown, so after any edit the file says what the
//! person sees; undoing that step makes them recordless again.

// Submodules.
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
mod label_edits;
mod operations;
mod page_edits;
mod paging;
mod places;
#[cfg(test)]
mod session_tests;
mod tree;
mod tree_build;
mod words;

// -- Crate Imports --
use super::StartRecords;
use super::record_id::{IdDrawer, IdSource};
use super::app_icon::AppIconTarget;
use super::appearance::{IconShape, TileAppearance, TileIcon};
use super::grid::Anchor;
use super::footprint::Footprint;
use super::label::LabelAlign;
use super::target::TileTarget;
use crate::config::config_file::LauncherEntry;
use crate::config::settings::{BackupPin, StoreOperation};

pub use handover_tiles::{launcher_tile_operations, materialize_layout};
pub use words::{EditLabel, EditSaid};

// ###########
// # Address #
// ###########

/// A tile or folder by the place Start shows it in: its page, its index among
/// the page's shown items, its index among a folder's shown tiles when it is
/// in one, and the record expected there (`None` for one with no record).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItemAddress {
    pub page: usize,
    pub index: usize,
    pub folder_index: Option<usize>,
    pub record: Option<String>,
}

/// A page by its place, and the record expected there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PageAddress {
    pub index: usize,
    pub record: Option<String>,
}

// #########
// # Edits #
// #########

/// One edit to Start's layout.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LayoutEdit {
    /// To `cell` (its column, then its row) of `page`, pushing the tiles it
    /// covers to the nearest free cells, or to the first free cell; a page
    /// past the last is made for it.
    Place {
        item: ItemAddress,
        page: usize,
        cell: Option<Anchor>,
    },
    /// Into a folder, at `index` among its shown tiles or at its end.
    MoveIntoFolder {
        item: ItemAddress,
        folder: ItemAddress,
        index: Option<usize>,
    },
    /// A folder of `target` and `dragged`, in the target's place.
    MakeFolder {
        target: ItemAddress,
        dragged: ItemAddress,
    },
    /// A folder of every listed page tile, in the first one's place.
    FolderFromSelection {
        items: Vec<ItemAddress>,
    },
    /// A group taken apart: its tiles back on its page.
    Ungroup {
        item: ItemAddress,
    },
    /// An empty group of medium size on `page`: at the free place nearest
    /// `cell` when one is given, else at the first free one; on the next
    /// page with room when this one has none.
    AddGroup {
        page: usize,
        cell: Option<Anchor>,
    },
    /// A label holding `text`, four cells by one, landing as a new group
    /// does.
    AddLabel {
        page: usize,
        cell: Option<Anchor>,
        text: String,
    },
    /// Where a label's text sits across its cells.
    AlignLabel {
        item: ItemAddress,
        align: LabelAlign,
    },
    /// A group or a label across the whole grid, its rows kept, from the
    /// first column.
    FullWidth {
        item: ItemAddress,
    },
    /// Unpin a tile, or a folder with its tiles.
    Remove {
        item: ItemAddress,
    },
    /// A tile to a footprint one of its four sizes has; a group or a label
    /// to any footprint, held inside its bounds.
    Resize {
        item: ItemAddress,
        size: Footprint,
    },
    /// An empty name goes back to the default one; a label keeps its text
    /// when the new one is empty.
    RenameItem {
        item: ItemAddress,
        name: String,
    },
    RenamePage {
        page: PageAddress,
        name: String,
    },
    /// A tile's icon, picture or plate.
    SetAppearance {
        item: ItemAddress,
        appearance: TileAppearance,
    },
    AddPage,
    DeletePage {
        page: PageAddress,
    },
    MovePage {
        from: PageAddress,
        to: usize,
    },
    /// Pin an app at the end of `page`, or of the next page with room.
    Pin {
        target: TileTarget,
        target_path: Option<String>,
        label: String,
        page: usize,
    },
    /// Remove every empty, unnamed page but `keep`, leaving at least one.
    DropEmptyPages {
        keep: Option<usize>,
    },
    /// Remove every page, folder, tile and label record: the seed shows
    /// again.
    Reset,
    /// The icon Hexway shows for an app everywhere, or its own again with
    /// `None`; `name` is the app's, for the step's words.
    SetAppIcon {
        target: AppIconTarget,
        icon: Option<(TileIcon, IconShape)>,
        name: String,
    },
}

/// Why an edit was not made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArrangeRefusal {
    /// What it names is no longer where it was shown.
    Stale,
    /// It would change nothing.
    NothingChanged,
    /// A `config.ini` launcher's tile cannot be unpinned or renamed.
    Locked,
    /// The last page cannot be deleted.
    LastPage,
    /// The edit does not apply to what it names.
    NotAllowed,
    /// The page has no room for what it would push aside.
    NoRoom,
    /// A deleted page's `config.ini` tile would have no room but on a page
    /// made again for it.
    LauncherNoRoom,
}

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
}

/// Build the step for `edit` against `records` and the `config.ini`
/// launchers. New ids come from `source`, avoiding every record's and every
/// id in `held_ids`. What the step says names an app tile with no label of
/// its own by `app_name`, the installed app's name for a parsing name.
pub fn arrange(
    records: &StartRecords,
    launchers: &[LauncherEntry],
    edit: &LayoutEdit,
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
    places::name_apps(&mut before, app_name);
    let mut after = before.clone();
    let applied = edits::apply(&mut after, edit)?;
    let mut ids = IdDrawer::new(source, &records.span_names, held_ids);
    let (operations, drawn) = diff::diff(&before, &after, &mut ids);
    if operations.is_empty() {
        return Err(ArrangeRefusal::NothingChanged);
    }
    // A node written for the first time is addressed by its new record.
    let written = |address: Option<ItemAddress>| {
        address.map(|mut address| {
            let section = drawn
                .iter()
                .find(|(id, _)| Some(id) == applied.focus_id.as_ref());
            if let Some((_, section)) = section {
                address.record = Some(section.clone());
            }
            address
        })
    };
    Ok(Arrangement {
        operations,
        label: applied.label,
        announcement: applied.announcement,
        pin: None,
        page: applied.page,
        focus: written(applied.focus),
        to_name: written(applied.to_name),
    })
}
