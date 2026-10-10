//! Which screen the Screens page sets up, kept by its device name so it
//! survives screens coming and going, and how the page reads a row's value
//! for it: the rows about the selected screen read its bar, every other row
//! reads the settings. A click or an arrow on the map selects a screen, and
//! the band's action and a general row's note lead back to it.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::SettingsView;
use super::copy;
use super::model::screen_number;
use super::outcome::SettingsOutcome;
use super::pages::Page;
use super::rows::{RowId, spec_of};
use super::screen_rows::is_screen_row;
use super::status::Status;
use super::target::Target;
use super::values::{chosen_option, toggle_state};
use crate::config::BarKey;
use crate::ui::copy::Phrase;

impl SettingsView {
    /// The selected screen, by its place in the model: the one chosen while
    /// it is connected, else the main screen.
    pub(in crate::ui) fn selected_screen(&self) -> usize {
        let screens = &self.model.screens;
        self.selected
            .as_ref()
            .and_then(|device| {
                screens
                    .iter()
                    .position(|line| line.device_name.eq_ignore_ascii_case(device))
            })
            .or_else(|| screens.iter().position(|line| line.bar.is_main))
            .unwrap_or(0)
    }

    /// The option `id` shows as chosen: the selected screen's, for a row
    /// about it.
    pub(in crate::ui) fn chosen(&self, id: RowId) -> Option<usize> {
        if super::editor::is_editor_row(id) {
            super::editor::editor_chosen(&self.model.editor, id)
        } else if is_screen_row(id) {
            self.screen_chosen(id)
        } else {
            chosen_option(&self.model, id)
        }
    }

    /// Whether `id`'s switch or checkbox is on: the selected screen's, for a
    /// row about it.
    pub(in crate::ui) fn toggled(&self, id: RowId) -> bool {
        if super::editor::is_editor_row(id) {
            super::editor::editor_toggled(&self.model.editor, id)
        } else if is_screen_row(id) {
            self.screen_toggled(id)
        } else {
            toggle_state(&self.model, id)
        }
    }

    /// Keep the selection on a connected screen. When the screen chosen
    /// leaves, the main screen is selected, and the Screens page says so.
    pub(in crate::ui) fn follow_screens(&mut self) {
        let Some(device) = self.selected.clone() else {
            return;
        };
        let connected = self
            .model
            .screens
            .iter()
            .any(|line| line.device_name.eq_ignore_ascii_case(&device));
        if connected {
            return;
        }
        self.selected = None;
        if self.page == Page::Screens {
            let words = Phrase::new(copy::SCREEN_DISCONNECTED)
                .with("number", screen_number(&device, 0).to_string());
            self.announce(words, None, Instant::now());
        }
    }

    /// Say a change waits to be kept, `seconds` before it reverts, or
    /// nothing more of it.
    pub fn set_guard(&mut self, guard: Option<(Phrase, u32)>) {
        match guard {
            Some(guard) => {
                let mut status = Status::new(guard.0.clone(), None, Instant::now());
                status.guard = Some(guard);
                self.status = Some(status);
            }
            None if self.status.as_ref().is_some_and(|status| status.guard.is_some()) => {
                self.status = None;
            }
            None => {}
        }
    }

    /// Show the Screens page with the screen `device_name` selected.
    pub fn show_screen(&mut self, device_name: &str) {
        self.go_to(Page::Screens);
        self.selected = Some(device_name.to_owned());
    }

    /// Select screen `index` of the map.
    pub(in crate::ui) fn select_screen(&mut self, index: usize) -> SettingsOutcome {
        match self.model.screens.get(index) {
            Some(line) => {
                self.selected = Some(line.device_name.clone());
                self.note = None;
                self.focus = Some(Target::MapScreen(index));
                SettingsOutcome::redraw(true)
            }
            None => SettingsOutcome::unchanged(),
        }
    }

    /// An arrow on the map: the screen beside the selected one, in Windows'
    /// order.
    pub(in crate::ui) fn map_arrow(&mut self, forward: bool) -> SettingsOutcome {
        let count = self.model.screens.len();
        let current = self.selected_screen();
        let next = if forward {
            (current + 1).min(count.saturating_sub(1))
        } else {
            current.saturating_sub(1)
        };
        self.select_screen(next)
    }

    /// The band's action: the map scrolled into view, the focus shown on the
    /// selected screen, where the arrows change it.
    pub(in crate::ui) fn change_screen(&mut self) -> SettingsOutcome {
        if let Some(bounds) = self.layout.row(RowId::ScreenMap).map(|map| map.bounds) {
            self.scroll_into_view(bounds);
        }
        self.focus = Some(Target::MapScreen(self.selected_screen()));
        self.focus_visible = true;
        SettingsOutcome::redraw(true)
    }

    /// A general row's note action: the Screens page with the first
    /// connected screen that keeps its own value for `row`'s key selected,
    /// scrolled to its matching row, or to the screens not connected when
    /// only those keep one.
    pub(in crate::ui) fn go_to_own_screen(&mut self, row: RowId) -> SettingsOutcome {
        let Some(key) = spec_of(row).and_then(|spec| BarKey::inheriting(spec.key?)) else {
            return SettingsOutcome::unchanged();
        };
        let connected = self
            .model
            .screens
            .iter()
            .find(|line| line.written.sets(key))
            .map(|line| line.device_name.clone());
        self.go_to(Page::Screens);
        self.pending_row = Some(match connected {
            Some(device) => {
                self.selected = Some(device);
                match row {
                    RowId::Width => RowId::ScreenWidth,
                    RowId::Form => RowId::ScreenForm,
                    _ => RowId::ScreenThickness,
                }
            }
            None => RowId::NotConnected,
        });
        SettingsOutcome::redraw(true)
    }
}
