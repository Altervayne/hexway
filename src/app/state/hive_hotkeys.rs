//! Hive hotkeys: one per hive that names a `hotkey`, and the `[hives]`
//! "Put windows back" hotkey, none by default, registered on the host and
//! kept in step with the settings; Quiet mode's, a routine's, a module's, the
//! history's, the quick ring's, the tray's panel's, only while Hexway holds the
//! tray, and the dock's step, only while a screen has a dock.
//! A press grants Hexway the foreground as a click does, so
//! a hive's hotkey brings it forward lead first, and pressing the active hive's
//! own puts the windows back. A chord Start, another hive or another app holds
//! is said once, naming which, and left unregistered.

// -- Crate Imports --
use super::AppState;
use super::hive_state::{HotkeyUse, NumberedHotkey};
use super::hive_words::SUGGESTED_NAME;
use super::shortcut_registry::{HeldHotkey, LiveHotkeys, NumberedHost, registrable, sync_numbered, target_of};
use crate::config::{HotkeyChord, HotkeySetting};
use crate::platform::{HotkeyError, HotkeyRegistration, take_pressed_hotkeys};
use crate::ui::copy::builtin_name;
use crate::ui::settings_copy as copy;

impl AppState {
    /// The numbered hotkeys the settings ask for, in registration order.
    pub(super) fn wanted_hive_hotkeys(&self) -> Vec<(HotkeyUse, HotkeyChord)> {
        registrable(&self.shortcut_sources())
    }

    /// Register the hotkeys the settings ask for; one held already stays. The
    /// quick ring's mouse side button follows with them.
    pub(super) fn sync_hive_hotkeys(&mut self) {
        // A module's own program registers no hotkey.
        if self.role.is_module() {
            return;
        }
        let wanted = self.wanted_hive_hotkeys();
        let start = match self.settings.effective.start_hotkey {
            HotkeySetting::Chord(chord) => Some(chord),
            HotkeySetting::Off => None,
        };
        sync_numbered(&mut LiveHotkeys(self), wanted, start);
        self.sync_side_button();
    }

    /// What a hotkey is for, as its refusal names it.
    pub(super) fn hotkey_owner(&self, usage: &HotkeyUse) -> String {
        match usage {
            HotkeyUse::PutBack => self.catalog().text(copy::HOLDER_PUT_BACK).to_owned(),
            HotkeyUse::Quiet => self.catalog().text(copy::HOLDER_QUIET).to_owned(),
            HotkeyUse::Tray => self.catalog().text(copy::HOLDER_TRAY).to_owned(),
            HotkeyUse::DockStep => self.catalog().text(copy::HOLDER_DOCK_STEP).to_owned(),
            HotkeyUse::History => self.catalog().text(copy::HOLDER_HISTORY).to_owned(),
            HotkeyUse::QuickRing => self.catalog().text(copy::HOLDER_RING).to_owned(),
            HotkeyUse::Measure => builtin_name("measure").map_or_else(String::new, |name| self.catalog().text(name).to_owned()),
            HotkeyUse::Pick => builtin_name("pick_colour").map_or_else(String::new, |name| self.catalog().text(name).to_owned()),
            HotkeyUse::Snap => builtin_name("snip").map_or_else(String::new, |name| self.catalog().text(name).to_owned()),
            HotkeyUse::Clipboard => self.catalog().text(copy::BOARD_HOTKEY_STEP).to_owned(),
            HotkeyUse::Hive(id) => self.hive_named(id).map_or_else(
                || format!("hive.{id}"),
                |hive| hive.name_or(self.catalog().text(SUGGESTED_NAME)).to_owned(),
            ),
            HotkeyUse::Routine(id) => self.routine_name_of(id),
        }
    }

    /// A routine's name as shown, by id.
    pub(super) fn routine_name_of(&self, id: &str) -> String {
        let routine = self
            .settings
            .session
            .store()
            .start()
            .routines()
            .iter()
            .find(|routine| routine.id == id)
            .map(|routine| routine.name.clone());
        match routine {
            Some(name) => crate::ui::copy::routine_name(&name, self.catalog()),
            None => format!("routine.{id}"),
        }
    }

    /// Bring the hive `id` forward in its own mode, or put the windows back
    /// when it is the active one: its hotkey's press, or its pick on the
    /// quick ring. Call only while handling the input that gives Hexway the
    /// foreground.
    pub(super) fn toggle_hive(&mut self, id: &str) {
        if self.hives.active.as_deref() == Some(id) {
            self.put_windows_back();
        } else if let Some(hive) = self.hive_named(id) {
            let mode = hive.mode_or(self.settings.effective.hives.default_mode);
            self.bring_hive_forward_from(None, &hive, mode);
        }
    }

