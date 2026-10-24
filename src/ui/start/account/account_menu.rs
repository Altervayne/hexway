//! The account's menu: Start's context menu, opened down from the side
//! panel's head with its left edge on the head's. The identity rows come first (the two
//! "Use my Windows" rows only while the person's own is set), then Windows
//! account settings, then the session actions, Sign out last behind the
//! inline confirm. A row Windows does not allow stays, off, with its reason;
//! one `config.ini` fixes says so. Opened by the keyboard its first row is
//! selected; Esc takes an open confirm first, then the menu, and the focus
//! goes back to the account.

// -- Crate Imports --
use super::OffReason;
use super::account_words::{
    ACCOUNT_SETTINGS, CHANGE_NAME, CHANGE_PICTURE, LOCK, PICTURE_MISSING, SIGN_OUT, SIGN_OUT_QUESTION,
    SWITCH_USER, USE_WINDOWS_NAME, USE_WINDOWS_PICTURE, off_note,
};
use crate::render::{Glyph, LogicalPoint};
use crate::ui::glyphs::{account_glyphs, glyph_edit, glyph_set};
use crate::ui::start::confirm::ConfirmPlace;
use crate::ui::start::edit::{ContextMenu, MenuAction, MenuRow};
use crate::ui::start::side_panel::{HEAD_BOTTOM, INNER_LEFT};
use crate::ui::start::start_menu_copy::SET_IN_LAUNCHER;
use crate::ui::start::{Start, StartAction, StartOutcome, StartRun, Target};
use crate::ui::widget::QuickAction;

/// What a row of the account's menu does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui::start) enum AccountRow {
    ChangeName,
    UseWindowsName,
    ChangePicture,
    UseWindowsPicture,
    Settings,
    SwitchUser,
    Lock,
}

/// The section a row `config.ini` fixes names.
const SECTION: &str = "[account]";

impl Start {
    /// The menu's rows, in order.
    pub(in crate::ui::start) fn account_rows(&self) -> Vec<MenuRow> {
        let view = &self.account.view;
        let locked = self.catalog.fill(SET_IN_LAUNCHER, [SECTION]);
        let row = |label, glyph: &'static Glyph, action| MenuRow::new(self.text(label), Some(glyph), action);
        let fixed = |row: MenuRow, locked_here: bool| match locked_here {
            true => MenuRow {
                action: None,
                note: Some(locked.clone()),
                ..row
            },
            false => row,
        };
        let off = |row: MenuRow, reason: Option<OffReason>| match reason {
            Some(reason) => MenuRow {
                action: None,
                note: Some(self.text(off_note(reason)).to_owned()),
                ..row
            },
            None => row,
        };
        let account = |row: AccountRow| MenuAction::Account(row);
        let mut rows = vec![fixed(row(CHANGE_NAME, &glyph_edit::PENCIL, account(AccountRow::ChangeName)), view.name_locked)];
        if view.alias.is_some() {
            let undo = row(USE_WINDOWS_NAME, &glyph_edit::UNDO, account(AccountRow::UseWindowsName));
            rows.push(fixed(undo, view.name_locked));
        }
        let mut picture = fixed(row(CHANGE_PICTURE, &glyph_set::PERSON, account(AccountRow::ChangePicture)), view.picture_locked);
        if picture.note.is_none() && view.own_picture() && self.account.picture_missing {
            picture.note = Some(self.text(PICTURE_MISSING).to_owned());
        }
        rows.push(picture);
        if view.own_picture() {
            let undo = row(USE_WINDOWS_PICTURE, &glyph_edit::UNDO, account(AccountRow::UseWindowsPicture));
            rows.push(fixed(undo, view.picture_locked));
        }
        rows.push(row(ACCOUNT_SETTINGS, &glyph_edit::EXTERNAL, account(AccountRow::Settings)).separated());
        let sessions = view.sessions;
        let switch = row(SWITCH_USER, &account_glyphs::SWITCH_USER, account(AccountRow::SwitchUser));
        rows.push(off(switch.separated(), sessions.switch_user));
        rows.push(off(row(LOCK, &glyph_set::LOCK, account(AccountRow::Lock)), sessions.lock));
        let sign_out = MenuAction::ConfirmQuick {
            action: QuickAction::SignOut,
            verb: self.text(SIGN_OUT).to_owned(),
            question: self.text(SIGN_OUT_QUESTION).to_owned(),
        };
        rows.push(off(row(SIGN_OUT, &glyph_set::SIGN_OUT, sign_out), sessions.sign_out));
        rows
    }

