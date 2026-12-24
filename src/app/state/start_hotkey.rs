//! The Start hotkey: registered on the host from the settings, kept in step
//! when they change (a new chord that cannot be registered keeps the old one),
//! and toggling Start when pressed, on the screen the settings name: the
//! active window's, the pointer's, or the main one. A chord another app holds
//! is said once; the Start button keeps working either way.

// -- Crate Imports --
use super::AppState;
use super::bar_parts::bar_showing;
use super::shortcut_registry::{LiveHotkeys, StartHost, sync_start};
use super::start_close::StartClose;
use super::start_lifecycle::StartSource;
use crate::config::{BarModule, HotkeyChord, HotkeyScreen};
use crate::platform::{HotkeyError, HotkeyRegistration, Monitor, PhysicalPoint, active_monitor, cursor_position};
use crate::ui::HotkeyTarget;

impl AppState {
    /// Register the chord the settings ask for, if it is not the one held.
    /// When it cannot be registered, the chord held before stays: the one
    /// still held, else `released`, let go just before.
    pub(super) fn sync_start_hotkey(&mut self, released: Option<HotkeyChord>) {
        // A module's own program registers no hotkey.
        if self.role.is_module() {
            return;
        }
        let setting = self.settings.effective.start_hotkey;
        sync_start(&mut LiveHotkeys(self), setting, released);
    }

    /// The hotkey was pressed: close Start when it is open and focused, open
    /// it otherwise.
    pub(super) fn on_start_hotkey(&mut self) {
        if self.recording_shortcut() {
            self.hotkey_heard_while_recording(HotkeyTarget::Start);
            return;
        }
        let focused =
            self.start.visible && !self.start.closing && self.start.handle.is_foreground();
        if focused {
            self.close_start(StartClose::Dismiss);
        } else {
            self.open_start(StartSource::Hotkey);
        }
    }
}

/// The screen `point`, on the desktop, is on.
pub(super) fn screen_under<'a>(mut monitors: impl Iterator<Item = &'a Monitor>, point: PhysicalPoint) -> Option<&'a Monitor> {
    monitors.find(|monitor| {
        let bounds = monitor.bounds;
        (bounds.left..bounds.right).contains(&point.x) && (bounds.top..bounds.bottom).contains(&point.y)
    })
}

impl AppState {
    /// The screen the hotkey opens Start on, as the settings name it; the
    /// active window's when the one named cannot be found.
    pub(super) fn hotkey_monitor(&self) -> Option<Monitor> {
        let monitors = self.settings.screens.iter().map(|screen| &screen.monitor);
        let named = match self.settings.effective.hotkey_screen {
            HotkeyScreen::ActiveWindow => None,
            HotkeyScreen::Pointer => cursor_position().and_then(|point| screen_under(monitors.clone(), point)),
            HotkeyScreen::Main => self
                .settings
                .effective
                .screen_bars
                .iter()
                .position(|bar| bar.is_main)
                .and_then(|index| monitors.clone().nth(index)),
        };
        named.cloned().or_else(active_monitor)
    }

    /// Where the hotkey opens Start: at the Start button on the screen the
    /// settings name, or centred when no bar there shows one.
    pub(super) fn hotkey_source(&self) -> Option<StartSource> {
        let monitor = self.hotkey_monitor()?;
        let bar = &self.bars[bar_showing(&self.bars, &monitor.device_name, BarModule::StartButton)?];
        let anchor = bar.bar.start_button_anchor()?;
        Some(StartSource::Bar {
            window: bar.handle,
            anchor,
        })
    }
}

impl StartHost for LiveHotkeys<'_> {
    fn start_chord(&self) -> Option<HotkeyChord> {
        self.0.hotkey.as_ref().map(HotkeyRegistration::chord)
    }

    fn release_start(&mut self) {
        self.0.hotkey = None;
    }

    fn register_start(&mut self, chord: HotkeyChord) -> Result<(), HotkeyError> {
        self.0.hotkey = Some(HotkeyRegistration::register(self.0.host.handle(), chord)?);
        Ok(())
    }

    fn start_registered(&mut self) {
        self.0.hotkey_retry.said = None;
    }

    fn say_start_refused(&mut self, chord: HotkeyChord, error: &HotkeyError) {
        let reason = match error {
            HotkeyError::TakenByAnotherApp => "another app already uses it".to_owned(),
            other => other.to_string(),
        };
        let line = format!(
            "hexway: the Start hotkey {chord} could not be registered ({reason}); Start \
             still opens from the bar"
        );
        if !self.0.hotkey_failures_quiet() && self.0.hotkey_retry.said.as_ref() != Some(&line) {
            eprintln!("{line}");
            self.0.hotkey_retry.said = Some(line);
        }
    }
}

/// The chord Start keeps when a new one cannot be registered: the one it
/// still holds, else the one let go just before.
pub(super) fn kept_on_failure(
    held: Option<HotkeyChord>,
    released: Option<HotkeyChord>,
) -> Option<HotkeyChord> {
    held.or(released)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::kept_on_failure;
    use crate::config::{HotkeyChord, HotkeyKey};

    #[test]
    fn a_refused_chord_keeps_the_one_held_else_the_one_just_let_go() {
        let chord = |key| HotkeyChord {
            control: true,
            alt: false,
            shift: true,
            key,
        };
        let (space, nine) = (chord(HotkeyKey::Space), chord(HotkeyKey::Function(9)));
        assert_eq!(kept_on_failure(Some(space), Some(nine)), Some(space));
        assert_eq!(kept_on_failure(None, Some(nine)), Some(nine));
        assert_eq!(kept_on_failure(None, None), None);
    }
}
