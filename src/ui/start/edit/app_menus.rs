//! The menus that are not a tile's: the grid's (edit mode, a new page, and
//! in edit mode a new group or label on the cell right-clicked), an app's (pin or unpin it, add it to the side
//! panel, open its file's folder, run it as administrator),
//! for an All apps row or an app in the results, a routine's or quick
//! command's in the results (Run, Stop routine while it runs, its editor,
//! pinning, the side panel), the rows a routine's or quick command's tile
//! and side panel item share, and the toolbar's "..." (delete the page, reset
//! the layout, each asking first).

// -- Crate Imports --
use super::super::apps::{StartApp, pinned_place};
use super::super::catalog::{EntryRun, ResultLine};
use super::super::commands::{SideSlot, SideTarget};
use super::super::start_menu_copy::{
    ADD_A_PAGE, ADD_TO_SIDE, DELETE_PAGE, DELETE_PAGE_QUESTION, EDIT_COMMAND, EDIT_ROUTINE, LOCK_LAYOUT,
    OPEN_FILE_LOCATION, PIN_TO_START, REMOVE_FROM_SIDE, RESET_LAYOUT, RESET_LAYOUT_QUESTION, RUN,
    RUN_AS_ADMINISTRATOR, SET_IN_START_SECTION, STOP_ROUTINE, UNPIN_FROM_START, VERB_DELETE, VERB_RESET,
};
use super::super::flow::PITCH;
use super::super::{SideAction, SideChange, Start, StartAction, StartRun, Target};
use super::menu_row::{MenuAction, MenuRow};
use crate::config::{GRID_COLUMNS, LayoutEdit, SideSpot, TileTarget, ends_session};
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
            let geometry = self.geometry();
            let body = geometry.body;
            let cell = |offset: f32, last: u32| ((offset / PITCH).floor().max(0.0) as u32).min(last - 1);
            let at = (
                cell(anchor.x - body.left, GRID_COLUMNS),
                cell(anchor.y - body.top, geometry.rows),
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
            Some(address) => {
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
                    cell: None,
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
        rows.extend(self.side_row(&target, &app.name));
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
        if let EntryRun::Command(target) = &entry.run {
            let mut rows = self.record_rows(target, MenuAction::Activate(Target::Row(index)));
            rows.iter_mut().for_each(|row| row.separated = false);
            rows.push(match self.layout.tile_address(|tile| tile.target.as_ref() == Some(target)) {
                Some(address) => MenuRow::new(
                    self.text(UNPIN_FROM_START),
                    Some(&glyph_edit::CLOSE),
                    MenuAction::Edit(LayoutEdit::Remove { item: address }),
                ),
                None => {
                    let pin = LayoutEdit::Pin {
                        target: target.clone(),
                        target_path: None,
                        label: String::new(),
                        page: self.page,
                        cell: None,
                    };
                    MenuRow::new(self.text(PIN_TO_START), Some(&glyph_edit::PIN), MenuAction::Edit(pin))
                }
            });
            rows.extend(self.side_row(target, &entry.title));
            return rows;
        }
        let Some(app) = &entry.app else {
            return Vec::new();
        };
        self.app_rows(&app.clone())
    }

    /// A routine's or quick command's own rows: Run (what `run` does),
    /// Stop routine while it runs, and the way to its editor.
    pub(in crate::ui::start) fn record_rows(&self, target: &TileTarget, run: MenuAction) -> Vec<MenuRow> {
        let mut rows = vec![MenuRow::new(self.text(RUN), Some(&glyph_edit::EXTERNAL), run)];
        let runs = self.runs.progress.as_ref().is_some_and(|progress| {
            !progress.failed && !progress.stations.is_empty() && TileTarget::Routine(progress.routine.clone()) == *target
        });
        if runs {
            let stop = MenuAction::Request(StartAction::StopRoutine);
            rows.push(MenuRow::new(self.text(STOP_ROUTINE), Some(&glyph_edit::CLOSE), stop));
        }
        let edit = match target {
            TileTarget::Routine(_) => EDIT_ROUTINE,
            _ => EDIT_COMMAND,
        };
        let open = MenuAction::Request(StartAction::EditRecord(target.clone()));
        rows.push(MenuRow::new(self.text(edit), Some(&glyph_edit::PENCIL), open).separated());
        rows
    }

    /// Add to the side panel for what `target` runs, named `name`: a quick
    /// command or routine as itself, with Remove from the side panel when an
    /// item runs it; anything else copied in as a tile is, off when the
    /// panel shows it already. None for a launcher, an action that ends the
    /// session, or while `config.ini` sets the panel.
    pub(in crate::ui::start) fn side_row(&self, target: &TileTarget, name: &str) -> Option<MenuRow> {
        let session = matches!(target, TileTarget::Builtin(token) if ends_session(token));
        if self.runs.commands.side_locked || session || matches!(target, TileTarget::Launcher(_)) {
            return None;
        }
        let shown = SideTarget::Command(target.clone());
        let on_side = self.runs.commands.side_held.contains(target)
            || self.runs.commands.side.iter().any(|item| match item {
                SideSlot::Action(side) => *side == shown,
                SideSlot::Icons(entries) => entries.contains(&shown),
                SideSlot::Divider => false,
            });
        let add = match target {
            TileTarget::Command(_) | TileTarget::Routine(_) if on_side => {
                let remove = StartAction::Side(SideChange::Remove(target.clone()));
                return Some(MenuRow::new(self.text(REMOVE_FROM_SIDE), Some(&glyph_edit::CLOSE), MenuAction::Request(remove)));
            }
            TileTarget::Command(_) | TileTarget::Routine(_) => StartAction::Side(SideChange::Add(target.clone())),
            _ => {
                let spot = SideSpot::Between(self.runs.commands.side.len());
                StartAction::SidePanel(SideAction::Copy { target: target.clone(), name: name.to_owned(), spot })
            }
        };
        let add = (!on_side).then_some(MenuAction::Request(add));
        Some(MenuRow::maybe(self.text(ADD_TO_SIDE), Some(&glyph_edit::PLUS), add))
    }

    pub(in crate::ui::start) fn more_rows(&self) -> Vec<MenuRow> {
        let mut rows = Vec::new();
        let stored = self.page_address().filter(|_| self.layout.pages.len() > 1 && !self.page_only_visits());
        if let Some(page) = stored {
            let tiles = self.tiles_stored_on(page.index);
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
