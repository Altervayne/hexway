//! A Wide bar's window rows: an app with several windows shows a row per
//! window under its own, then "New window" when Hexway can launch it again.
//! Which apps open so is `[window_list] expand_windows`: always, only the app
//! holding the active window, or never. A click on a window's row switches to
//! that window; on "New window", launches the app again.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::AppState;
use crate::app::windows::grouping::{ListSlot, text_key};
use crate::config::WindowExpand;
use crate::platform::WindowHandle;
use crate::ui::WindowChild;

impl AppState {
    /// The rows under `slot` on a Wide bar; `active` says whether it holds
    /// the active window.
    pub(super) fn wide_children(&self, slot: &ListSlot, active: bool) -> Vec<WindowChild> {
        let opens = match self.settings.effective.window_list.expand_windows {
            WindowExpand::Always => true,
            WindowExpand::ActiveApp => active,
            WindowExpand::Never => false,
        };
        if !opens || slot.windows.len() < 2 {
            return Vec::new();
        }
        let in_front = self.windows.model.active().map(|entry| entry.bits());
        let mut children: Vec<WindowChild> = slot
            .windows
            .iter()
            .filter_map(|bits| self.windows.model.entry(*bits))
            .map(|entry| WindowChild {
                key: text_key(&format!("row:{}:{}", entry.bits(), entry.generation)),
                window: Some(entry.bits()),
                title: entry.reading.title.clone(),
                active: in_front == Some(entry.bits()),
                member: None,
                badge: self.window_badge(entry.bits()),
                hung: entry.reading.flags.hung,
            })
            .collect();
        if self.can_launch_again(slot) {
            children.push(WindowChild {
                key: text_key(&format!("new:{}", slot.key)),
                window: None,
                title: String::new(),
                active: false,
                member: None,
                badge: Default::default(),
                hung: false,
            });
        }
        children
    }

    /// A click on a window's row under `key`: switch to that window.
    pub(super) fn on_window_row_click(&mut self, bar: WindowHandle, key: u64, window: isize) {
        let shown = self
            .slot_on(bar, key)
            .is_some_and(|slot| slot.windows.contains(&window));
        if !shown
            || self
                .windows
                .guard
                .holds(key, Instant::now(), crate::platform::double_click_time())
        {
            return;
        }
        self.close_flyout(false);
        self.activate_window(window, Some(key));
    }

    /// A click on the "New window" row under `key`.
    pub(super) fn on_new_window_row_click(&mut self, bar: WindowHandle, key: u64) {
        self.close_flyout(false);
        if let Some(slot) = self.slot_on(bar, key) {
            self.launch_slot(&slot, false, true);
        }
    }
}
