//! A tile's menus: on the page (a running app's windows and "New window"
//! first, then open it, its sizes, rename, put the picked tiles in a folder,
//! unpin it) and in an open folder (open it, take it out, rename, unpin). A `config.ini` launcher's Unpin is a locked row that says
//! where it is set; a folder's asks first.

// -- Crate Imports --
use super::super::{Start, StartRun, Target};
use super::NameSubject;
use super::menus::{MenuAction, MenuRow};
use crate::config::{ItemAddress, LayoutEdit, StartItem, StartTile, TileSize, TileTarget};
use crate::ui::glyphs::{glyph_edit, glyph_set};

impl Start {
    pub(super) fn tile_rows(&self, index: usize) -> Vec<MenuRow> {
        let Some(item) = self.current_items().get(index) else {
            return Vec::new();
        };
        let Some(address) = self.address_of(index, None) else {
            return Vec::new();
        };
        let folder = matches!(item, StartItem::Folder { .. });
        let open = if folder { "Open folder" } else { "Open" };
        let mut rows = match item {
            StartItem::Tile(tile) => self.window_rows(tile),
            StartItem::Folder { .. } => Vec::new(),
        };
        let open_row = MenuRow::new(
            open,
            Some(&glyph_edit::EXTERNAL),
            MenuAction::Activate(Target::Tile(index)),
        );
        rows.push(if rows.is_empty() {
            open_row
        } else {
            open_row.separated()
        });
        for (position, size) in [
            TileSize::Small,
            TileSize::Medium,
            TileSize::Wide,
            TileSize::Large,
        ]
        .into_iter()
        .filter(|size| !(folder && *size == TileSize::Small))
        .enumerate()
        {
            let edit = LayoutEdit::Resize {
                item: address.clone(),
                size,
            };
            let mut row = MenuRow::new(size_label(size), None, MenuAction::Edit(edit));
            row.checked = item.size() == size;
            if row.checked {
                row.action = None;
            }
            rows.push(if position == 0 { row.separated() } else { row });
        }
        let locked = matches!(item, StartItem::Tile(tile) if tile.locked);
        if !folder && self.arrange.editing {
            rows.push(
                MenuRow::new(
                    "Icon and image...",
                    Some(&glyph_edit::PENCIL),
                    MenuAction::Picture {
                        index,
                        folder_index: None,
                    },
                )
                .separated(),
            );
        }
        if !locked {
            rows.push(
                MenuRow::new(
                    "Rename",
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
                "Put the picked tiles in a folder",
                Some(&glyph_edit::FOLDER),
                MenuAction::Edit(edit),
            ));
        }
        rows.push(self.unpin_row(item, address));
        rows.push(self.edit_mode_row().separated());
        rows
    }

    pub(super) fn folder_item_rows(&self, inner: usize) -> Vec<MenuRow> {
        let Some(open) = self.arrange.folder else {
            return Vec::new();
        };
        let Some(StartItem::Folder { tiles, .. }) = self.current_items().get(open.index) else {
            return Vec::new();
        };
        let (Some(tile), Some(address)) =
            (tiles.get(inner), self.address_of(open.index, Some(inner)))
        else {
            return Vec::new();
        };
        let out = LayoutEdit::Move {
            item: address.clone(),
            page: self.page,
            index: open.index + 1,
        };
        let mut rows = vec![
            MenuRow::new(
                "Open",
                Some(&glyph_edit::EXTERNAL),
                MenuAction::Activate(Target::FolderItem(inner)),
            ),
            MenuRow::new(
                "Remove from folder",
                Some(&glyph_edit::EXTERNAL),
                MenuAction::Edit(out),
            ),
        ];
        if !tile.locked {
            rows.push(MenuRow::new(
                "Rename",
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
                    note: Some(format!("Set in config.ini {section}")),
                    action: None,
                    ..MenuRow::new(
                        "Unpin from Start",
                        Some(&glyph_set::LOCK),
                        MenuAction::LeaveEdit,
                    )
                }
            }
            StartItem::Folder { tiles, .. } => MenuRow::new(
                "Unpin folder",
                Some(&glyph_edit::CLOSE),
                MenuAction::ConfirmEdit {
                    edit: LayoutEdit::Remove { item: address },
                    verb: "Unpin".to_owned(),
                    question: format!("Unpin the folder and its {} apps?", tiles.len()),
                },
            ),
            StartItem::Tile(_) => MenuRow::new(
                "Unpin from Start",
                Some(&glyph_edit::CLOSE),
                MenuAction::Edit(LayoutEdit::Remove { item: address }),
            ),
        }
    }
}

fn size_label(size: TileSize) -> &'static str {
    match size {
        TileSize::Small => "Small",
        TileSize::Medium => "Medium",
        TileSize::Wide => "Wide",
        TileSize::Large => "Large",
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
                "New window",
                Some(&glyph_edit::PLUS),
                MenuAction::Run(StartRun::NewWindow(window.app)),
            ));
        }
        rows
    }
}
