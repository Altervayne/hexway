//! What a click on an arranging control does: the header's pencil and its
//! All apps button, All apps' own controls and rows, a tile's remove button,
//! edit mode's toolbar, the open folder's tiles, name and dimmed page, a
//! context menu's rows, the footer line's Undo, and the empty page's buttons;
//! and Ctrl+click picking a tile.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::super::{Start, StartAction, StartOutcome, StartRun, Target};
use super::NameSubject;
use crate::config::{LayoutEdit, StartItem};
use crate::render::LogicalPoint;

impl Start {
    /// What a click or Enter on an arranging control does.
    pub(in crate::ui::start) fn activate_arrange_target(
        &mut self,
        target: Target,
        began: Instant,
    ) -> StartOutcome {
        match target {
            Target::EditButton | Target::EmptyEdit => self.enter_edit_mode(),
            Target::AllAppsButton | Target::EmptyAllApps => self.open_all_apps(),
            Target::PinnedButton => self.close_all_apps(),
            Target::LettersButton => match self.arrange.all_apps.as_mut() {
                Some(view) => {
                    view.letters = !view.letters;
                    StartOutcome::redraw(true)
                }
                None => StartOutcome::unchanged(),
            },
            Target::Letter(letter) if self.has_letter(letter) => self.jump_to_letter(letter),
            Target::AppRow(index) => match self.apps.apps.get(index) {
                Some(app) => StartOutcome::action(StartAction::Run(StartRun::Open {
                    target: app.target(),
                    label: app.name.clone(),
                    record: None,
                })),
                None => StartOutcome::unchanged(),
            },
            Target::RemoveBadge(index) => {
                self.focus = Some(Target::Tile(index));
                self.edit_key(super::super::StartKey::Delete, Default::default())
                    .unwrap_or_else(StartOutcome::unchanged)
            }
            Target::PageName => match self.page_address() {
                Some(page) => {
                    self.begin_rename(NameSubject::Page(page));
                    StartOutcome::redraw(true)
                }
                None => StartOutcome::unchanged(),
            },
            Target::AddPage => StartOutcome::action(StartAction::Edit(LayoutEdit::AddPage)),
            Target::Undo => {
                self.arrange.footer = None;
                StartOutcome::action(StartAction::Undo)
            }
            Target::FooterChip => {
                let redo = self
                    .arrange
                    .footer
                    .take()
                    .is_some_and(|line| line.offers_redo);
                StartOutcome::action(if redo {
                    StartAction::Redo
                } else {
                    StartAction::Undo
                })
            }
            Target::MakeGroup => {
                let picked: Vec<_> = self
                    .arrange
                    .selection
                    .iter()
                    .filter_map(|picked| self.address_of(*picked, None))
                    .collect();
                if picked.len() < 2 {
                    return StartOutcome::unchanged();
                }
                StartOutcome::action(StartAction::Edit(LayoutEdit::FolderFromSelection { items: picked }))
            }
            Target::RetrySave => {
                self.arrange.save_failed = false;
                StartOutcome::action(StartAction::RetrySave)
            }
            Target::Redo => StartOutcome::action(StartAction::Redo),
            Target::More => {
                let anchor = self
                    .hits
                    .iter()
                    .find(|(_, hit)| *hit == Target::More)
                    .map_or(LogicalPoint { x: 0.0, y: 0.0 }, |(bounds, _)| {
                        LogicalPoint {
                            x: bounds.left,
                            y: bounds.bottom,
                        }
                    });
                self.open_menu_on(Some(Target::More), anchor)
            }
            Target::Done => self.leave_edit_mode(),
            Target::FolderItem(inner) => {
                if self.arrange.editing {
                    self.focus = Some(target);
                    self.motion.overlay_changed(false);
                    return StartOutcome::redraw(true);
                }
                let tile = match self.open_folder_item() {
                    Some(StartItem::Folder { tiles, .. }) => tiles.get(inner).cloned(),
                    _ => None,
                };
                match tile {
                    Some(tile) => self.activate_tile(&tile),
                    None => StartOutcome::unchanged(),
                }
            }
            Target::FolderName => match self
                .arrange
                .folder
                .and_then(|open| self.address_of(open.index, None))
            {
                Some(folder) => {
                    self.begin_rename(NameSubject::Item(folder));
                    StartOutcome::redraw(true)
                }
                None => StartOutcome::unchanged(),
            },
            Target::Scrim => self.close_folder(),
            Target::ContextRow(row) => self.activate_menu_row(row, began),
            _ => StartOutcome::unchanged(),
        }
    }

    /// Ctrl+click in edit mode: pick a tile, or put it back. Only tiles are
    /// picked: picks become a group.
    pub(in crate::ui::start) fn toggle_pick(&mut self, target: Target) -> StartOutcome {
        let Target::Tile(index) = target else {
            return StartOutcome::unchanged();
        };
        if !matches!(self.current_items().get(index), Some(StartItem::Tile(_))) {
            return StartOutcome::unchanged();
        }
        match self
            .arrange
            .selection
            .iter()
            .position(|picked| *picked == index)
        {
            Some(at) => {
                self.arrange.selection.remove(at);
            }
            None => self.arrange.selection.push(index),
        }
        self.motion.page_changed_in_place();
        StartOutcome::redraw(true)
    }
}
