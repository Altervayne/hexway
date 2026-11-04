//! Hive hotkeys: one per hive that names a `hotkey`, and the `[hives]`
//! "Put windows back" hotkey, none by default, registered on the host and
//! kept in step with the settings; Quiet mode's, a routine's, Hexspan's, and
//! the tray's panel's, that one only while Hexway holds the tray. A press grants Hexway the foreground as a
//! click does, so a hive's hotkey brings it forward lead first, and pressing
//! the active hive's own puts the windows back. A chord Start, another hive
//! or another app holds is said once, naming which, and left unregistered.

// -- Crate Imports --
use super::AppState;
use super::hive_state::{HotkeyUse, NumberedHotkey};
use super::hive_words::SUGGESTED_NAME;
use crate::config::{HotkeyChord, HotkeySetting};
use crate::platform::{HotkeyError, HotkeyRegistration, take_pressed_hotkeys};
use crate::ui::HotkeyTarget;
use crate::ui::copy::builtin_name;
use crate::ui::settings_copy as copy;

impl AppState {
    /// The put-back and hive hotkeys the settings ask for.
    pub(super) fn wanted_hive_hotkeys(&self) -> Vec<(HotkeyUse, HotkeyChord)> {
        let mut wanted: Vec<(HotkeyUse, HotkeyChord)> = Vec::new();
        if let HotkeySetting::Chord(chord) = self.settings.effective.hives.put_back_hotkey {
            wanted.push((HotkeyUse::PutBack, chord));
        }
        if let HotkeySetting::Chord(chord) = self.settings.effective.quiet.hotkey {
            wanted.push((HotkeyUse::Quiet, chord));
        }
        if let Some(chord) = tray_chord(self.settings.effective.tray.hotkey, self.tray.role.holds()) {
            wanted.push((HotkeyUse::Tray, chord));
        }
        if let Some(chord) = self.screen_tool.hotkey() {
            wanted.push((HotkeyUse::Measure, chord));
        }
        if let Some(chord) = self.screen_tool.pick_hotkey() {
            wanted.push((HotkeyUse::Pick, chord));
        }
        for hive in self.settings.session.store().hives() {
            if let HotkeySetting::Chord(chord) = hive.hotkey {
                wanted.push((HotkeyUse::Hive(hive.id.clone()), chord));
            }
        }
        for routine in self.settings.session.store().start().routines() {
            if let (HotkeySetting::Chord(chord), true) = (routine.hotkey, routine.usable) {
                wanted.push((HotkeyUse::Routine(routine.id.clone()), chord));
            }
        }
        wanted
    }

    /// Register the hotkeys the settings ask for; one held already stays.
    pub(super) fn sync_hive_hotkeys(&mut self) {
        let wanted = self.wanted_hive_hotkeys();
        self.hives.hotkeys.retain(|held| {
            wanted
                .iter()
                .any(|(usage, chord)| *usage == held.usage && *chord == held.chord)
        });
        let start = match self.settings.effective.start_hotkey {
            HotkeySetting::Chord(chord) => Some(chord),
            HotkeySetting::Off => None,
        };
        let mut taken: Vec<(String, HotkeyChord)> = self
            .hives
            .hotkeys
            .iter()
            .map(|hotkey| (self.hotkey_owner(&hotkey.usage), hotkey.chord))
            .collect();
        for (usage, chord) in wanted {
            let held = self
                .hives
                .hotkeys
                .iter()
                .any(|hotkey| hotkey.usage == usage && hotkey.chord == chord);
            if held {
                continue;
            }
            if let Some(reason) = clash_of(chord, start, &taken) {
                self.say_hotkey_refused(&usage, chord, &reason);
                continue;
            }
            let number = free_number(self.hives.hotkeys.iter().map(|hotkey| hotkey.number));
            match HotkeyRegistration::register_numbered(self.host.handle(), number, chord) {
                Ok(registration) => {
                    taken.push((self.hotkey_owner(&usage), chord));
                    self.hives.hotkeys.push(NumberedHotkey {
                        number,
                        usage,
                        chord,
                        _registration: registration,
                    });
                }
                Err(error) => self.say_hotkey_refused(&usage, chord, &reason_of(&error)),
            }
        }
    }

