//! A tile's menus: on the page or in a tab (a running app's windows and
//! "New window" first, then open it, add it to the side panel, its sizes (a
//! group's freeform), rename,
//! put the picked tiles in a group, take a group apart, unpin it) and in an
//! open group (open it, take it out, rename, unpin). A `config.ini`
//! launcher's Unpin is a locked row that says where it is set; a group's
//! asks first.

// -- Crate Imports --
use super::super::start_menu_copy::{
    ICON_AND_IMAGE, OPEN, OPEN_FOLDER, PICKED_INTO_FOLDER, REMOVE_FROM_FOLDER, RENAME,
    SET_IN_LAUNCHER, SIZE_LARGE, SIZE_MEDIUM, SIZE_SMALL, SIZE_WIDE, UNGROUP, UNPIN_FOLDER,
    UNPIN_FOLDER_QUESTION, UNPIN_FROM_START, VERB_UNPIN,
};
use super::super::drag::Spot;
use super::super::{Start, StartRun, Target};
use super::NameSubject;
use super::menu_row::{MenuAction, MenuRow};
use crate::config::{GROUP_FOOTPRINTS, ItemAddress, LayoutEdit, StartItem, StartTile, TileSize, TileTarget};
use crate::locale::TextKey;
use crate::ui::copy::NEW_WINDOW;
use crate::ui::glyphs::{glyph_edit, glyph_set};

impl Start {
    /// The menu of the tile or group at `spot`, on the page or in a tab.
    pub(in crate::ui::start) fn tile_rows(&self, spot: Spot) -> Vec<MenuRow> {
        let Some(item) = self.spot_item(spot).filter(|item| !matches!(item, StartItem::Label(_))) else {
            return Vec::new();
        };
        let Some(address) = self.spot_address(spot) else {
            return Vec::new();
        };
        let folder = matches!(item, StartItem::Folder { .. });
        let open = self.text(if folder { OPEN_FOLDER } else { OPEN });
        let mut rows = match item {
            StartItem::Tile(tile) => self.window_rows(tile),
            StartItem::Folder { .. } | StartItem::Label(_) | StartItem::Panel(_) => Vec::new(),
        };
        let opened = match spot.inner {
            Some(inner) => Target::Inner(spot.index, inner),
            None => Target::Tile(spot.index),
        };
        // A routine's or quick command's tile runs it, and leads to its
        // editor.
        let record = match item {
            StartItem::Tile(tile) => tile
                .target
                .as_ref()
                .filter(|target| matches!(target, TileTarget::Routine(_) | TileTarget::Command(_))),
            _ => None,
        };
        match record {
            Some(target) => rows.extend(self.record_rows(target, MenuAction::Activate(opened))),
            None => {
                let action = match folder {
                    true => MenuAction::OpenGroup(spot),
                    false => MenuAction::Activate(opened),
                };
                let open_row = MenuRow::new(open, Some(&glyph_edit::EXTERNAL), action);
                rows.push(if rows.is_empty() { open_row } else { open_row.separated() });
            }
        }
        if let StartItem::Tile(StartTile { target: Some(target), label, .. }) = item {
            rows.extend(self.side_row(target, label));
        }
        if folder {
            rows.extend(self.freeform_size_rows(item.footprint(), (&address, spot), GROUP_FOOTPRINTS));
        }
        for (position, size) in [
            TileSize::Small,
            TileSize::Medium,
            TileSize::Wide,
            TileSize::Large,
        ]
        .into_iter()
        .filter(|_| !folder)
        .enumerate()
        {
            let edit = LayoutEdit::Resize {
                item: address.clone(),
                size: size.footprint(),
            };
            let row = MenuRow::choice(self.text(size_label(size)), MenuAction::Edit(edit), item.footprint() == size.footprint());
            rows.push(if position == 0 { row.separated() } else { row });
        }
        let locked = matches!(item, StartItem::Tile(tile) if tile.locked);
        if !folder && self.arrange.editing {
            rows.push(
                MenuRow::new(
                    self.text(ICON_AND_IMAGE),
                    Some(&glyph_edit::PENCIL),
                    MenuAction::Picture { spot, folder_index: None },
                )
                .separated(),
            );
        }
        if !locked {
            rows.push(
                MenuRow::new(
                    self.text(RENAME),
                    Some(&glyph_edit::PENCIL),
                    MenuAction::Rename(NameSubject::Item(address.clone())),
                )
                .separated(),
            );
        }
        let picked: Vec<ItemAddress> = self
            .arrange
            .selection
            .iter()
            .filter_map(|picked| self.address_of(*picked, None))
            .collect();
        if self.arrange.editing && picked.len() >= 2 {
            let edit = LayoutEdit::FolderFromSelection { items: picked };
            rows.push(MenuRow::new(
                self.text(PICKED_INTO_FOLDER),
                Some(&glyph_edit::GROUP),
                MenuAction::Edit(edit),
            ));
        }
        if folder {
            // Nothing is lost taking a group apart, so it asks nothing; Undo
            // puts it back.
            let edit = LayoutEdit::Ungroup { item: address.clone() };
            rows.push(MenuRow::new(self.text(UNGROUP), None, MenuAction::Edit(edit)));
        }
        rows.push(self.unpin_row(item, address));
        rows.push(self.edit_mode_row().separated());
        rows
    }

