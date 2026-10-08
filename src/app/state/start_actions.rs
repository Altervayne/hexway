//! What Start shows, built from the settings at each open: the layout (pages,
//! tiles, the `config.ini` launchers, the seed on a first run), its look, and
//! the actions results offer. The look rows switch presets, form and style; a
//! row whose key `config.ini` locks is left out, since the value it would save
//! could never show.

// -- Crate Imports --
use super::AppState;
use crate::config::{
    BarForm, BarStyle, EffectiveSettings, LookPreset, SettingKey, resolve_start_layout,
};
use crate::ui::{QuickAction, StartActionEntry, StartContent};

impl AppState {
    /// Start's content for an open from the screen named `screen`.
    pub(super) fn start_content(&self, screen: Option<&str>) -> StartContent {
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
            layout: resolve_start_layout(
                self.settings.session.store().start(),
                &effective.launcher.entries,
            ),
            actions: build_start_actions(effective, screen),
            style: effective.look.start_style,
            lock_layout,
            lock_layout_in_config,
            commands: self.command_content(),
            windows: self.start_windows(),
        }
    }
}

/// The actions results offer: the built-in ones, then the look rows. With
/// `screen`, a key that screen's monitor section sets locks its row too.
pub(super) fn build_start_actions(
    settings: &EffectiveSettings,
    screen: Option<&str>,
) -> Vec<StartActionEntry> {
    let is_locked = |key: SettingKey| match screen {
        Some(device_name) => settings.is_locked_on_screen(key, device_name),
        None => settings.is_locked(key),
    };
    let entry = |label: &str, action: QuickAction, confirm: Option<&str>| StartActionEntry {
        label: label.to_owned(),
        action,
        confirm: confirm.map(str::to_owned),
    };
    let mut actions = vec![
        entry("Lock", QuickAction::Lock, None),
        entry("Show desktop", QuickAction::ShowDesktop, None),
        entry("Snip", QuickAction::Snip, None),
        entry("Settings", QuickAction::OpenSettings, None),
        entry("Hexway Config", QuickAction::OpenHexwayConfig, None),
        entry("Sign out", QuickAction::SignOut, Some("Sign out?")),
        entry("Restart", QuickAction::Restart, Some("Restart?")),
        entry("Shut down", QuickAction::ShutDown, Some("Shut down?")),
    ];
    if !is_locked(SettingKey::Preset) {
        for preset in LookPreset::ALL {
            let label = format!("Look: {}", preset_label(preset));
            actions.push(entry(&label, QuickAction::ApplyPreset(preset), None));
        }
    }
    if !is_locked(SettingKey::Form) {
        let (label, form) = match settings.look.form {
            BarForm::Docked => ("Form: Islands", BarForm::Islands),
            BarForm::Islands => ("Form: Docked", BarForm::Docked),
        };
        actions.push(entry(label, QuickAction::SetBarForm(form), None));
    }
    if !is_locked(SettingKey::BarStyle) {
        let (label, style) = match settings.look.bar_style {
            BarStyle::Premium => ("Style: Console", BarStyle::Console),
            BarStyle::Console => ("Style: Premium", BarStyle::Premium),
        };
        actions.push(entry(label, QuickAction::SetBarStyle(style), None));
    }
    actions
}

/// A preset's name as a row shows it.
fn preset_label(preset: LookPreset) -> &'static str {
    match preset {
        LookPreset::Corridor => "Corridor",
        LookPreset::Bridge => "Bridge",
        LookPreset::Dock => "Dock",
        LookPreset::NightShift => "Night shift",
        LookPreset::DeepSpace => "Deep space",
        LookPreset::Mono => "Mono",
    }
}
