//! Context menus: a tile's, a tile in a folder's, the grid's, an app's (an
//! All apps row or an app in the results), and the toolbar's "...". A menu
//! opens at the pointer (or on the item, from the keyboard), kept inside
//! Start; its rows run at once, except a destructive one, which expands into
//! the inline confirm and runs only once that arms. The rows are
//! each item's own (`tile_menus`, `app_menus`).

// -- Crate Imports --
use super::super::confirm::{Confirm, ConfirmAction, ConfirmPlace};
use super::super::start_menu_copy::{DONE_EDITING, EDIT_START};
use super::super::{Start, StartAction, StartOutcome, StartRun, Target};
use super::NameSubject;
use crate::config::LayoutEdit;
use crate::render::{Glyph, LogicalPoint};
use crate::ui::glyphs::glyph_edit;

/// What a menu row does.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::ui::start) enum MenuAction {
    /// What a click on that control does.
    Activate(Target),
    Edit(LayoutEdit),
    /// A change that cannot be taken back with one click: it asks first.
    ConfirmEdit {
        edit: LayoutEdit,
        verb: String,
        question: String,
    },
    Rename(NameSubject),
    Run(StartRun),
    /// The image picker for a tile: on the page, or in the open folder.
    Picture {
        index: usize,
        folder_index: Option<usize>,
    },
    EnterEdit,
    LeaveEdit,
    /// Turn Lock Start layout on or off.
    LockLayout(bool),
    /// Hand the application this action as it is.
    Request(StartAction),
    /// One of the account menu's rows.
    Account(super::super::account::AccountRow),
    /// An action that ends the session: it asks first, armed after the
    /// double-click time when a click opened it.
    ConfirmQuick {
        action: crate::ui::widget::QuickAction,
        verb: String,
        question: String,
    },
}

/// One row: its label and glyph, what it does (`None`: shown, but off), a
/// line saying why when it is off, a check, and a separator above it.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::ui::start) struct MenuRow {
    pub(in crate::ui::start) label: String,
    pub(in crate::ui::start) glyph: Option<&'static Glyph>,
    pub(in crate::ui::start) action: Option<MenuAction>,
    pub(in crate::ui::start) note: Option<String>,
    pub(in crate::ui::start) checked: bool,
    pub(in crate::ui::start) separated: bool,
}

impl MenuRow {
    pub(in crate::ui::start) fn new(
        label: &str,
        glyph: Option<&'static Glyph>,
        action: MenuAction,
    ) -> MenuRow {
        MenuRow {
            label: label.to_owned(),
            glyph,
            action: Some(action),
            note: None,
            checked: false,
            separated: false,
        }
    }

    pub(in crate::ui::start) fn separated(self) -> MenuRow {
        MenuRow {
            separated: true,
            ..self
        }
    }
}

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
}

impl ContextMenu {
    /// Whether it is the account's menu, which opens upward above the footer.
    pub(in crate::ui::start) fn is_account(&self) -> bool {
        self.account.is_some()
    }
}

impl Start {
    /// Open `rows` as a menu at `anchor`.
    fn open_menu(&mut self, rows: Vec<MenuRow>, anchor: LogicalPoint) -> StartOutcome {
        if rows.is_empty() {
            return StartOutcome::unchanged();
        }
        self.confirm = None;
        self.power_menu_open = false;
        self.arrange.menu = Some(ContextMenu {
            rows,
            anchor,
            selected: None,
            account: None,
        });
        self.motion.menu_changed();
        StartOutcome::redraw(true)
    }

