//! Hexway's own menu for a tray icon, on Shift+right-click (a plain right
//! click stays the app's): "Show on the bar" or "Move to hidden icons", "Use
//! the default" on one of Windows' own icons the person brought back, then
//! "Tray settings...". A move is the person's act, so it writes the icon's
//! record, and the records it needs to land where it was put, as one step of
//! the bar's history; the chip says what moved, by the icon's name, with
//! Undo. A version 4 icon that draws its own popup is told when the pointer
//! rests on it and leaves, in place of Hexway's card.

// -- Crate Imports --
use super::super::AppState;
use super::cell_id;
use super::tray_view::identity_of;
use crate::app::windows::menu_capture::MenuCapture;
use crate::config::{TrayIdentity, TrayPlace, tray_move_operations};
use crate::locale::TextKey;
use crate::platform::WindowHandle;
use crate::render::{LogicalPoint, LogicalRect};
use crate::tray::{TrayGesture, join_place, place_move};
use crate::ui::copy::{
    Phrase, TRAY_MOVE_HIDDEN, TRAY_MOVED_TO_BAR, TRAY_MOVED_TO_HIDDEN, TRAY_SETTINGS, TRAY_SHOW_ON_BAR, TRAY_USE_DEFAULT,
};
use crate::ui::{CardTarget, FlyoutKind, FlyoutRow, MenuAction, WindowButtonHit, WindowFlyout};

/// What the tray icon's menu opens for: no window button.
const TRAY_MENU_KEY: u64 = 0x5452_4159_4D45_4E55;
const TRAY_MENU_HIT: WindowButtonHit = WindowButtonHit::Slot(TRAY_MENU_KEY);
/// The step a move makes in the bar's history.
const STEP_TRAY_MOVED: TextKey = TextKey::new("settings.step.tray_moved");

impl AppState {
    /// Open Hexway's menu for the tray icon `id` on `bar`, at `at` in the
    /// bar's DIPs.
    pub(super) fn open_tray_icon_menu(&mut self, bar: WindowHandle, at: LogicalPoint, id: u64) {
        let catalog = self.catalog();
        let on_bar = self.bar_for(bar).is_some_and(|instance| instance.bar.tray_shown().on_bar.iter().any(|cell| cell.id == id));
        let (action, label) = if on_bar { (MenuAction::TrayMoveHidden, TRAY_MOVE_HIDDEN) } else { (MenuAction::TrayShowOnBar, TRAY_SHOW_ON_BAR) };
        let row = |action, label: TextKey, separated| FlyoutRow::Action {
            action,
            label: catalog.text(label).to_owned(),
            note: None,
            separated,
            confirm: None,
            access: None,
        };
        let mut rows = vec![row(action, label, false)];
        if self.tray_brought_back(id) {
            rows.push(row(MenuAction::TrayUseDefault, TRAY_USE_DEFAULT, false));
        }
        rows.push(row(MenuAction::TraySettings, TRAY_SETTINGS, true));
        let style = self.settings.effective.look.start_style;
        let flyout = WindowFlyout::new(FlyoutKind::BarMenu, rows, style, None, catalog);
        self.tray.menu_for = Some(id);
        self.flyout.captured = MenuCapture::default();
        self.flyout.anchor = Some(LogicalRect { left: at.x, top: at.y, right: at.x, bottom: at.y });
        self.open_flyout(bar, TRAY_MENU_HIT, flyout, None);
    }

    /// Run a choice from the tray icon's menu. Returns whether it was one.
    pub(in crate::app::state) fn run_tray_menu_choice(&mut self, choice: MenuAction) -> bool {
        let place = match choice {
            MenuAction::TrayShowOnBar => TrayPlace::Bar,
            MenuAction::TrayMoveHidden => TrayPlace::Hidden,
            MenuAction::TraySettings => {
                self.close_flyout(false);
                self.open_tray_settings();
                return true;
            }
            MenuAction::TrayUseDefault => {
                self.close_flyout(false);
                if let Some(id) = self.tray.menu_for.take() {
                    self.tray_use_default(id);
                }
                return true;
            }
            _ => return false,
        };
        self.close_flyout(false);
        if let Some(id) = self.tray.menu_for.take() {
            self.move_tray_icon(id, place, None);
        }
        true
    }

    /// Move the icon `id` to `place`, at `at` among that place's icons, or
    /// at its end; an icon that is off joins it.
    pub(in crate::app::state) fn move_tray_icon(&mut self, id: u64, place: TrayPlace, at: Option<usize>) {
        let arranged = self.tray_arranged();
        let icons = &self.tray.live.icons;
        let identities = |indices: &[usize]| -> Vec<(u64, TrayIdentity)> {
            indices.iter().map(|index| (cell_id(icons[*index].key), identity_of(&icons[*index]))).collect()
        };
        let (bar, hidden, off) = (identities(&arranged.bar), identities(&arranged.hidden), identities(&arranged.off));
        let from_bar = bar.iter().any(|(shown_id, _)| *shown_id == id);
        let source = if from_bar { &bar } else { &hidden };
        let moved = match source.iter().position(|(shown_id, _)| *shown_id == id) {
            Some(index) => place_move((&bar, &hidden), (from_bar, index), place, at),
            None => off.into_iter().find(|(off_id, _)| *off_id == id).map(|icon| join_place((&bar, &hidden), icon, place, at)),
        };
        let Some(moved) = moved else {
            return;
        };
        let identity = |entries: &[(u64, TrayIdentity)]| -> Vec<TrayIdentity> {
            entries.iter().map(|(_, identity)| identity.clone()).collect()
        };
        let (joined, position, left) = (identity(&moved.joined), moved.moved, identity(&moved.left));
        let held = self.held_ids();
        let operations = tray_move_operations(self.settings.session.store(), (place, &joined, position), &left, &mut self.record_ids, &held);
        if operations.is_empty() {
            return;
        }
        let tip = self.tray_icon_label(id);
        let line = match place {
            TrayPlace::Bar => Phrase::new(TRAY_MOVED_TO_BAR).with("app", tip),
            TrayPlace::Hidden => Phrase::new(TRAY_MOVED_TO_HIDDEN).with("app", tip),
        };
        self.commit_hive_edit(STEP_TRAY_MOVED, &operations, line);
        self.refresh_tray();
    }

    /// The card would show for `target`: a version 4 icon that draws its own
    /// popup hears the pointer rest instead. Returns whether it did.
    pub(in crate::app::state) fn tray_popup_instead(&mut self, target: CardTarget) -> bool {
        let CardTarget::TrayIcon(id) = target else {
            return false;
        };
        let own_popup = self.tray.live.icons.iter().any(|icon| cell_id(icon.key) == id && icon.version == 4 && !icon.shows_tip);
        if !own_popup {
            return false;
        }
        self.close_tray_popup();
        self.tray.popup = Some(id);
        self.deliver_tray_at_pointer(id, TrayGesture::PopupOpen);
        true
    }

    /// The pointer left an icon whose own popup was opened: it is told.
    pub(in crate::app::state) fn close_tray_popup(&mut self) {
        if let Some(id) = self.tray.popup.take() {
            self.deliver_tray_at_pointer(id, TrayGesture::PopupClose);
        }
    }
}
