//! Adding to a page from edit mode: the "+ Add" tile at the end of the page
//! offers an app (All apps, where each row pins), a file or a folder (the
//! system's Open dialog), a new group or label, and a new quick command or
//! routine, which lands on this page.

// -- Crate Imports --
use super::edit::{MenuAction, MenuRow};
use super::start_menu_copy::{ADD_APP, ADD_FILE, ADD_FOLDER, NEW_QUICK_COMMAND, NEW_ROUTINE};
use super::{Creation, PathKind, Start, StartAction, StartOutcome};
use crate::render::LogicalPoint;
use crate::ui::glyphs::{glyph_edit, glyph_set};

impl Start {
    /// The "+ Add" tile's rows.
    pub(super) fn add_tile_rows(&self) -> Vec<MenuRow> {
        let page = self.page;
        let pin = |kind| MenuAction::Request(StartAction::PinPath { kind, page });
        let mut rows = vec![
            MenuRow::new(
                self.text(ADD_APP),
                Some(&glyph_set::APPS),
                MenuAction::Activate(super::Target::AllAppsButton),
            ),
            MenuRow::new(
                self.text(ADD_FILE),
                Some(&glyph_set::PAGE),
                pin(PathKind::File),
            ),
            MenuRow::new(
                self.text(ADD_FOLDER),
                Some(&glyph_edit::FOLDER),
                pin(PathKind::Folder),
            ),
        ];
        rows.extend(self.make_rows(page, None));
        rows.extend(self.creation_rows(Some(page)));
        rows
    }

    /// "New quick command" and "New routine", landing on `page` when given.
    pub(super) fn creation_rows(&self, page: Option<usize>) -> Vec<MenuRow> {
        let create = |what| MenuAction::Request(StartAction::Create { what, page });
        vec![
            MenuRow::new(
                self.text(NEW_QUICK_COMMAND),
                Some(&glyph_set::BOLT),
                create(Creation::QuickCommand),
            )
            .separated(),
            MenuRow::new(
                self.text(NEW_ROUTINE),
                Some(&glyph_set::SEQUENCE),
                create(Creation::Routine),
            ),
        ]
    }

    /// Open the menu of the "+ Add" tile, under it.
    pub(super) fn open_add_menu(&mut self, target: super::Target) -> StartOutcome {
        let anchor = self.hits.iter().find(|(_, hit)| *hit == target).map_or(
            LogicalPoint { x: 0.0, y: 0.0 },
            |(bounds, _)| LogicalPoint {
                x: bounds.left,
                y: bounds.bottom,
            },
        );
        self.open_menu_on(Some(target), anchor)
    }
}