    pub(super) fn folder_item_rows(&self, inner: usize) -> Vec<MenuRow> {
        let Some(StartItem::Folder { tiles, .. }) = self.open_folder_item() else {
            return Vec::new();
        };
        let (Some(tile), Some(address)) = (tiles.get(inner), self.open_folder_address(Some(inner))) else {
            return Vec::new();
        };
        let out = LayoutEdit::Place {
            item: address.clone(),
            page: self.page,
            cell: None,
        };
        let opened = MenuAction::Activate(Target::FolderItem(inner));
        let mut rows = match &tile.target {
            Some(target @ (TileTarget::Routine(_) | TileTarget::Command(_))) => self.record_rows(target, opened),
            _ => vec![MenuRow::new(self.text(OPEN), Some(&glyph_edit::EXTERNAL), opened)],
        };
        if let Some(target) = &tile.target {
            rows.extend(self.side_row(target, &tile.label));
        }
        let remove = MenuRow::new(self.text(REMOVE_FROM_FOLDER), Some(&glyph_edit::EXTERNAL), MenuAction::Edit(out));
        rows.push(if rows.len() > 1 { remove.separated() } else { remove });
        if !tile.locked {
            rows.push(MenuRow::new(
                self.text(RENAME),
                Some(&glyph_edit::PENCIL),
                MenuAction::Rename(NameSubject::Item(address.clone())),
            ));
        }
        rows.push(self.unpin_row(&StartItem::Tile(tile.clone()), address));
        rows
    }

    fn unpin_row(&self, item: &StartItem, address: ItemAddress) -> MenuRow {
        match item {
            StartItem::Tile(tile) if tile.locked => {
                let section = match &tile.target {
                    Some(TileTarget::Launcher(section)) => format!("[{section}]"),
                    _ => String::new(),
                };
                MenuRow {
                    note: Some(self.catalog.fill(SET_IN_LAUNCHER, [&section])),
                    action: None,
                    ..MenuRow::new(
                        self.text(UNPIN_FROM_START),
                        Some(&glyph_set::LOCK),
                        MenuAction::LeaveEdit,
                    )
                }
            }
            // An empty group loses nothing: it goes at once, Undo still there.
            StartItem::Folder { tiles, .. } if tiles.is_empty() => MenuRow::new(
                self.text(UNPIN_FOLDER),
                Some(&glyph_edit::CLOSE),
                MenuAction::Edit(LayoutEdit::Remove { item: address }),
            ),
            StartItem::Folder { tiles, .. } => MenuRow::new(
                self.text(UNPIN_FOLDER),
                Some(&glyph_edit::CLOSE),
                MenuAction::ConfirmEdit {
                    edit: LayoutEdit::Remove { item: address },
                    verb: self.text(VERB_UNPIN).to_owned(),
                    question: self.catalog.count(UNPIN_FOLDER_QUESTION, tiles.len(), []),
                },
            ),
            StartItem::Tile(_) | StartItem::Label(_) | StartItem::Panel(_) => MenuRow::new(
                self.text(UNPIN_FROM_START),
                Some(&glyph_edit::CLOSE),
                MenuAction::Edit(LayoutEdit::Remove { item: address }),
            ),
        }
    }
}

fn size_label(size: TileSize) -> TextKey {
    match size {
        TileSize::Small => SIZE_SMALL,
        TileSize::Medium => SIZE_MEDIUM,
        TileSize::Wide => SIZE_WIDE,
        TileSize::Large => SIZE_LARGE,
    }
}

impl Start {
    /// A running app's windows at the top of its tile's menu, each switching
    /// to its window, then "New window" when the app can be launched again.
    fn window_rows(&self, tile: &StartTile) -> Vec<MenuRow> {
        let Some(target) = &tile.target else {
            return Vec::new();
        };
        let windows: Vec<_> = self
            .windows
            .iter()
            .filter(|window| window.targets.contains(target))
            .collect();
        let mut rows: Vec<MenuRow> = windows
            .iter()
            .map(|window| {
                MenuRow::new(
                    &window.title,
                    None,
                    MenuAction::Run(StartRun::SwitchTo(window.id)),
                )
            })
            .collect();
        if let Some(window) = windows.iter().find(|window| window.launchable) {
            rows.push(MenuRow::new(
                self.text(NEW_WINDOW),
                Some(&glyph_edit::PLUS),
                MenuAction::Run(StartRun::NewWindow(window.app)),
            ));
        }
        rows
    }
}
