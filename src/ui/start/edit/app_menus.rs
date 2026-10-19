//! The menus that are not a tile's: the grid's (edit mode, a new page, and
//! in edit mode a new group or label on the cell right-clicked), an app's (pin or unpin it, open its file's folder, run it as administrator),
//! for an All apps row or an app in the results, and the toolbar's "..."
//! (delete the page, reset the layout, each asking first).

// -- Crate Imports --
use super::super::apps::{StartApp, pinned_place};
use super::super::catalog::ResultLine;
use super::super::start_menu_copy::{
    ADD_A_PAGE, DELETE_PAGE, DELETE_PAGE_QUESTION, LOCK_LAYOUT, OPEN_FILE_LOCATION, PIN_TO_START,
    RESET_LAYOUT, RESET_LAYOUT_QUESTION, RUN_AS_ADMINISTRATOR, SET_IN_START_SECTION,
    UNPIN_FROM_START, VERB_DELETE, VERB_RESET,
};
use super::super::flow::PITCH;
use super::super::geometry::StartGeometry;
use super::super::{Start, StartRun};
use super::menus::{MenuAction, MenuRow};
use crate::config::{GRID_COLUMNS, GRID_ROWS, ItemAddress, LayoutEdit, StartItem};
use crate::render::LogicalPoint;
use crate::ui::glyphs::{glyph_edit, glyph_set};

impl Start {
    /// The grid's menu at `anchor`: in edit mode a new group or label lands
    /// on the cell right-clicked.
    pub(in crate::ui::start) fn grid_rows(&self, anchor: LogicalPoint) -> Vec<MenuRow> {
        let mut rows = vec![
            self.edit_mode_row(),
            MenuRow::new(
                self.text(ADD_A_PAGE),
                Some(&glyph_edit::PLUS),
                MenuAction::Edit(LayoutEdit::AddPage),
            ),
        ];
        if self.arrange.editing {
            let body = StartGeometry::of(self.size).body;
            let cell = |offset: f32, last: u32| ((offset / PITCH).floor().max(0.0) as u32).min(last - 1);
            let at = (
                cell(anchor.x - body.left, GRID_COLUMNS),
                cell(anchor.y - body.top, GRID_ROWS),
            );
            rows.extend(self.make_rows(self.page, Some(at)));
        }
        rows.extend(self.creation_rows(Some(self.page)));
        rows
    }

    /// An app's rows: pin or unpin it, its file's folder, run it elevated
    /// unless it is a packaged app.
    pub(in crate::ui::start) fn app_rows(&self, app: &StartApp) -> Vec<MenuRow> {
        let target = app.target();
        let mut rows = vec![match pinned_place(&self.layout, &app.parsing_name) {
            Some((page, index, folder_index)) => {
                let item = self
                    .layout
                    .pages
                    .get(page)
                    .and_then(|found| found.items.get(index));
                let record = match (item, folder_index) {
                    (Some(StartItem::Folder { tiles, .. }), Some(inner)) => {
                        tiles.get(inner).and_then(|tile| tile.record.clone())
                    }
                    (Some(item), None) => item.record().map(str::to_owned),
                    _ => None,
                };
                let address = ItemAddress {
                    page,
                    index,
                    folder_index,
                    record,
                };
                MenuRow::new(
                    self.text(UNPIN_FROM_START),
                    Some(&glyph_edit::CLOSE),
                    MenuAction::Edit(LayoutEdit::Remove { item: address }),
                )
            }
            None => MenuRow::new(
                self.text(PIN_TO_START),
                Some(&glyph_edit::PIN),
                MenuAction::Edit(LayoutEdit::Pin {
                    target: target.clone(),
                    target_path: app.link_target.clone(),
                    label: app.name.clone(),
                    page: self.page,
                }),
            ),
        }];
        if let Some(path) = &app.link_target {
            rows.push(MenuRow::new(
                self.text(OPEN_FILE_LOCATION),
                Some(&glyph_edit::FOLDER),
                MenuAction::Run(StartRun::OpenLocation {
                    path: path.clone(),
                    label: app.name.clone(),
                }),
            ));
        }
        // A packaged app (its id names its package: `family!app`) cannot run
        // as administrator.
        if !app.parsing_name.contains('!') {
            rows.push(MenuRow::new(
                self.text(RUN_AS_ADMINISTRATOR),
                Some(&glyph_set::SETTINGS),
                MenuAction::Run(StartRun::OpenElevated {
                    target,
                    label: app.name.clone(),
                    record: None,
                }),
            ));
        }
        rows
    }

    pub(in crate::ui::start) fn result_rows(&self, index: usize) -> Vec<MenuRow> {
        let Some(ResultLine::Entry(entry)) = self.lines.get(index) else {
            return Vec::new();
        };
        let Some(app) = &entry.app else {
            return Vec::new();
        };
        self.app_rows(&app.clone())
    }

    pub(in crate::ui::start) fn more_rows(&self) -> Vec<MenuRow> {
        let mut rows = Vec::new();
        if let Some(page) = self.page_address().filter(|_| self.layout.pages.len() > 1) {
            // Every tile the page holds goes with it, those in its groups too,
            // shown or not.
            let tiles = self.layout.pages.get(page.index).map_or(0, |shown| {
                let hidden: usize = shown
                    .items
                    .iter()
                    .map(|item| match item {
                        StartItem::Folder { hidden, .. } => *hidden,
                        _ => 0,
                    })
                    .sum();
                shown.tiles().count() + hidden
            });
            rows.push(MenuRow::new(
                self.text(DELETE_PAGE),
                Some(&glyph_edit::CLOSE),
                MenuAction::ConfirmEdit {
                    edit: LayoutEdit::DeletePage { page },
                    verb: self.text(VERB_DELETE).to_owned(),
                    question: self.catalog.count(DELETE_PAGE_QUESTION, tiles, []),
                },
            ));
        }
        rows.push(MenuRow::new(
            self.text(RESET_LAYOUT),
            Some(&glyph_set::RESTART),
            MenuAction::ConfirmEdit {
                edit: LayoutEdit::Reset,
                verb: self.text(VERB_RESET).to_owned(),
                question: self.text(RESET_LAYOUT_QUESTION).to_owned(),
            },
        ));
        let locked = self.arrange.layout_locked;
        let mut lock = MenuRow::new(
            self.text(LOCK_LAYOUT),
            Some(&glyph_set::LOCK),
            MenuAction::LockLayout(!locked),
        )
        .separated();
        lock.checked = locked;
        if self.arrange.lock_set_in_config {
            lock.action = None;
            lock.note = Some(self.text(SET_IN_START_SECTION).to_owned());
        }
        rows.push(lock);
        rows.extend(self.creation_rows(Some(self.page)));
        rows
    }
}
