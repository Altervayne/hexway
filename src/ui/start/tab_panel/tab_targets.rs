//! What a click or Enter on a tab panel's controls does: a pill shows its
//! tab, and in edit mode the shown tab's pill opens its name; "More tabs"
//! lists every tab; "+" makes a new tab; the grip takes the focus to the
//! panel; an item in the shown tab does what it does on the page, and its
//! remove button takes it away as the page's does.

// -- Crate Imports --
use super::super::{Start, StartAction, StartKey, StartOutcome, Target};
use crate::config::{LayoutEdit, StartItem};
use crate::render::LogicalPoint;
use crate::ui::start::edit::NameSubject;

impl Start {
    /// A click or Enter on a tab panel's control.
    pub(in crate::ui::start) fn activate_panel_target(&mut self, target: Target) -> StartOutcome {
        match target {
            Target::Pill(index, tab) => {
                if self.arrange.editing {
                    self.focus = Some(target);
                    self.motion.page_changed_in_place();
                }
                if self.arrange.editing && self.shown_tab(index) == Some(tab) {
                    if let Some(address) = self.tab_address(index, tab) {
                        self.begin_rename(NameSubject::Tab(address));
                    }
                    return StartOutcome::redraw(true);
                }
                StartOutcome::redraw(self.show_tab(index, tab))
            }
            Target::MoreTabs(index) => {
                let more = self.strip_of(index).and_then(|strip| strip.more.as_ref()).map(|(rect, _)| *rect);
                let anchor = more.map_or(LogicalPoint { x: 0.0, y: 0.0 }, |rect| LogicalPoint {
                    x: rect.left,
                    y: rect.bottom,
                });
                self.open_menu_on(Some(target), anchor)
            }
            Target::AddTab(index) => match self.address_of(index, None) {
                Some(panel) => StartOutcome::action(StartAction::Edit(LayoutEdit::AddTab { panel })),
                None => StartOutcome::unchanged(),
            },
            Target::Grip(index) => {
                self.focus = Some(Target::Tile(index));
                self.motion.page_changed_in_place();
                StartOutcome::redraw(true)
            }
            Target::Inner(index, inner) => match self.inner_items(index).0.get(inner) {
                _ if self.arrange.editing => {
                    self.focus = Some(target);
                    self.motion.page_changed_in_place();
                    StartOutcome::redraw(true)
                }
                Some(StartItem::Tile(tile)) => {
                    let tile = tile.clone();
                    self.activate_tile(&tile)
                }
                Some(StartItem::Folder { .. }) if self.arrange.folder.is_some() => self.close_folder(),
                Some(StartItem::Folder { .. }) => {
                    self.open_folder_at(index, Some(inner));
                    StartOutcome::redraw(true)
                }
                Some(StartItem::Label(_) | StartItem::Panel(_)) | None => StartOutcome::unchanged(),
            },
            Target::InnerRemove(index, inner) => {
                self.focus = Some(Target::Inner(index, inner));
                self.edit_key(StartKey::Delete, Default::default())
                    .unwrap_or_else(StartOutcome::unchanged)
            }
            _ => StartOutcome::unchanged(),
        }
    }
}
