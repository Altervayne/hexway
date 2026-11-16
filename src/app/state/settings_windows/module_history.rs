//! The modules history window: one at a time, opened from the History
//! panel's link, or on its Colours filter from Start's Colour history and
//! the pick chip's link, on the screen it was last on when that is still there (else
//! the one it was asked from), at the size it was left at, with a button of
//! its own on the bar. Opening it counts the history as seen and reads the
//! stores; it reads them again each time the window comes forward. Its rows
//! ask what the panel's rows ask, through the same functions. Closing keeps
//! the size, the screen and the view of the pictures (grid or list) for the
//! next opening and lets the thumbnails go when no other view shows them.

// -- Std Imports --
use std::time::{Instant, SystemTime};

// -- Crate Imports --
use super::super::AppState;
use super::super::module_history::HoldKind;
use super::super::settings_instance::SettingsInstance;
use super::super::settings_lifecycle::{SettingsOpening, bring_forward};
use super::super::settings_window::Pane;
use super::super::start_close::StartClose;
use super::centred_client;
use crate::platform::{Monitor, enumerate_monitors};
use crate::ui::{HistoryAction, HistoryFilter};

impl AppState {
    /// Open the history window, or bring it forward when it is open.
    pub(in crate::app::state) fn open_modules_history(&mut self) {
        self.open_history_window(true);
    }

    /// `open_modules_history`, counting the history as seen only when
    /// `seen`: a way in that shows none of the new captures leaves the dot.
    fn open_history_window(&mut self, seen: bool) {
        let opening = self.asked_from(SettingsOpening::Requested);
        self.close_start(StartClose::HandOver);
        self.drop_hover_card();
        if seen && !self.role.is_module() {
            self.note_history_opened(SystemTime::now());
        }
        if let Some(instance) = &self.settings_app.modules_window {
            bring_forward(instance.handle);
            self.modules_history_asked_again();
            return;
        }
        let memory = &self.settings_app.modules_memory;
        let remembered = memory.screen().and_then(screen_named);
        let Some(monitor) = remembered.or_else(|| self.settings_monitor(opening)) else {
            return;
        };
        let client = centred_client(&monitor, memory.window_size());
        let model = self.settings_model();
        let style = self.settings.effective.look.start_style;
        let made = SettingsInstance::modules_history(&self.render_device, (client, monitor.dpi), (model, style), self.catalog());
        let mut instance = match made {
            Ok(instance) => instance,
            Err(error) => {
                eprintln!("hexway: the history window could not open: {error}");
                return;
            }
        };
        instance.view.modules_set_view(self.settings_app.modules_memory.view());
        self.frame_pane(&mut instance);
        self.settings_app.modules_window = Some(instance);
        self.settings_app.acting = Pane::ModulesHistory;
        self.history_window_opened();
        self.show_pane(Pane::ModulesHistory);
    }

    /// Close the history window, keeping its size and its screen. A removal
    /// held for Undo is written first, and what its foot said goes.
    pub(in crate::app::state) fn close_modules_history(&mut self) {
        self.drop_converter_tip();
        self.commit_history_hold();
        self.end_history_notice();
        let Some(instance) = self.settings_app.modules_window.take() else {
            return;
        };
        let memory = &mut self.settings_app.modules_memory;
        // A window a short screen shrank, closed unsized, keeps the size asked for.
        memory.keep_window_size(instance.opened, instance.view.modules_size());
        memory.keep_screen(instance.handle.monitor_device_name());
        memory.keep_view(instance.view.modules_view());
        if self.settings_app.acting == Pane::ModulesHistory {
            self.settings_app.acting = Pane::Settings;
        }
        drop(instance);
        self.refresh_window_lists();
        self.history_view_closed();
    }

    /// What the history window asked for, by a row's key: the same acts the
    /// panel's rows do. A copy's row says how it went once told.
    pub(in crate::app::state) fn act_on_modules_history(&mut self, action: HistoryAction) {
        match action {
            HistoryAction::Open(key) => self.open_history_entry(key),
            HistoryAction::ShowInFolder(key) => self.show_history_entry(key),
            HistoryAction::Copy(key) => self.copy_history_entry(key),
            HistoryAction::CopyFile(key) => self.copy_history_file(key),
            HistoryAction::Star(key) => self.star_history_entry(key),
            HistoryAction::Remove(keys) => self.remove_history_items(&keys, HoldKind::Remove),
            HistoryAction::RemoveMissing(keys) => self.remove_history_items(&keys, HoldKind::Missing),
            HistoryAction::Clear(keys) => self.remove_history_items(&keys, HoldKind::Clear),
            HistoryAction::Delete(keys) => self.delete_history_files(&keys),
            HistoryAction::Undo => self.undo_history_removal(),
            HistoryAction::CopyAs { key, text } => self.copy_row_text(key, text),
        }
    }

    /// Start's "Colour history" and the pick chip's link: in Hexway the
    /// history window opens on its Colours filter, coming forward and
    /// switching filter when it is open already. The lone Hexpick has no
    /// such window and keeps its own colour history.
    pub(in crate::app::state) fn show_colour_history(&mut self) {
        match colour_history_route(self.role.is_module()) {
            ColourRoute::SmallWindow => self.open_colour_history(),
            ColourRoute::HistoryWindow { filter, seen } => {
                self.open_history_window(seen);
                if let Some(instance) = self.settings_app.modules_window.as_mut() {
                    if instance.view.modules_show_filter(filter) {
                        instance.handle.invalidate_all();
                    }
                }
            }
        }
    }

    /// A step of the copied flash's timer: the window draws once more when a
    /// row's "Copied" has run out. Whether a row still says it.
    pub(in crate::app::state) fn modules_flash_step(&mut self) -> bool {
        let Some(instance) = self.settings_app.modules_window.as_mut() else {
            return false;
        };
        match instance.view.modules_copied_flash(Instant::now()) {
            Some(true) => true,
            Some(false) => {
                instance.handle.invalidate_all();
                false
            }
            None => false,
        }
    }
}

/// Where Start's "Colour history" and the pick chip's link lead.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ColourRoute {
    /// The colour history window of 320 x 640, the lone Hexpick's.
    SmallWindow,
    /// The history window on `filter`; `seen` whether opening it counts the
    /// history as seen (the dot goes).
    HistoryWindow { filter: HistoryFilter, seen: bool },
}

/// The route of the colour history entry points in a program that is a
/// module (`module`) or Hexway.
fn colour_history_route(module: bool) -> ColourRoute {
    if module {
        ColourRoute::SmallWindow
    } else {
        ColourRoute::HistoryWindow { filter: HistoryFilter::Colours, seen: false }
    }
}

/// The screen with device name `device`, when it is still connected.
fn screen_named(device: &str) -> Option<Monitor> {
    enumerate_monitors().unwrap_or_default().into_iter().find(|monitor| device.eq_ignore_ascii_case(&monitor.device_name))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{ColourRoute, colour_history_route};
    use crate::ui::HistoryFilter;

    #[test]
    fn start_and_the_pick_chip_reach_the_history_window_on_colours_and_only_the_lone_hexpick_keeps_its_own_window() {
        assert_eq!(colour_history_route(true), ColourRoute::SmallWindow, "the lone Hexpick keeps its 320 x 640 window");
        assert_eq!(
            colour_history_route(false),
            ColourRoute::HistoryWindow { filter: HistoryFilter::Colours, seen: false },
            "Hexway opens the history window on Colours, and shows none of the new captures"
        );
    }
}
