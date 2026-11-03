//! A tile's menus: on the page or in a tab (a running app's windows and
//! "New window" first, then open it, open its file's folder, add it to the
//! side panel, point it at the app its program is listed under now, its sizes
//! (a group's freeform), rename,
//! put the picked tiles in a group, take a group apart, unpin it) and in an
//! open group (open it, its file's folder, take it out, rename, unpin). Edit
//! mode never launches, so there a tile's menu offers nothing that opens or
//! runs: no Open, no file location, no window rows or "New window", no Run on
//! a routine's or quick command's tile; a group keeps "Open group". A `config.ini` launcher's
//! Unpin is a locked row that says where it is set; a group's asks first.

// -- Crate Imports --
use super::super::start_menu_copy::{
    ICON_AND_IMAGE, OPEN, OPEN_FOLDER, PICKED_INTO_FOLDER, REMOVE_FROM_FOLDER, RENAME,
    SET_IN_LAUNCHER, SIZE_LARGE, SIZE_MEDIUM, SIZE_SMALL, SIZE_WIDE, UNGROUP, UNPIN_FOLDER,
    UNPIN_FOLDER_QUESTION, UNPIN_FROM_START, UPDATE_TILE, VERB_UNPIN,
};
use super::super::apps::pinned_place;
use super::super::drag::Spot;
use super::super::{Start, StartAction, StartRun, Target};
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
            StartItem::Tile(tile) if !self.arrange.editing => self.window_rows(tile),
            StartItem::Tile(_) | StartItem::Folder { .. } | StartItem::Label(_) | StartItem::Panel(_) => Vec::new(),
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
            Some(target) => rows.extend(self.tile_record_rows(target, MenuAction::Activate(opened))),
            // Edit mode never launches: a plain tile offers no Open there.
            None if !folder && self.arrange.editing => {}
            None => {
                let action = match folder {
                    true => MenuAction::OpenGroup(spot),
                    false => MenuAction::Activate(opened),
                };
                let open_row = MenuRow::new(open, Some(&glyph_edit::EXTERNAL), action);
                rows.push(if rows.is_empty() { open_row } else { open_row.separated() });
            }
        }
        if let StartItem::Tile(tile @ StartTile { target: Some(target), label, .. }) = item {
            rows.extend(self.tile_location_row(tile));
            rows.extend(self.side_row(target, label));
            rows.extend(self.update_row(tile));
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
            Some(target @ (TileTarget::Routine(_) | TileTarget::Command(_))) => self.tile_record_rows(target, opened),
            _ if self.arrange.editing => Vec::new(),
            _ => vec![MenuRow::new(self.text(OPEN), Some(&glyph_edit::EXTERNAL), opened)],
        };
        rows.extend(self.tile_location_row(tile));
        if let Some(target) = &tile.target {
            rows.extend(self.side_row(target, &tile.label));
        }
        rows.extend(self.update_row(tile));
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

    /// "Update tile to ...", for a tile whose app the list no longer holds
    /// while one app it holds runs the tile's program, and Start holds no
    /// tile of that app: offered, never done on its own.
    fn update_row(&self, tile: &StartTile) -> Option<MenuRow> {
        let identity = self.apps.identity_of(tile)?;
        let update_to = identity.update_to.as_deref()?;
        if pinned_place(&self.layout, update_to).is_some() {
            return None;
        }
        let record = tile.record.clone()?;
        let label = self.catalog.fill(UPDATE_TILE, [identity.name.as_deref().unwrap_or_default()]);
        Some(MenuRow::new(&label, None, MenuAction::Request(StartAction::UpdateTile { record })))
    }

    /// A routine's or quick command's tile rows: Run, then the rest; no Run
    /// in edit mode.
    fn tile_record_rows(&self, target: &TileTarget, run: MenuAction) -> Vec<MenuRow> {
        let mut rows = self.record_rows(target, run.clone());
        if self.arrange.editing {
            rows.retain(|row| row.action.as_ref() != Some(&run));
        }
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

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::super::super::drag::Spot;
    use super::super::super::drag::drag_harness::Harness;
    use super::super::super::start_menu_copy::{EDIT_ROUTINE, OPEN, OPEN_FOLDER, RENAME, RUN};
    use super::super::menu_row::{MenuAction, MenuRow};
    use crate::config::TileTarget;
    use crate::locale::TextKey;
    use crate::ui::copy::NEW_WINDOW;
    use crate::ui::start::start_tests::press;
    use crate::ui::start::{StartKey, StartWindow, Target};

    /// A tile, a group and a routine's tile on the page, and a panel whose
    /// tab holds a tile.
    const LAYOUT: &str = "[routine.work]\nname = Work\n[page.p1]\norder = 1\n\
        [tile.plain]\nparent = page.p1\norder = 1\ncol = 0\nrow = 0\nsize = medium\ntarget = app:Plain!App\nlabel = Plain\n\
        [folder.f]\nparent = page.p1\norder = 2\ncol = 2\nrow = 0\nsize = medium\nname = Box\n\
        [tile.a]\nparent = folder.f\norder = 1\nsize = medium\ntarget = app:Plain!App\nlabel = A\n\
        [container.c]\nparent = page.p1\norder = 3\ncol = 0\nrow = 2\nsize = 8x4\n\
        [tab.one]\nparent = container.c\norder = 1\nname = One\n\
        [tile.inner]\nparent = tab.one\norder = 1\ncol = 0\nrow = 0\nsize = medium\ntarget = app:Plain!App\nlabel = Inner\n\
        [tile.work]\nparent = page.p1\norder = 4\ncol = 4\nrow = 0\nsize = medium\ntarget = routine.work\nlabel = Work\n";

    /// "Plain" running in a window it can open again.
    fn running() -> StartWindow {
        StartWindow {
            id: 7,
            title: "Plain - Inbox".to_owned(),
            app_name: "Plain".to_owned(),
            app: 1,
            icon: None,
            initial: 'P',
            targets: vec![TileTarget::App("Plain!App".to_owned())],
            launchable: true,
            active: false,
            attention: false,
        }
    }

    fn offers(harness: &Harness, rows: &[MenuRow], key: TextKey) -> bool {
        let label = harness.start.text(key);
        rows.iter().any(|row| row.label == label)
    }

    /// Whether `rows` hold anything that opens or runs: Open, Run, a
    /// window's row, "New window".
    fn launches(harness: &Harness, rows: &[MenuRow]) -> bool {
        offers(harness, rows, OPEN)
            || offers(harness, rows, RUN)
            || offers(harness, rows, NEW_WINDOW)
            || rows.iter().any(|row| row.label == "Plain - Inbox")
    }

    #[test]
    fn a_tile_s_menu_launches_nothing_in_edit_mode_and_a_group_always_offers_open_group() {
        for editing in [false, true] {
            let mut harness = Harness::new(LAYOUT, editing);
            harness.start.windows = vec![running()];
            let plain = harness.start.tile_rows(Spot::page(0));
            assert_eq!(launches(&harness, &plain), !editing, "on the page, editing {editing}");
            assert_eq!(offers(&harness, &plain, NEW_WINDOW), !editing, "editing {editing}");
            assert!(offers(&harness, &plain, RENAME), "edit rows stay, editing {editing}");
            let inner = harness.start.tile_rows(Spot { index: 2, inner: Some(0) });
            assert!(!inner.is_empty());
            assert_eq!(launches(&harness, &inner), !editing, "in a tab, editing {editing}");
            let work = harness.start.layout.pages[0].items.iter().position(|item| {
                matches!(item, crate::config::StartItem::Tile(tile) if tile.target == Some(TileTarget::Routine("work".to_owned())))
            });
            let routine = harness.start.tile_rows(Spot::page(work.expect("the routine's tile")));
            assert_eq!(offers(&harness, &routine, RUN), !editing, "a routine's tile, editing {editing}");
            assert!(offers(&harness, &routine, EDIT_ROUTINE), "its editor stays, editing {editing}");
            let group = harness.start.tile_rows(Spot::page(1));
            assert!(offers(&harness, &group, OPEN_FOLDER), "a group, editing {editing}");

            // The keyboard's menu key opens the same rows.
            harness.start.focus = Some(Target::Tile(0));
            harness.start.on_key(press(StartKey::ContextMenu, false));
            let keyed = harness.start.arrange.menu.as_ref().expect("the menu opens").rows.clone();
            assert_eq!(launches(&harness, &keyed), !editing, "by the keyboard, editing {editing}");
            harness.start.close_menu();

            harness.start.open_folder(1);
            let in_group = harness.start.folder_item_rows(0);
            assert!(!in_group.is_empty());
            assert_eq!(launches(&harness, &in_group), !editing, "in an open group, editing {editing}");
        }
    }

    #[test]
    fn only_a_tile_whose_app_is_listed_again_under_a_new_entry_offers_to_update() {
        use crate::ui::start::apps::{AppList, TileIdentity};
        use crate::ui::start::{IconOf, StartAction};
        let mut harness = Harness::new(LAYOUT, false);
        let update = |harness: &Harness| {
            let rows = harness.start.tile_rows(Spot::page(0));
            let label = harness.start.catalog.fill(super::UPDATE_TILE, ["Plain Two"]);
            rows.into_iter().filter(|row| row.label == label).map(|row| row.action).collect::<Vec<_>>()
        };
        assert!(update(&harness).is_empty(), "nothing stands in for its app");
        let identity = |update_to: Option<&str>| TileIdentity {
            parsing_name: "plain!app".to_owned(),
            target_path: None,
            name: Some("Plain Two".to_owned()),
            icon: IconOf::App("Plain2!App".to_owned()),
            app: update_to.map(str::to_owned),
            update_to: update_to.map(str::to_owned),
        };
        harness.start.apps = AppList { apps: Vec::new(), known: true, identities: vec![identity(None)] };
        assert!(update(&harness).is_empty(), "shown as its program: nothing to update to");
        harness.start.apps.identities = vec![identity(Some("Plain2!App"))];
        let record = "tile.plain".to_owned();
        assert_eq!(update(&harness), [Some(MenuAction::Request(StartAction::UpdateTile { record }))], "once");
        harness.start.apps.identities = vec![identity(Some("PLAIN!app"))];
        assert!(update(&harness).is_empty(), "Start holds a tile of that app already");
    }
}
