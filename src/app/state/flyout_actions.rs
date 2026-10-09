//! What the window list's surfaces hold and what their choices do: the picker
//! lists an app's windows and ends with "New window"; the menu offers "New
//! window", pinning, and closing (all of an app's windows asking first when
//! that is two or more, a window run as administrator saying why it cannot);
//! the overflow list holds the apps that did not fit. "Pin to Start" shows
//! for an app Start does not hold yet. A menu captures the
//! windows it showed: its close rows act on those alone.

// -- Crate Imports --
use super::AppState;
use super::own_window_entry::SETTINGS_SLOT_KEY;
use crate::app::windows::grouping::ListSlot;
use crate::app::windows::menu_capture::MenuCapture;
use crate::platform::{ForeignWindow, WindowHandle, accepts_messages};
use crate::ui::copy::CLOSE_WINDOW;
use crate::ui::{
    FlyoutKind, FlyoutRow, IconOf, MenuAction, WindowButtonHit, WindowFlyout, WindowSlot,
};

impl AppState {
    /// The window the focus returns to: the one active at the press.
    fn return_window(&self, active: Option<isize>) -> Option<ForeignWindow> {
        active
            .and_then(|bits| self.windows.model.entry(bits))
            .map(|entry| entry.window())
    }

    /// What a slot's button shows, as last made for `bar`.
    fn shown_slot(&self, bar: WindowHandle, key: u64) -> Option<WindowSlot> {
        let slot = self.slot_on(bar, key)?;
        let pins = self.settings.session.store().pins().to_vec();
        Some(self.slot_view(&slot, &pins, false, false))
    }

    /// The picker's rows for a slot: its windows, then "New window" when the
    /// app can be launched again.
    pub(super) fn picker_rows(&self, bar: WindowHandle, slot: &ListSlot) -> Vec<FlyoutRow> {
        let shown = self.shown_slot(bar, slot.key);
        let active = self.windows.model.active().map(|entry| entry.bits());
        let mut rows: Vec<FlyoutRow> = slot
            .windows
            .iter()
            .filter_map(|bits| self.windows.model.entry(*bits))
            .map(|entry| FlyoutRow::Window {
                id: entry.bits() as u64,
                own_icon: Some(IconOf::Window {
                    bits: entry.bits(),
                    process_id: entry.window().process_id(),
                }),
                icon: shown.as_ref().and_then(|shown| shown.icon.clone()),
                initial: shown.as_ref().map_or('?', |shown| shown.initial),
                title: entry.reading.title.clone(),
                active: active == Some(entry.bits()),
                hung: entry.reading.flags.hung,
                closable: !self.windows.refused.contains(&entry.window()),
            })
            .collect();
        if self.can_launch_again(slot) {
            rows.push(FlyoutRow::NewWindow { slot: slot.key });
        }
        rows
    }

    /// Open the picker for a slot of several windows, its mark on the active
    /// window, else the one used most lately: the preview up for it, held in
    /// place, or cards for a few windows and a list for more.
    pub(super) fn open_window_picker(
        &mut self,
        bar: WindowHandle,
        slot: &ListSlot,
        active: Option<isize>,
    ) {
        let rows = self.picker_rows(bar, slot);
        let recent = slot
            .windows
            .iter()
            .filter_map(|bits| self.windows.model.entry(*bits))
            .max_by_key(|entry| entry.last_active)
            .map(|entry| entry.bits());
        let mark = active
            .filter(|bits| slot.windows.contains(bits))
            .or(recent)
            .and_then(|bits| slot.windows.iter().position(|window| *window == bits));
        let return_to = self.return_window(active);
        if self.hold_preview(bar, slot.key, return_to) {
            return;
        }
        let style = self.settings.effective.look.start_style;
        let layout = self.card_layout(bar);
        let flyout = WindowFlyout::new(FlyoutKind::Picker, rows, style, mark).with_cards(layout);
        self.open_flyout(bar, WindowButtonHit::Slot(slot.key), flyout, return_to);
    }