    /// Open the menu down from the side panel's head; by the keyboard, its
    /// first row is selected.
    pub(in crate::ui::start) fn open_account_menu(&mut self, by_keyboard: bool) -> StartOutcome {
        if self.picker.open.is_some() {
            return StartOutcome::unchanged();
        }
        self.power_menu_open = false;
        self.confirm = None;
        self.account.tip = None;
        let side = self.geometry().side;
        let anchor = LogicalPoint {
            x: side.left + INNER_LEFT,
            y: HEAD_BOTTOM + 4.0,
        };
        self.arrange.menu = Some(ContextMenu {
            selected: by_keyboard.then_some(0),
            account: Some(by_keyboard),
            ..ContextMenu::at(self.account_rows(), anchor)
        });
        self.menu_enter_held = by_keyboard && self.enter_down;
        self.motion.menu_changed();
        StartOutcome::redraw(true)
    }

    /// A click on the account: its menu opens, or closes when open.
    pub(in crate::ui::start) fn toggle_account_menu(&mut self) -> StartOutcome {
        self.focus = None;
        if self.arrange.menu.as_ref().is_some_and(ContextMenu::is_account) {
            self.close_menu();
            return StartOutcome::redraw(true);
        }
        self.open_account_menu(false)
    }

    /// The rows again after the account changed, the selection kept in
    /// place. A confirm open on a row that changed goes: its row may now
    /// run something else.
    pub(in crate::ui::start) fn refresh_account_menu(&mut self) {
        let rows = self.account_rows();
        if let Some(menu) = self.arrange.menu.as_mut().filter(|menu| menu.is_account()) {
            if menu.rows == rows {
                return;
            }
            menu.selected = menu.selected.map(|selected| selected.min(rows.len().saturating_sub(1)));
            menu.rows = rows;
            if matches!(&self.confirm, Some(confirm) if matches!(confirm.place, ConfirmPlace::Context(_))) {
                self.confirm = None;
            }
        }
    }

    /// Run a row: the identity rows open their field or picker, or go back
    /// to the Windows account's; the rest ask the application.
    pub(in crate::ui::start) fn activate_account_row(&mut self, row: AccountRow) -> StartOutcome {
        let quick = |action| StartOutcome::action(StartAction::Run(StartRun::Quick(action)));
        match row {
            AccountRow::ChangeName => {
                let by_keyboard = self.enter_down;
                self.begin_account_name(by_keyboard);
                StartOutcome::redraw(true)
            }
            AccountRow::UseWindowsName => {
                self.focus = Some(Target::Account);
                StartOutcome::action(StartAction::AccountName(None))
            }
            AccountRow::ChangePicture => self.open_account_picker(),
            AccountRow::UseWindowsPicture => {
                self.focus = Some(Target::Account);
                StartOutcome::action(StartAction::AccountPicture {
                    picture: None,
                    picked: false,
                })
            }
            AccountRow::Settings => quick(QuickAction::AccountSettings),
            AccountRow::SwitchUser => quick(QuickAction::SwitchUser),
            AccountRow::Lock => quick(QuickAction::Lock),
        }
    }

    /// Esc on an open menu: an open cascade closes alone; the account's menu
    /// gives up its confirm first, then closes with the focus back on the
    /// account, as any menu gives it back to what opened it. `None` when no
    /// menu is open.
    pub(in crate::ui::start) fn escape_menu(&mut self) -> Option<StartOutcome> {
        let menu = self.arrange.menu.as_ref()?;
        let (account, opener) = (menu.is_account(), menu.opener);
        if self.return_from_cascade() {
            return Some(StartOutcome::redraw(true));
        }
        let confirming = matches!(&self.confirm, Some(confirm) if matches!(confirm.place, ConfirmPlace::Context(_)));
        if account && confirming {
            self.confirm = None;
            self.motion.menu_repaint();
            return Some(StartOutcome::redraw(true));
        }
        self.close_menu();
        if account {
            self.focus = Some(Target::Account);
        }
        if let Some(opener) = opener {
            self.focus = Some(opener);
        }
        Some(StartOutcome::redraw(true))
    }
}