    /// Numbered hotkeys were pressed: do what each is for, in order.
    pub(super) fn on_numbered_hotkeys(&mut self) {
        for press in take_pressed_hotkeys() {
            let usage = self
                .hives
                .hotkeys
                .iter()
                .find(|hotkey| hotkey.number == press.number)
                .map(|hotkey| hotkey.usage.clone());
            if self.recording_shortcut() {
                if let Some(usage) = &usage {
                    self.hotkey_heard_while_recording(target_of(usage));
                }
                continue;
            }
            match usage {
                Some(HotkeyUse::PutBack) => self.put_windows_back(),
                Some(HotkeyUse::Quiet) => self.toggle_quiet(),
                Some(HotkeyUse::Tray) => self.open_tray_panel_by_keyboard(),
                Some(HotkeyUse::DockStep) => self.on_dock_step(),
                Some(HotkeyUse::History) => self.open_history_panel_by_keyboard(),
                Some(HotkeyUse::QuickRing) => self.on_ring_shortcut(press),
                Some(HotkeyUse::Hive(id)) => self.toggle_hive(&id),
                Some(HotkeyUse::Routine(id)) => self.run_record(&format!("routine.{id}")),
                Some(HotkeyUse::Measure) => self.toggle_measure(),
                Some(HotkeyUse::Pick) => self.toggle_pick(),
                Some(HotkeyUse::Snap) => {
                    eprintln!("hexway: Hexsnap's own hotkey arrived, so Hexsnap is asked to open or close");
                    self.toggle_snap();
                }
                Some(HotkeyUse::Clipboard) => self.toggle_board(),
                None => {}
            }
        }
    }
}

impl HeldHotkey for NumberedHotkey {
    fn usage(&self) -> &HotkeyUse {
        &self.usage
    }

    fn chord(&self) -> HotkeyChord {
        self.chord
    }

    fn number(&self) -> u16 {
        self.number
    }
}

impl NumberedHost for LiveHotkeys<'_> {
    type Held = NumberedHotkey;

    fn held(&self) -> &[NumberedHotkey] {
        &self.0.hives.hotkeys
    }

    fn held_mut(&mut self) -> &mut Vec<NumberedHotkey> {
        &mut self.0.hives.hotkeys
    }

    fn owner(&self, usage: &HotkeyUse) -> String {
        self.0.hotkey_owner(usage)
    }

    fn register(&mut self, number: u16, usage: HotkeyUse, chord: HotkeyChord) -> Result<(), HotkeyError> {
        let registration = HotkeyRegistration::register_numbered(self.0.host.handle(), number, chord)?;
        self.0.hives.hotkeys.push(NumberedHotkey { number, usage, chord, _registration: registration });
        Ok(())
    }

    fn say_refused(&mut self, usage: &HotkeyUse, chord: HotkeyChord, reason: &str) {
        let what = self.0.hotkey_owner(usage);
        let line =
            format!("hexway: the hotkey {chord} for {what} could not be registered ({reason})");
        if !self.0.hotkey_failures_quiet() && !self.0.hives.hotkey_failures.contains(&line) {
            eprintln!("{line}");
            self.0.hives.hotkey_failures.push(line);
        }
    }
}

/// The lowest number no held hotkey has: one allocator for every numbered
/// hotkey, a hive's, a routine's or a screen tool's.
pub(super) fn free_number(held: impl Iterator<Item = u16> + Clone) -> u16 {
    (0..u16::MAX).find(|number| !held.clone().any(|taken| taken == *number)).unwrap_or(0)
}

/// Why `chord` cannot be registered before Windows is even asked: Start's
/// hotkey is `start`, and `taken` names each chord a hive or put back holds.
pub(super) fn clash_of(
    chord: HotkeyChord,
    start: Option<HotkeyChord>,
    taken: &[(String, HotkeyChord)],
) -> Option<String> {
    if start == Some(chord) {
        return Some("Start's hotkey already uses it".to_owned());
    }
    taken
        .iter()
        .find(|(_, held)| *held == chord)
        .map(|(owner, _)| format!("the hotkey for {owner} already uses it"))
}

/// The chord of what is there only while `open`, the tray's panel or a dock:
/// until then there is nothing to open, and the chord stays other apps'.
pub(super) fn gated_chord(setting: HotkeySetting, open: bool) -> Option<HotkeyChord> {
    match setting {
        HotkeySetting::Chord(chord) if open => Some(chord),
        _ => None,
    }
}
