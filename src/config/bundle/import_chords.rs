//! The shortcuts a setup file brings, screened as the capture box screens a
//! chord pressed: one that does not read, that Windows keeps, or that would
//! take a shortcut apps rely on (Ctrl+C, a bare F5) is left out. One another
//! of Hexway's shortcuts holds (Start's, Put windows back, Quiet mode's, the
//! tray's, a hive's or a routine's) is left out too, never taken from its owner; nor
//! may two that the file brings share a chord. Each left out is listed with
//! whose it was.

// -- Crate Imports --
use super::import::LeftOut;
use crate::config::start::{HotkeyChord, HotkeySetting};

/// Whose a shortcut is: Start's, Put windows back, Quiet mode's, the
/// tray's, the top bar and dock's, the history's, the quick ring's, or a
/// hive's or a routine's, by its id and the name it shows (empty for a routine
/// with none).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChordHolder {
    Start,
    PutBack,
    Quiet,
    Tray,
    DockStep,
    History,
    QuickRing,
    Hive { id: String, name: String },
    Routine { id: String, name: String },
}

/// A chord one of the person's shortcuts holds now, and whose it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeldChord {
    pub holder: ChordHolder,
    pub chord: HotkeyChord,
}

/// The chords held while an import is planned: the person's, then each one
/// the file brings as it is taken.
pub(super) struct ChordScreen {
    held: Vec<HeldChord>,
}

impl ChordScreen {
    pub(super) fn new(held: &[HeldChord]) -> ChordScreen {
        ChordScreen {
            held: held.to_vec(),
        }
    }

    /// Screen `value`, the chord the file gives `holder`: `Some` with the
    /// value to write when it may be taken, else `None`, with what was left
    /// out pushed to `left_out`. Taking the chord of the shortcut it replaces
    /// (Start's for Start's) is no clash.
    pub(super) fn take(
        &mut self,
        holder: ChordHolder,
        value: &str,
        left_out: &mut Vec<LeftOut>,
    ) -> Option<String> {
        // `parse` refuses every chord the capture box refuses for breaking
        // Windows; `discouraged` adds the shortcuts apps rely on.
        let chord = match HotkeySetting::parse(value) {
            Ok(HotkeySetting::Off) => return Some("none".to_owned()),
            Ok(HotkeySetting::Chord(chord)) if chord.discouraged().is_none() => chord,
            _ => {
                left_out.push(LeftOut::Chord {
                    meant_for: holder,
                    chord: value.trim().to_owned(),
                    held_by: None,
                });
                return None;
            }
        };
        let owner = self
            .held
            .iter()
            .find(|held| held.chord == chord && held.holder != holder);
        if let Some(owner) = owner {
            left_out.push(LeftOut::Chord {
                meant_for: holder,
                chord: chord.to_string(),
                held_by: Some(owner.holder.clone()),
            });
            return None;
        }
        self.held.retain(|held| held.holder != holder);
        self.held.push(HeldChord { holder, chord });
        Some(HotkeySetting::Chord(chord).canonical_text())
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{ChordHolder, ChordScreen, HeldChord};
    use crate::config::start::HotkeyChord;

    #[test]
    fn a_chord_apps_rely_on_or_another_shortcut_holds_is_left_out() {
        let held = [HeldChord {
            holder: ChordHolder::Start,
            chord: HotkeyChord::DEFAULT,
        }];
        let mut screen = ChordScreen::new(&held);
        let mut left_out = Vec::new();
        let routine = |id: &str| ChordHolder::Routine {
            id: id.to_owned(),
            name: "Same name".to_owned(),
        };
        for refused in ["ctrl+c", "f5", "alt+f4", "ctrl+alt+k", "win+x", "nonsense"] {
            let routine = routine("r");
            assert_eq!(
                screen.take(routine, refused, &mut left_out),
                None,
                "{refused}"
            );
        }
        assert_eq!(
            screen.take(ChordHolder::PutBack, "ctrl+shift+space", &mut left_out),
            None,
            "Start holds it"
        );
        assert_eq!(
            screen.take(ChordHolder::Start, "ctrl+shift+space", &mut left_out),
            Some("ctrl+shift+space".to_owned()),
            "Start's own chord is Start's to keep"
        );
        assert!(
            screen
                .take(routine("a"), "ctrl+alt+f9", &mut left_out)
                .is_some()
        );
        assert_eq!(
            screen.take(routine("b"), "ctrl+alt+f9", &mut left_out),
            None
        );
        assert_eq!(left_out.len(), 8);
    }

    #[test]
    fn quiet_mode_s_shortcut_is_screened_against_every_holder() {
        let held = [HeldChord { holder: ChordHolder::Start, chord: HotkeyChord::DEFAULT }];
        let mut screen = ChordScreen::new(&held);
        let mut left_out = Vec::new();
        assert_eq!(screen.take(ChordHolder::Quiet, "ctrl+shift+space", &mut left_out), None, "Start holds it");
        assert_eq!(screen.take(ChordHolder::Quiet, "win+q", &mut left_out), None);
        assert_eq!(screen.take(ChordHolder::Quiet, "ctrl+alt+f8", &mut left_out), Some("ctrl+alt+f8".to_owned()));
        assert_eq!(screen.take(ChordHolder::PutBack, "ctrl+alt+f8", &mut left_out), None, "Quiet mode holds it now");
        assert_eq!(left_out.len(), 3);
    }

    #[test]
    fn the_tray_s_shortcut_is_screened_against_every_holder_and_holds_its_own() {
        let chord = |text: &str| match crate::config::start::HotkeySetting::parse(text) {
            Ok(crate::config::start::HotkeySetting::Chord(chord)) => chord,
            other => panic!("{text}: {other:?}"),
        };
        let held = [
            HeldChord { holder: ChordHolder::Start, chord: HotkeyChord::DEFAULT },
            HeldChord { holder: ChordHolder::Quiet, chord: chord("ctrl+shift+q") },
        ];
        let mut screen = ChordScreen::new(&held);
        let mut left_out = Vec::new();
        assert_eq!(screen.take(ChordHolder::Tray, "ctrl+shift+space", &mut left_out), None, "Start holds it");
        assert_eq!(screen.take(ChordHolder::Tray, "ctrl+shift+q", &mut left_out), None, "Quiet mode holds it");
        assert_eq!(screen.take(ChordHolder::Tray, "win+b", &mut left_out), None, "Win+B stays Windows'");
        assert_eq!(screen.take(ChordHolder::Tray, "ctrl+c", &mut left_out), None, "apps rely on it");
        assert_eq!(screen.take(ChordHolder::Tray, "ctrl+shift+b", &mut left_out), Some("ctrl+shift+b".to_owned()));
        assert_eq!(screen.take(ChordHolder::Quiet, "ctrl+shift+b", &mut left_out), None, "the tray holds it now");
        assert_eq!(left_out.len(), 5);
    }
}
