//! A shortcut being recorded, key by key, and how it ends: a chord handed to
//! the application, Esc or a refusal said under the row, the window losing
//! the focus, or no key in time. One of Hexway's own hotkeys pressed while it
//! records is heard as that chord recorded, so its owner is named and the
//! chord can be moved here.

// -- Crate Imports --
use super::SettingsView;
use super::capture::{CaptureStep, ChordKeyEvent};
use super::outcome::{SettingsAction, SettingsOutcome};
use super::rows::RowId;
use super::shortcut_list::Find;
use super::target::Target;
use crate::config::HotkeyChord;
use crate::ui::copy::Phrase;

impl SettingsView {
    /// A key while a shortcut records.
    pub fn on_chord_key(&mut self, event: ChordKeyEvent) -> SettingsOutcome {
        let Some(capture) = self.capture.as_mut() else {
            return SettingsOutcome::unchanged();
        };
        let row = capture.row;
        if row == RowId::ShortcutFind {
            return self.find_key(event);
        }
        match capture.key(event) {
            CaptureStep::Listening => SettingsOutcome::redraw(true),
            CaptureStep::Cancelled => self.end_capture_with(None),
            CaptureStep::Refused(reason) => self.end_capture_with(Some((row, reason))),
            CaptureStep::Left { backward } => {
                let ended = self.end_capture_with(None);
                self.focus = Some(Target::HotkeyChange(row));
                self.move_focus(!backward);
                ended
            }
            CaptureStep::Recorded(chord) => self.finish_with_chord(row, chord),
        }
    }

    /// End the recording with nothing recorded: the focus left the window, or
    /// no key came in time.
    pub fn end_capture(&mut self) -> SettingsOutcome {
        if self.capture.is_none() {
            return SettingsOutcome::unchanged();
        }
        self.end_capture_with(None)
    }

    /// One of Hexway's own hotkeys, holding `chord`, was pressed while
    /// recording: the chord is recorded like any other, and the application
    /// says whose it is and offers to move it here.
    pub fn chord_held(&mut self, chord: HotkeyChord) -> SettingsOutcome {
        match self.capture {
            Some(capture) if capture.row == RowId::ShortcutFind => self.find_held(chord),
            Some(capture) => self.finish_with_chord(capture.row, chord),
            None => SettingsOutcome::unchanged(),
        }
    }

    /// The recording on `row` ended with `chord`: the application checks it.
    fn finish_with_chord(&mut self, row: RowId, chord: HotkeyChord) -> SettingsOutcome {
        self.capture = None;
        self.last_captured = Some(row);
        self.note = None;
        match self.hotkey_target(row) {
            Some(target) => SettingsOutcome::action(SettingsAction::Chord { target, chord }),
            None => SettingsOutcome::action(SettingsAction::CaptureEnded),
        }
    }

    /// Say under the recorded row why the application refused its chord, and
    /// offer to take it from its owner when `swap` names it.
    pub fn refuse_chord(&mut self, reason: Phrase, swap: Option<HotkeyChord>) {
        let Some(row) = self.last_captured else {
            return;
        };
        self.note = Some((row, reason));
        self.swap = swap.map(|chord| (row, chord));
    }

    fn end_capture_with(&mut self, note: Option<(RowId, Phrase)>) -> SettingsOutcome {
        if let Some(capture) = self.capture.take() {
            self.last_captured = Some(capture.row);
            // Find by keys that ended with no chord found nothing to show.
            if capture.row == RowId::ShortcutFind && self.model.shortcuts.view.find == Find::Listening {
                self.model.shortcuts.view.find = Find::Idle;
            }
        }
        self.note = note;
        SettingsOutcome::action(SettingsAction::CaptureEnded)
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use crate::config::{BarStyle, HotkeyChord, HotkeyKey};
    use crate::ui::copy::Phrase;
    use crate::ui::settings::capture::{ChordKey, ChordKeyEvent};
    use crate::ui::settings::outcome::{HotkeyTarget, SettingsAction};
    use crate::ui::settings::rows::RowId;
    use crate::ui::settings::target::Target;
    use crate::ui::settings::{SettingsView, test_model};
    use std::time::Instant;

    #[test]
    fn tab_leaves_the_box_and_a_refusal_goes_with_the_page() {
        let mut view = SettingsView::new(
            test_model::model(),
            BarStyle::Premium,
            crate::locale::Catalog::english(),
        );
        let now = Instant::now();
        let row = RowId::PutBackHotkey;
        view.go_to(crate::ui::settings::pages::Page::Hives);
        let cell = crate::render::LogicalRect::default();
        view.hits = vec![
            (cell, Target::HotkeyChange(row)),
            (cell, Target::HotkeyClear(row)),
        ];
        view.activate(Target::HotkeyChange(row), now);
        let tab = ChordKeyEvent {
            key: ChordKey::Tab,
            control: false,
            alt: false,
            shift: false,
            windows: false,
            released: false,
        };
        let left = view.on_chord_key(tab);
        assert_eq!(left.action, SettingsAction::CaptureEnded);
        assert!(view.note.is_none(), "Tab is not refused");
        assert_eq!(view.focus, Some(Target::HotkeyClear(row)));
        view.activate(Target::HotkeyChange(row), now);
        let enter = ChordKeyEvent {
            key: ChordKey::Command,
            ..tab
        };
        view.on_chord_key(enter);
        assert!(view.note.is_some());
        view.go_to(crate::ui::settings::pages::Page::Bar);
        assert!(view.note.is_none());
    }

    #[test]
    fn shift_tab_leaves_the_box_backward() {
        let mut view = SettingsView::new(
            test_model::model(),
            BarStyle::Premium,
            crate::locale::Catalog::english(),
        );
        let now = Instant::now();
        let row = RowId::StartHotkey;
        let cell = crate::render::LogicalRect::default();
        view.hits = vec![
            (cell, Target::HotkeyClear(row)),
            (cell, Target::HotkeyChange(row)),
            (cell, Target::HotkeyTry),
        ];
        view.activate(Target::HotkeyChange(row), now);
        let shift_tab = ChordKeyEvent {
            key: ChordKey::Tab,
            control: false,
            alt: false,
            shift: true,
            windows: false,
            released: false,
        };
        assert_eq!(
            view.on_chord_key(shift_tab).action,
            SettingsAction::CaptureEnded
        );
        assert_eq!(view.focus, Some(Target::HotkeyClear(row)));
    }

    #[test]
    fn a_hexway_chord_pressed_while_recording_is_recorded_and_can_move_here() {
        let mut view = SettingsView::new(
            test_model::model(),
            BarStyle::Premium,
            crate::locale::Catalog::english(),
        );
        let now = Instant::now();
        let row = RowId::PutBackHotkey;
        let started = view.activate(Target::HotkeyChange(row), now);
        assert_eq!(started.action, SettingsAction::CaptureStarted);
        let chord = HotkeyChord {
            control: true,
            alt: false,
            shift: true,
            key: HotkeyKey::Space,
        };
        let heard = view.chord_held(chord);
        let target = HotkeyTarget::PutBack;
        assert_eq!(
            heard.action,
            SettingsAction::Chord {
                target: target.clone(),
                chord
            }
        );
        assert!(!view.capturing());
        let reason = Phrase::new(crate::ui::settings::copy::ALREADY_THIS_SHORTCUT);
        view.refuse_chord(reason, Some(chord));
        let moved = view.activate(Target::HotkeySwap(row), now);
        assert_eq!(moved.action, SettingsAction::TakeChord { target, chord });
    }
}