    /// Open the overflow list: one row per app that did not fit.
    pub(super) fn open_overflow_list(&mut self, bar: WindowHandle, active: Option<isize>) {
        let rows = self.overflow_rows(bar);
        if rows.is_empty() {
            return;
        }
        let style = self.settings.effective.look.start_style;
        let flyout = WindowFlyout::new(FlyoutKind::Overflow, rows, style, None);
        let return_to = self.return_window(active);
        self.open_flyout(bar, WindowButtonHit::Overflow, flyout, return_to);
    }

    /// Open a slot's menu.
    pub(super) fn open_window_menu(&mut self, bar: WindowHandle, key: u64, active: Option<isize>) {
        if self.hive_of_key(key).is_some() {
            self.open_hive_menu(bar, key, active);
            return;
        }
        if key == SETTINGS_SLOT_KEY {
            self.open_settings_button_menu(bar);
            return;
        }
        let Some(slot) = self.slot_on(bar, key) else {
            return;
        };
        let mut rows = Vec::new();
        if self.can_launch_again(&slot) {
            rows.push(action(
                MenuAction::NewWindow,
                "New window",
                None,
                false,
                None,
            ));
        }
        let pinned = slot.pin.is_some();
        rows.push(if pinned {
            action(MenuAction::UnpinFromBar, "Unpin from bar", None, true, None)
        } else {
            action(MenuAction::PinToBar, "Pin to bar", None, true, None)
        });
        if self.start_pin_target(&slot).is_some() {
            rows.push(action(
                MenuAction::PinToStart,
                "Pin to Start",
                None,
                false,
                None,
            ));
        }
        rows.extend(self.hive_rows_for(&slot));
        let windows: Vec<ForeignWindow> = slot
            .windows
            .iter()
            .filter_map(|bits| self.windows.model.entry(*bits))
            .map(|entry| entry.window())
            .collect();
        for window in &windows {
            if !accepts_messages(*window) && !self.windows.refused.contains(window) {
                self.windows.refused.push(*window);
            }
        }
        let refused = windows
            .iter()
            .filter(|window| self.windows.refused.contains(window))
            .count();
        let note = administrator_note(refused, windows.len());
        match windows.len() {
            0 => {}
            1 => rows.push(action(
                MenuAction::CloseWindow,
                CLOSE_WINDOW,
                note,
                true,
                None,
            )),
            count => {
                let name = self.slot_app_name(&slot);
                let question =
                    format!("Close all {count} {name} windows? Apps may ask to save first.");
                rows.push(action(
                    MenuAction::CloseAll,
                    &format!("Close all {count} windows"),
                    note,
                    true,
                    Some(question),
                ));
            }
        }
        let style = self.settings.effective.look.start_style;
        let flyout = WindowFlyout::new(FlyoutKind::Menu, rows, style, None);
        let return_to = self.return_window(active);
        self.flyout.captured = MenuCapture::new(windows);
        self.open_flyout(bar, WindowButtonHit::Slot(key), flyout, return_to);
    }

    /// The overflow list's rows: one per app that did not fit.
    pub(super) fn overflow_rows(&self, bar: WindowHandle) -> Vec<FlyoutRow> {
        let Some(instance) = self.bars.iter().find(|instance| instance.handle == bar) else {
            return Vec::new();
        };
        instance
            .bar
            .overflow_slots()
            .into_iter()
            .filter_map(|key| self.shown_slot(bar, key))
            .map(|slot| FlyoutRow::App {
                slot: slot.key,
                icon: slot.icon,
                initial: slot.initial,
                name: slot.label,
                windows: slot.windows,
                attention: slot.attention,
            })
            .collect()
    }
}

/// Why a close row cannot act: `refused` of the app's `count` windows run as
/// administrator.
fn administrator_note(refused: usize, count: usize) -> Option<String> {
    match (refused, count) {
        (0, _) => None,
        (_, 1) => Some("Runs as administrator: close it from its own window".to_owned()),
        (1, _) => Some("One runs as administrator: close it from its own window".to_owned()),
        (refused, _) => Some(format!(
            "{refused} run as administrator: close them from their own windows"
        )),
    }
}

/// A menu row.
fn action(
    action: MenuAction,
    label: &str,
    note: Option<String>,
    separated: bool,
    confirm: Option<String>,
) -> FlyoutRow {
    FlyoutRow::Action {
        action,
        label: label.to_owned(),
        note,
        separated,
        confirm,
    }
}
