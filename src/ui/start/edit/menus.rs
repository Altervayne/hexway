//! Context menus: a tile's, a tile in a folder's, a tab's, a tab panel's and
//! its "More tabs", the grid's, an app's (an All apps row or an app in the
//! results), a side panel item's, its "+N", its own and its "+ Add", and the
//! toolbar's "...". A menu opens at the pointer (or on the item, from the
//! keyboard), kept inside Start; its rows run at once, except a destructive
//! one, which expands into the inline confirm and runs only once that arms,
//! and one that opens a cascade beside it (`cascade`). The rows are each
//! item's own (`tile_menus`, `app_menus`, `panel_menus`, `side_menus`), an
//! app's led by its jump list well (`jump_lists`).

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::super::confirm::{Confirm, ConfirmAction, ConfirmPlace};
use super::super::start_menu_copy::{DONE_EDITING, EDIT_START};
use super::super::drag::Spot;
use super::super::{JumpAsk, Start, StartAction, StartOutcome, Target};
use super::NameSubject;
use super::cascade::{Cascade, MenuRest};
use super::menu_row::{MenuAction, MenuField, MenuRow};
use crate::render::LogicalPoint;
use crate::ui::glyphs::glyph_edit;

/// An open context menu.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::ui::start) struct ContextMenu {
    pub(in crate::ui::start) rows: Vec<MenuRow>,
    /// Where it opened, in Start's DIPs.
    pub(in crate::ui::start) anchor: LogicalPoint,
    pub(in crate::ui::start) selected: Option<usize>,
    /// The account's menu, and whether the keyboard opened it; `None` for
    /// any other.
    pub(in crate::ui::start) account: Option<bool>,
    /// The text field a field's menu opened on: its keys step over the rows
    /// that are off, and the field keeps its selection under it.
    pub(in crate::ui::start) field: Option<MenuField>,
    /// The cascade open beside it, and the row the pointer rests on.
    pub(in crate::ui::start) cascade: Option<Cascade>,
    pub(in crate::ui::start) rest: Option<MenuRest>,
    /// The control the keyboard's focus goes back to when it closes.
    pub(in crate::ui::start) opener: Option<Target>,
}

impl ContextMenu {
    /// A menu of `rows` at `anchor`, nothing selected.
    pub(in crate::ui::start) fn at(rows: Vec<MenuRow>, anchor: LogicalPoint) -> ContextMenu {
        ContextMenu {
            rows,
            anchor,
            selected: None,
            account: None,
            field: None,
            cascade: None,
            rest: None,
            opener: None,
        }
    }

    /// Whether it is the account's menu, which opens down from the side
    /// panel's head.
    pub(in crate::ui::start) fn is_account(&self) -> bool {
        self.account.is_some()
    }
}

impl Start {
    /// Open `rows` as a menu at `anchor`, on `field` when it is a field's.
    pub(in crate::ui::start) fn open_menu_for(
        &mut self,
        rows: Vec<MenuRow>,
        anchor: LogicalPoint,
        field: Option<MenuField>,
    ) -> StartOutcome {
        if rows.is_empty() {
            return StartOutcome::unchanged();
        }
        self.confirm = None;
        self.power_menu_open = false;
        self.panels.more_open = None;
        self.arrange.menu = Some(ContextMenu {
            field,
            ..ContextMenu::at(rows, anchor)
        });
        self.motion.menu_changed();
        StartOutcome::redraw(true)
    }

    fn open_menu(&mut self, rows: Vec<MenuRow>, anchor: LogicalPoint) -> StartOutcome {
        self.open_menu_for(rows, anchor, None)
    }

    /// The menu for what a secondary click at `anchor` lands on.
    pub(in crate::ui::start) fn open_menu_on(
        &mut self,
        target: Option<Target>,
        anchor: LogicalPoint,
    ) -> StartOutcome {
        let rows = match target {
            Some(Target::ContextRow(row)) => return self.open_item_choices(row, false, false),
            Some(Target::CascadeRow(row)) => return self.open_item_choices(row, true, false),
            Some(Target::Account) => return self.open_account_menu(false),
            Some(Target::Tile(index) | Target::Label(index)) => self.item_rows(Spot::page(index)),
            Some(Target::Inner(index, inner)) => self.item_rows(Spot { index, inner: Some(inner) }),
            Some(Target::Pill(index, tab)) => self.tab_rows(index, tab),
            Some(Target::MoreTabs(index)) => {
                let outcome = self.open_menu(self.more_tab_rows(index), anchor);
                self.panels.more_open = Some(index);
                self.motion.page_changed_in_place();
                return outcome;
            }
            Some(Target::NameField | Target::Query) => return self.open_text_menu(target, anchor),
            Some(Target::FolderItem(inner)) => self.folder_item_rows(inner),
            Some(Target::AppRow(index)) => match self.apps.apps.get(index) {
                Some(app) => self.app_rows(&app.clone()),
                None => Vec::new(),
            },
            Some(Target::Row(index)) => self.result_rows(index),
            Some(Target::More) => self.more_rows(),
            Some(Target::SideMore) => self.side_more_rows(),
            Some(side @ (Target::SideItem(_) | Target::SideIcon(..))) => self.side_item_rows(side),
            Some(Target::SidePanel | Target::Gear | Target::Power) => self.side_panel_rows(),
            Some(Target::SideAdd) => return self.open_side_add(false),
            Some(Target::AddTile) => self.add_tile_rows(),
            Some(Target::Grid) | None if !self.in_results() && self.arrange.all_apps.is_none() => {
                self.grid_rows(anchor)
            }
            _ => Vec::new(),
        };
        let (rows, read) = self.with_jump_well(target, rows);
        let mut outcome = self.open_menu(rows, anchor);
        if let Some(id) = read.filter(|_| self.arrange.menu.is_some()) {
            outcome.action = StartAction::Jump(JumpAsk::Read { id });
        }
        outcome
    }

