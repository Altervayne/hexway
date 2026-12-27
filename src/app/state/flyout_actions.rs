//! What the window list's surfaces hold and what their choices do: the picker
//! lists an app's windows and ends with "New window"; the menu offers "New
//! window", pinning, and closing (all of an app's windows asking first when
//! that is two or more, a window run as administrator saying why it cannot);
//! the overflow list holds the apps that did not fit. "Pin to Start" shows
//! for an app Start does not hold yet, "Open file location" for a program
//! with a place to show. A menu captures the
//! windows it showed: its close rows act on those alone.

// -- Crate Imports --
use super::AppState;
use super::own_window_keys::own_window;
use super::settings_window::Pane;
use crate::app::windows::grouping::ListSlot;
use crate::app::windows::menu_capture::MenuCapture;
use crate::app::windows::request_follow::is_closable;
use crate::locale::Catalog;
use crate::platform::{ForeignWindow, WindowHandle};
use crate::ui::copy::{
    ADMINISTRATOR_ONLY_WINDOW, ADMINISTRATOR_SOME, CLOSE_ALL, CLOSE_ALL_QUESTION, CLOSE_WINDOW,
    APP_ICON, NEW_WINDOW, PIN_TO_START, Phrase,
};
use crate::ui::{
    FlyoutKind, FlyoutRow, MenuAction, WindowButtonHit, WindowFlyout, WindowSlot,
};

impl AppState {
    /// The window the focus returns to: what a bar with the keyboard would
    /// give it back to, Hexway's settings or editor window when one is in
    /// front, else the one active at the press.
    pub(super) fn return_window(&self, active: Option<isize>) -> Option<ForeignWindow> {
        if let (true, return_to) = self.key_stop_front() {
            return return_to;
        }
        let mut handles = Pane::ALL.into_iter().filter_map(|pane| self.settings_app.pane(pane)).map(|instance| instance.handle);
        let own = handles.find(|handle| handle.is_foreground()).and_then(|handle| handle.as_foreign());
        own.or_else(|| active.and_then(|bits| self.windows.model.entry(bits)).map(|entry| entry.window()))
    }

    /// What a slot's button shows, as last made for `bar`.
    pub(super) fn shown_slot(&self, bar: WindowHandle, key: u64) -> Option<WindowSlot> {
        let Some(slot) = self.slot_on(bar, key) else { return self.own_shown(key) };
        let pins = self.settings.session.store().pins().to_vec();
        Some(self.slot_view(&slot, &pins, false, false))
    }

