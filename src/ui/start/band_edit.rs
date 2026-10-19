//! Changing the Quickbar and adding to a page from edit mode. A chip's
//! remove glyph takes it off; the "+" chip after the last offers the chips
//! the Quickbar could take and an app, file or folder put on it through a
//! quick command made behind the scenes. The "+ Add" tile at the end of the
//! page offers an app (All apps, where each row pins), a file or a folder
//! (the system's Open dialog), a new group or label, and a new quick command
//! or routine, which lands on this page. While `config.ini` sets the Quickbar it only shows.

// -- Crate Imports --
use super::edit::{MenuAction, MenuRow};
use super::start_menu_copy::{
    ADD_APP, ADD_APP_OR_FILE, ADD_FILE, ADD_FOLDER, NEW_QUICK_COMMAND, NEW_ROUTINE,
};
use super::{BandItem, Creation, PathKind, QuickbarChange, Start, StartAction, StartOutcome};
use crate::render::LogicalPoint;
use crate::ui::glyphs::{glyph_edit, glyph_set};

impl Start {
    /// Whether edit mode may change the Quickbar.
    pub(super) fn band_editable(&self) -> bool {
        self.arrange.editing && !self.runs.commands.band_locked
    }

    /// A chip's remove glyph: take the chip at `index` off the Quickbar.
    pub(super) fn remove_chip(&mut self, index: usize) -> StartOutcome {
        let entry = self.band_chips().get(index).map(|chip| chip.entry);
        match entry.filter(|_| self.band_editable()) {
            Some(entry) => {
                StartOutcome::action(StartAction::Quickbar(QuickbarChange::Remove { entry }))
            }
            None => StartOutcome::unchanged(),
        }
    }

    /// The "+" chip's rows: the chips the Quickbar could take, then an app,
    /// a file or a folder.
    pub(super) fn band_add_rows(&self) -> Vec<MenuRow> {
        if !self.band_editable() {
            return Vec::new();
        }
        let mut rows: Vec<MenuRow> = self
            .runs
            .commands
            .band_offers
            .iter()
            .filter_map(|offer| {
                let (label, glyph, off) = match &offer.item {
                    BandItem::Action { label, action } => {
                        (label.clone(), super::catalog::action_glyph(*action), self.action_off(*action))
                    }
                    BandItem::Command(target) => {
                        let command = self.runs.commands.find(target)?;
                        (command.name.clone(), command.kind.glyph(), false)
                    }
                };
                let change = QuickbarChange::Add(offer.entry.clone());
                let action = MenuAction::Request(StartAction::Quickbar(change));
                let row = MenuRow::new(&label, Some(glyph), action);
                // An action a policy turns off stays offered, off, saying why.
                Some(match off {
                    true => MenuRow {
                        action: None,
                        note: Some(self.text(super::account::account_words::off_note(super::account::OffReason::TurnedOff)).to_owned()),
                        ..row
                    },
                    false => row,
                })
            })
            .collect();
        for (index, (label, glyph, kind)) in [
            (ADD_APP_OR_FILE, &glyph_set::PAGE, PathKind::File),
            (ADD_FOLDER, &glyph_edit::FOLDER, PathKind::Folder),
        ]
        .into_iter()
        .enumerate()
        {
            let change = QuickbarChange::AddPath(kind);
            let row = MenuRow::new(
                self.text(label),
                Some(glyph),
                MenuAction::Request(StartAction::Quickbar(change)),
            );
            rows.push(if index == 0 && !rows.is_empty() {
                row.separated()
            } else {
                row
            });
        }
        rows
    }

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

    /// Open the menu of the "+" chip or the "+ Add" tile, under it.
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
