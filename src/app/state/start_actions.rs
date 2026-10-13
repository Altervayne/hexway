//! What Start shows, built from the settings at each open: the layout (pages,
//! tiles, the `config.ini` launchers, the seed on a first run), its look, and
//! the actions results offer, and the zones and regional format that date and
//! time answers read.

// -- Std Imports --
use std::rc::Rc;

// -- Crate Imports --
use super::AppState;
use crate::config::{SettingKey, resolve_start_layout};
use crate::locale::Catalog;
use crate::platform::{WindowsZones, regional_format};
use crate::ui::copy::QUICK_ACTIONS;
use crate::ui::{AnswerSources, QuickAction, StartActionEntry, StartContent};

impl AppState {
    /// Start's content for an open.
    pub(super) fn start_content(&self) -> StartContent {
        let effective = &self.settings.effective;
        // The value saved from Start applies at once; the effective settings
        // catch up at the next resolve.
        let lock_layout_in_config = effective.is_locked(SettingKey::StartLockLayout);
        let saved_lock = self.settings.session.store().look().start_lock_layout;
        let lock_layout = if lock_layout_in_config {
            effective.start_lock_layout
        } else {
            saved_lock.unwrap_or(false)
        };
        StartContent {
            catalog: self.catalog(),
            layout: resolve_start_layout(
                self.settings.session.store().start(),
                &effective.launcher.entries,
            ),
            actions: build_start_actions(self.catalog(), self.tray.role.holds()),
            style: effective.look.start_style,
            lock_layout,
            lock_layout_in_config,
            commands: self.command_content(),
            windows: self.start_windows(),
            answer_sources: AnswerSources {
                zones: Rc::new(WindowsZones),
                region: regional_format(),
            },
        }
    }
}

/// The actions results offer, in the order they rank among equals; the
/// tray's icons only while Hexway holds the tray.
pub(super) fn build_start_actions(catalog: &Catalog, tray_held: bool) -> Vec<StartActionEntry> {
    QUICK_ACTIONS
        .iter()
        .filter(|copy| tray_held || copy.action != QuickAction::TrayIcons)
        .map(|copy| StartActionEntry {
            label: catalog.text(copy.name).to_owned(),
            action: copy.action,
            confirm: copy
                .question
                .map(|question| catalog.text(question).to_owned()),
        })
        .collect()
}