    /// What a hotkey is for, as its refusal names it.
    fn hotkey_owner(&self, usage: &HotkeyUse) -> String {
        match usage {
            HotkeyUse::PutBack => self.catalog().text(copy::HOLDER_PUT_BACK).to_owned(),
            HotkeyUse::Quiet => self.catalog().text(copy::HOLDER_QUIET).to_owned(),
            HotkeyUse::Tray => self.catalog().text(copy::HOLDER_TRAY).to_owned(),
            HotkeyUse::Measure => builtin_name("measure").map_or_else(String::new, |name| self.catalog().text(name).to_owned()),
            HotkeyUse::Pick => builtin_name("pick_colour").map_or_else(String::new, |name| self.catalog().text(name).to_owned()),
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

    /// Say once that `chord` could not be registered for `usage`, and why.
    fn say_hotkey_refused(&mut self, usage: &HotkeyUse, chord: HotkeyChord, reason: &str) {
        let what = self.hotkey_owner(usage);
        let line =
            format!("hexway: the hotkey {chord} for {what} could not be registered ({reason})");
        if !self.hotkey_failures_quiet() && !self.hives.hotkey_failures.contains(&line) {
            eprintln!("{line}");
            self.hives.hotkey_failures.push(line);
        }
    }

    /// Numbered hotkeys were pressed: do what each is for, in order.
    pub(super) fn on_numbered_hotkeys(&mut self) {
        for number in take_pressed_hotkeys() {
            let usage = self
                .hives
                .hotkeys
                .iter()
                .find(|hotkey| hotkey.number == number)
                .map(|hotkey| hotkey.usage.clone());
            if self.recording_shortcut() {
                match usage {
                    Some(HotkeyUse::PutBack) => {
                        self.hotkey_heard_while_recording(HotkeyTarget::PutBack)
                    }
                    Some(HotkeyUse::Quiet) => self.hotkey_heard_while_recording(HotkeyTarget::Quiet),
                    Some(HotkeyUse::Tray) => self.hotkey_heard_while_recording(HotkeyTarget::Tray),
                    Some(HotkeyUse::Hive(id)) => {
                        self.hotkey_heard_while_recording(HotkeyTarget::Hive(id))
                    }
                    Some(HotkeyUse::Routine(id)) => {
                        self.hotkey_heard_while_recording(HotkeyTarget::Routine(id))
                    }
                    Some(HotkeyUse::Measure) => self.hotkey_heard_while_recording(HotkeyTarget::Measure),
                    Some(HotkeyUse::Pick) => self.hotkey_heard_while_recording(HotkeyTarget::Pick),
                    None => {}
                }
                continue;
            }
            match usage {
                Some(HotkeyUse::PutBack) => self.put_windows_back(),
                Some(HotkeyUse::Quiet) => self.toggle_quiet(),
                Some(HotkeyUse::Tray) => self.open_tray_panel_by_keyboard(),
                Some(HotkeyUse::Hive(id)) => {
                    if self.hives.active.as_deref() == Some(id.as_str()) {
                        self.put_windows_back();
                    } else if let Some(hive) = self.hive_named(&id) {
                        let mode = hive.mode_or(self.settings.effective.hives.default_mode);
                        self.bring_hive_forward_from(None, &hive, mode);
                    }
                }
                Some(HotkeyUse::Routine(id)) => self.run_record(&format!("routine.{id}")),
                Some(HotkeyUse::Measure) => self.toggle_measure(),
                Some(HotkeyUse::Pick) => self.toggle_pick(),
                None => {}
            }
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

/// The tray panel's chord, wanted only while Hexway holds the tray: until
/// then there is no panel, and the chord stays other apps'.
pub(super) fn tray_chord(setting: HotkeySetting, tray_held: bool) -> Option<HotkeyChord> {
    match setting {
        HotkeySetting::Chord(chord) if tray_held => Some(chord),
        _ => None,
    }
}

/// Why Windows refused a chord.
fn reason_of(error: &HotkeyError) -> String {
    match error {
        HotkeyError::TakenByAnotherApp => "another app already uses it".to_owned(),
        other => other.to_string(),
    }
}