    /// The picker's rows for a slot: its windows, then "New window" when the
    /// app can be launched again.
    pub(super) fn picker_rows(&self, bar: WindowHandle, slot: &ListSlot) -> Vec<FlyoutRow> {
        let shown = self.shown_slot(bar, slot.key);
        let active = self.windows.model.active().map(|entry| entry.bits());
        let mut rows: Vec<FlyoutRow> = slot.windows.iter().filter_map(|bits| self.windows.model.entry(*bits))
            .map(|entry| FlyoutRow::Window {
                id: entry.bits() as u64,
                own_icon: Some(self.window_icon(entry.window())),
                icon: shown.as_ref().and_then(|shown| shown.icon.clone()),
                initial: shown.as_ref().map_or('?', |shown| shown.initial),
                title: entry.reading.title.clone(),
                active: active == Some(entry.bits()),
                hung: entry.reading.flags.hung,
                closable: is_closable(&self.windows.refused, entry.window()),
                badge: self.surface_badge(self.window_badge(entry.bits())),
                card: self.window_card(entry.bits()),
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
        let flyout = WindowFlyout::new(FlyoutKind::Picker, rows, style, mark, self.catalog())
            .with_cards(layout);
        self.open_flyout(bar, WindowButtonHit::Slot(slot.key), flyout, return_to);
    }

    /// Open the overflow list: one row per app that did not fit.
    pub(super) fn open_overflow_list(&mut self, bar: WindowHandle, active: Option<isize>) {
        let rows = self.overflow_rows(bar);
        if rows.is_empty() {
            return;
        }
        let style = self.settings.effective.look.start_style;
        let flyout = WindowFlyout::new(FlyoutKind::Overflow, rows, style, None, self.catalog());
        let return_to = self.return_window(active);
        self.open_flyout(bar, WindowButtonHit::Overflow, flyout, return_to);
    }

    /// Open a slot's menu.
    pub(super) fn open_window_menu(&mut self, bar: WindowHandle, key: u64, active: Option<isize>) {
        if self.hive_of_key(key).is_some() {
            self.open_hive_menu(bar, key, active);
            return;
        }
        if own_window(key).is_some() {
            self.open_own_button_menu(bar, key);
            return;
        }
        let Some(slot) = self.slot_on(bar, key) else {
            return;
        };
        let catalog = self.catalog();
        let text = |key| catalog.text(key);
        let (pin_word, unpin_word) = self.pin_words_on(bar);
        let mut rows = Vec::new();
        if self.can_launch_again(&slot) {
            rows.push(action(MenuAction::NewWindow, text(NEW_WINDOW), None, false, None));
        }
        rows.push(match self.slot_pin_id(&slot) {
            Some(_) => action(MenuAction::UnpinFromBar, text(unpin_word), None, true, None),
            None => {
                let note = self.slot_pin_target(&slot).err().map(|key| text(key).to_owned());
                action(MenuAction::PinToBar, text(pin_word), note, true, None)
            }
        });
        rows.extend(self.update_pin_row(&slot));
        if self.start_pin_target(&slot).is_some() {
            rows.push(action(
                MenuAction::PinToStart,
                text(PIN_TO_START),
                None,
                false,
                None,
            ));
        }
        rows.extend(self.location_row(&slot));
        if self.slot_app_icon_target(&slot).is_some() {
            rows.push(action(MenuAction::AppIcon, text(APP_ICON), None, false, None));
        }
        rows.extend(self.hive_rows_for(&slot));
        rows.extend(self.watch_rows(&slot));
        let windows: Vec<ForeignWindow> = slot
            .windows
            .iter()
            .filter_map(|bits| self.windows.model.entry(*bits))
            .map(|entry| entry.window())
            .collect();
        let refused = windows
            .iter()
            .filter(|window| !is_closable(&self.windows.refused, **window))
            .count();
        let note = administrator_note(refused, windows.len(), catalog);
        match windows.len() {
            0 => {}
            1 => rows.push(action(
                MenuAction::CloseWindow,
                text(CLOSE_WINDOW),
                note,
                true,
                None,
            )),
            count => {
                let name = self.slot_app_name(&slot);
                let question = Phrase::counted(CLOSE_ALL_QUESTION, count).with("name", name);
                rows.push(action(
                    MenuAction::CloseAll,
                    &catalog.count(CLOSE_ALL, count, []),
                    note,
                    true,
                    Some(question),
                ));
            }
        }
        let (rows, jump_icons) = self.with_jump_list(bar, key, rows);
        let style = self.settings.effective.look.start_style;
        let flyout = WindowFlyout::new(FlyoutKind::Menu, rows, style, None, self.catalog())
            .with_jump_rows(jump_icons.is_some())
            .with_jump_icons(jump_icons.unwrap_or_default());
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
                hung: slot.hung,
                badge: self.surface_badge(slot.badge),
            })
            .collect()
    }
}

/// Why a close row cannot act: `refused` of the app's `count` windows run as
/// administrator.
fn administrator_note(refused: usize, count: usize, catalog: &Catalog) -> Option<String> {
    match (refused, count) {
        (0, _) => None,
        (_, 1) => Some(catalog.text(ADMINISTRATOR_ONLY_WINDOW).to_owned()),
        (refused, _) => Some(catalog.count(ADMINISTRATOR_SOME, refused, [])),
    }
}

/// A menu row.
fn action(
    action: MenuAction,
    label: &str,
    note: Option<String>,
    separated: bool,
    confirm: Option<Phrase>,
) -> FlyoutRow {
    FlyoutRow::Action {
        action,
        label: label.to_owned(),
        note,
        separated,
        confirm,
        access: None,
    }
}
