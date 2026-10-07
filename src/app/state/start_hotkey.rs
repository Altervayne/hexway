//! The Start hotkey: registered on the host from the settings, kept in step
//! when they change (a new chord that cannot be registered keeps the old one),
//! and toggling Start when pressed. A chord another app holds is said once;
//! the Start button keeps working either way.

// -- Crate Imports --
use super::AppState;
use super::start_lifecycle::StartSource;
use crate::config::HotkeySetting;
use crate::platform::{HotkeyError, HotkeyRegistration};

impl AppState {
    /// Register the chord the settings ask for, if it is not the one held.
    pub(super) fn sync_start_hotkey(&mut self) {
        let wanted = match self.settings.effective.start_hotkey {
            HotkeySetting::Off => {
                self.hotkey = None;
                return;
            }
            HotkeySetting::Chord(chord) => chord,
        };
        if self.hotkey.as_ref().map(HotkeyRegistration::chord) == Some(wanted) {
            return;
        }
        let previous = self.hotkey.as_ref().map(HotkeyRegistration::chord);
        // A process holds one registration per id: the old one goes first.
        self.hotkey = None;
        match HotkeyRegistration::register(self.host.handle(), wanted) {
            Ok(registration) => {
                self.hotkey = Some(registration);
                self.hotkey_failure = None;
            }
            Err(error) => {
                let reason = match error {
                    HotkeyError::TakenByAnotherApp => "another app already uses it".to_owned(),
                    other => other.to_string(),
                };
                let line = format!(
                    "hexway: the Start hotkey {wanted} could not be registered ({reason}); Start \
                     still opens from the bar"
                );
                if self.hotkey_failure.as_ref() != Some(&line) {
                    eprintln!("{line}");
                    self.hotkey_failure = Some(line);
                }
                if let Some(chord) = previous {
                    self.hotkey = HotkeyRegistration::register(self.host.handle(), chord).ok();
                }
            }
        }
    }

    /// The hotkey was pressed: close Start when it is open and focused, open
    /// it otherwise.
    pub(super) fn on_start_hotkey(&mut self) {
        let focused =
            self.start.visible && !self.start.closing && self.start.handle.is_foreground();
        if focused {
            self.close_start(true);
        } else {
            self.open_start(StartSource::Hotkey);
        }
    }
}