    /// The menu for what a secondary click at `anchor` lands on.
    pub(in crate::ui::start) fn open_menu_on(
        &mut self,
        target: Option<Target>,
        anchor: LogicalPoint,
    ) -> StartOutcome {
        let rows = match target {
            Some(Target::Account) => return self.open_account_menu(false),
            Some(Target::Tile(index)) => self.tile_rows(index),
            Some(Target::FolderItem(inner)) => self.folder_item_rows(inner),
            Some(Target::AppRow(index)) => match self.apps.apps.get(index) {
                Some(app) => self.app_rows(&app.clone()),
                None => Vec::new(),
            },
            Some(Target::Row(index)) => self.result_rows(index),
            Some(Target::More) => self.more_rows(),
            Some(Target::ChipMore) => self.band_more_rows(),
            Some(Target::ChipAdd) => self.band_add_rows(),
            Some(Target::AddTile) => self.add_tile_rows(),
            Some(Target::Grid) | None if !self.in_results() && self.arrange.all_apps.is_none() => {
                self.grid_rows()
            }
            _ => Vec::new(),
        };
        self.open_menu(rows, anchor)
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

    /// Run the menu row at `row`; `began` is when the input began.
    pub(in crate::ui::start) fn activate_menu_row(
        &mut self,
        row: usize,
        began: std::time::Instant,
    ) -> StartOutcome {
        let Some(menu) = &self.arrange.menu else {
            return StartOutcome::unchanged();
        };
        let Some(action) = menu.rows.get(row).and_then(|row| row.action.clone()) else {
            return StartOutcome::unchanged();
        };
        let asks = match &action {
            MenuAction::ConfirmEdit { edit, verb, question } => {
                Some((ConfirmAction::Edit(edit.clone()), verb.clone(), question.clone()))
            }
            MenuAction::ConfirmQuick { action, verb, question } => {
                Some((ConfirmAction::Quick(*action), verb.clone(), question.clone()))
            }
            _ => None,
        };
        if let Some((asked, verb, question)) = asks {
            if matches!(&self.confirm, Some(confirm) if confirm.place == ConfirmPlace::Context(row))
            {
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
        self.arrange.menu = None;
        self.confirm = None;
        self.motion.menu_changed();
        match action {
            MenuAction::Activate(target) => self.activate_target(target, began),
            MenuAction::Edit(edit) => StartOutcome::action(StartAction::Edit(edit)),
            MenuAction::Rename(subject) => {
                if let NameSubject::Item(address) = &subject {
                    if address.folder_index.is_some() && self.arrange.folder.is_none() {
                        self.open_folder(address.index);
                    }
                }
                self.begin_rename(subject);
                StartOutcome::redraw(true)
            }
            MenuAction::Run(run) => StartOutcome::action(StartAction::Run(run)),
            MenuAction::Picture {
                index,
                folder_index,
            } => self.open_picker(index, folder_index),
            MenuAction::EnterEdit => self.enter_edit_mode(),
            MenuAction::LeaveEdit => self.leave_edit_mode(),
            MenuAction::LockLayout(locked) => {
                self.arrange.layout_locked = locked;
                StartOutcome::action(StartAction::LockLayout(locked))
            }
            MenuAction::ConfirmEdit { .. } | MenuAction::ConfirmQuick { .. } => StartOutcome::unchanged(),
            MenuAction::Request(action) => StartOutcome::action(action),
            MenuAction::Account(account_row) => self.activate_account_row(account_row),
        }
    }

    /// A key while a menu is open: Up and Down move, Enter runs, anything
    /// else does nothing.
    pub(in crate::ui::start) fn menu_key(&mut self, key: super::super::StartKey) -> StartOutcome {
        use super::super::StartKey;
        if key == StartKey::Enter && self.menu_enter_held {
            return StartOutcome::unchanged();
        }
        let Some(menu) = self.arrange.menu.as_mut() else {
            return StartOutcome::unchanged();
        };
        let count = menu.rows.len();
        match key {
            StartKey::Up | StartKey::Down => {
                let step: isize = if key == StartKey::Up { -1 } else { 1 };
                let next = match menu.selected {
                    Some(current) => {
                        (current as isize + step).clamp(0, count as isize - 1) as usize
                    }
                    None if step > 0 => 0,
                    None => count - 1,
                };
                menu.selected = Some(next);
                self.motion.menu_repaint();
                StartOutcome::redraw(true)
            }
            StartKey::Enter => match menu.selected {
                Some(row) => self.activate_menu_row(row, std::time::Instant::now()),
                None => StartOutcome::unchanged(),
            },
            _ => StartOutcome::unchanged(),
        }
    }

    /// Close the open menu.
    pub(in crate::ui::start) fn close_menu(&mut self) -> bool {
        let closed = self.arrange.menu.take().is_some();
        if closed {
            if matches!(&self.confirm, Some(confirm) if matches!(confirm.place, ConfirmPlace::Context(_)))
            {
                self.confirm = None;
            }
            self.motion.menu_changed();
        }
        closed
    }
}