    pub(in crate::ui::start) fn edit_mode_row(&self) -> MenuRow {
        if self.arrange.editing {
            MenuRow::new(
                self.text(DONE_EDITING),
                Some(&glyph_edit::CHECK),
                MenuAction::LeaveEdit,
            )
        } else {
            MenuRow::new(
                self.text(EDIT_START),
                Some(&glyph_edit::PENCIL),
                MenuAction::EnterEdit,
            )
        }
    }

    /// Run the menu row at `row`; `began` is when the input began. A row
    /// that opens a cascade opens it, from the keyboard on its first row.
    pub(in crate::ui::start) fn activate_menu_row(&mut self, row: usize, began: Instant) -> StartOutcome {
        let Some(menu) = &self.arrange.menu else {
            return StartOutcome::unchanged();
        };
        let Some(action) = menu.rows.get(row).and_then(|row| row.action.clone()) else {
            return StartOutcome::unchanged();
        };
        let asks = match &action {
            MenuAction::Cascade(_) => return self.open_cascade(row, self.enter_down),
            MenuAction::ConfirmEdit { edit, verb, question } => {
                Some((ConfirmAction::Edit(edit.clone()), verb.clone(), question.clone()))
            }
            MenuAction::ConfirmQuick { action, verb, question } => {
                Some((ConfirmAction::Quick(*action), verb.clone(), question.clone()))
            }
            _ => None,
        };
        if let Some((asked, verb, question)) = asks {
            if matches!(&self.confirm, Some(confirm) if confirm.place == ConfirmPlace::Context(row)) {
                return self.accept_confirm(began);
            }
            let place = ConfirmPlace::Context(row);
            self.confirm = Some(match asked {
                ConfirmAction::Quick(_) if !self.enter_down => {
                    Confirm::open_under_pointer(asked, &verb, &question, place, self.double_click)
                }
                _ => Confirm::open(asked, &verb, &question, place, self.enter_down),
            });
            self.motion.menu_repaint();
            return StartOutcome {
                redraw: true,
                action: StartAction::None,
                deadline: self.deadline(),
            };
        }
        self.run_menu_action(action, began)
    }

    /// Close the open menu and do what one of its rows, or its cascade's,
    /// does.
    pub(in crate::ui::start) fn run_menu_action(&mut self, action: MenuAction, began: Instant) -> StartOutcome {
        let menu = self.arrange.menu.take();
        let field = menu.as_ref().and_then(|menu| menu.field);
        let anchor = menu.map(|menu| menu.anchor);
        self.confirm = None;
        self.motion.menu_changed();
        match action {
            MenuAction::Text(command) => match field {
                Some(field) => self.field_menu_command(field, command),
                None => StartOutcome::unchanged(),
            },
            MenuAction::Activate(target) => self.activate_target(target, began),
            MenuAction::OpenGroup(spot) => {
                self.open_folder_at(spot.index, spot.inner);
                StartOutcome::redraw(true)
            }
            MenuAction::Edit(edit) => {
                self.follow_moved_tab(&edit);
                self.note_full_width(&edit);
                StartOutcome::action(StartAction::Edit(edit))
            }
            MenuAction::Rename(subject) => {
                if let NameSubject::Item(address) = &subject {
                    if address.folder_index.is_some() && self.arrange.folder.is_none() {
                        self.open_folder_at(address.index, address.tab.map(|spot| spot.index));
                    }
                }
                self.begin_rename(subject);
                StartOutcome::redraw(true)
            }
            MenuAction::Run(run) => StartOutcome::action(StartAction::Run(run)),
            MenuAction::Picture { spot, folder_index } => self.open_picker(spot, folder_index),
            MenuAction::EnterEdit => self.enter_edit_mode(),
            MenuAction::LeaveEdit => self.leave_edit_mode(),
            MenuAction::LockLayout(locked) => {
                self.arrange.layout_locked = locked;
                StartOutcome::action(StartAction::LockLayout(locked))
            }
            MenuAction::ConfirmEdit { .. } | MenuAction::ConfirmQuick { .. } | MenuAction::Cascade(_) => {
                StartOutcome::unchanged()
            }
            MenuAction::Request(action) => StartOutcome::action(action),
            MenuAction::Account(account_row) => self.activate_account_row(account_row),
            MenuAction::Side { edit, landing } => self.send_side_edit(edit, landing),
            MenuAction::ItemMenu(target) => {
                let anchor = anchor.unwrap_or(LogicalPoint { x: 0.0, y: 0.0 });
                self.open_menu_on(Some(target), anchor)
            }
        }
    }
}
