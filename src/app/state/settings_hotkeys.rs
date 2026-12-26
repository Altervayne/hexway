//! Hotkeys set from the settings window. Recording puts the window in its
//! raw key mode for at most 10 s; Hexway's own hotkeys stay registered, so
//! pressing one while it records is heard as that chord being taken, not
//! acted on. A recorded chord is checked before anything changes, against
//! every hotkey in either settings file: one already holding it is named,
//! with an offer to move it here when both are kept in one file; one another
//! app holds is refused by Windows and said. Each change is one step of the
//! file its hotkey is kept in.

// -- Crate Imports --
use super::AppState;
use super::hexpick_files::file_of;
use super::settings_window::Pane;
use super::timers::{
    SETTINGS_STATUS, SETTINGS_STATUS_TIMER, SHORTCUT_CAPTURE, SHORTCUT_CAPTURE_TIMER,
};
use super::setup::hotkey_operation;
use crate::config::{HotkeyChord, HotkeySetting};
use crate::platform::{HotkeyError, probe_hotkey};
use crate::ui::HotkeyTarget;
use crate::ui::copy::Phrase;
use crate::ui::settings_copy as copy;

impl AppState {
    /// Whether the settings window or the editor window is recording a
    /// shortcut.
    pub(super) fn recording_shortcut(&self) -> bool {
        self.settings_app.capturing_pane().is_some()
    }

    /// Recording began: raw keys, and a limit on how long it listens.
    pub(super) fn begin_shortcut_capture(&mut self) {
        let Some(instance) = self.settings_app.acting_mut() else {
            return;
        };
        instance.handle.set_key_capture(true);
        let _ = self
            .host
            .handle()
            .start_interval_timer(SHORTCUT_CAPTURE_TIMER, SHORTCUT_CAPTURE);
        self.follow_side_gate();
    }

    /// Recording ended: keys type and close windows again.
    pub(super) fn stop_shortcut_capture(&mut self) {
        self.host.handle().stop_timer(SHORTCUT_CAPTURE_TIMER);
        for pane in Pane::ALL {
            if let Some(instance) = self.settings_app.pane(pane) {
                instance.handle.set_key_capture(false);
            }
        }
        self.follow_side_gate();
    }

    /// No key came in time.
    pub(super) fn on_shortcut_capture_timeout(&mut self) {
        self.host.handle().stop_timer(SHORTCUT_CAPTURE_TIMER);
        if let Some(pane) = self.settings_app.capturing_pane() {
            self.settings_app.acting = pane;
        }
        self.with_settings_view(|view| view.end_capture());
        self.follow_side_gate();
    }

    /// One of Hexway's hotkeys fired while a shortcut records: say whose it
    /// is instead of doing it.
    pub(super) fn hotkey_heard_while_recording(&mut self, owner: HotkeyTarget) {
        if let Some(pane) = self.settings_app.capturing_pane() {
            self.settings_app.acting = pane;
        }
        if let HotkeySetting::Chord(chord) = self.hotkey_of(&owner) {
            self.with_settings_view(|view| view.chord_held(chord));
        }
    }

    /// A chord was recorded for `target`.
    pub(super) fn apply_recorded_chord(&mut self, target: HotkeyTarget, chord: HotkeyChord) {
        if self.hotkey_of(&target) == HotkeySetting::Chord(chord) {
            self.refuse_in_settings(Phrase::new(copy::ALREADY_THIS_SHORTCUT), None);
            return;
        }
        if let Some(owner) = self.owner_of(chord).filter(|owner| *owner != target) {
            let reason = copy::held_by(&owner, chord, &self.hive_name(&owner));
            let swap = self.can_move_chord(&owner, &target).then_some(chord);
            self.refuse_in_settings(reason, swap);
            return;
        }
        if let Err(HotkeyError::TakenByAnotherApp) = probe_hotkey(self.host.handle(), chord) {
            let reason = match self.hotkey_of(&target) {
                HotkeySetting::Chord(current) => {
                    Phrase::new(copy::TAKEN_BY_ANOTHER_APP).with_chord("current", current)
                }
                HotkeySetting::Off => Phrase::new(copy::TAKEN_BY_ANOTHER_APP_NONE),
            }
            .with_chord("chord", chord);
            self.refuse_in_settings(reason, None);
            return;
        }
        let label = self.hotkey_step(&target, chord);
        let operation = hotkey_operation(&target, HotkeySetting::Chord(chord));
        self.commit_hotkey_change(&target, label, vec![operation]);
    }

    /// Move `chord` from the hotkey holding it to `target`, as one step. The
    /// two are kept in one file; a chord held in the other file is only
    /// named, never moved.
    pub(super) fn take_chord(&mut self, target: HotkeyTarget, chord: HotkeyChord) {
        let owner = self.owner_of(chord).filter(|owner| file_of(owner) == file_of(&target));
        let Some(owner) = owner else {
            self.apply_recorded_chord(target, chord);
            return;
        };
        let label = self.hotkey_step(&target, chord);
        let operations = vec![
            hotkey_operation(&owner, HotkeySetting::Off),
            hotkey_operation(&target, HotkeySetting::Chord(chord)),
        ];
        self.commit_hotkey_change(&target, label, operations);
    }

    /// Clear `target`'s hotkey.
    pub(super) fn clear_hotkey(&mut self, target: HotkeyTarget) {
        let label = self.with_hotkey_name(Phrase::new(copy::STEP_HOTKEY_CLEARED), &target);
        let operation = hotkey_operation(&target, HotkeySetting::Off);
        self.commit_hotkey_change(&target, label, vec![operation]);
    }

    /// Say `words` on the status line with an Undo that walks back the step
    /// numbered `serial`, for as long as Undo is offered.
    pub(super) fn announce_with_undo(&mut self, words: Phrase, serial: u64) {
        self.announce_in_settings(words, Some(serial));
        let _ = self
            .host
            .handle()
            .start_interval_timer(SETTINGS_STATUS_TIMER, SETTINGS_STATUS);
    }

    /// A settings line's Undo has had its time.
    pub(super) fn on_settings_status_timer(&mut self) {
        self.host.handle().stop_timer(SETTINGS_STATUS_TIMER);
        for pane in Pane::ALL {
            if let Some(instance) = self.settings_app.pane_mut(pane) {
                if instance.view.expire_status_action(std::time::Instant::now()) {
                    instance.handle.invalidate_all();
                }
            }
        }
    }

    fn refuse_in_settings(&mut self, reason: Phrase, swap: Option<HotkeyChord>) {
        if let Some(instance) = self.settings_app.acting_mut() {
            instance.view.refuse_chord(reason, swap);
            instance.handle.invalidate_all();
        }
    }
}
