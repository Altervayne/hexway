//! Recording a shortcut, key by key. Esc alone cancels; modifiers going down
//! show as they are held; a key that is not a modifier ends the recording
//! with the chord, or with why it is refused: a Win chord stays Windows',
//! Ctrl+Alt with a character is AltGr on many keyboards, the chords Windows
//! itself answers, and the chords that would take a common key from every
//! app. Releasing the modifiers with no key changes nothing.

// -- Crate Imports --
use super::copy;
use super::rows::RowId;
use crate::config::{ChordConcern, HotkeyChord, HotkeyKey};
use crate::locale::Catalog;
use crate::ui::copy::Phrase;

/// A key, as a recorded shortcut reads it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChordKey {
    /// Shift, Ctrl, Alt or a Win key.
    Modifier,
    /// An upper-case ASCII letter.
    Letter(u8),
    /// An ASCII digit.
    Digit(u8),
    Function(u8),
    Space,
    Escape,
    Tab,
    /// Enter.
    Command,
    /// Keys a shortcut cannot end on, which Find by keys can still read.
    Backspace,
    Up,
    Down,
    Left,
    Right,
    Plus,
    Minus,
    PrintScreen,
    Other,
}

/// A key going down or up while a shortcut records.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChordKeyEvent {
    pub key: ChordKey,
    pub control: bool,
    pub alt: bool,
    pub shift: bool,
    pub windows: bool,
    pub released: bool,
}

/// A recording under way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) struct Capture {
    pub(in crate::ui) row: RowId,
    /// The modifiers held now, to show as they go down.
    pub(in crate::ui) held: [bool; 4],
}

/// What one key does to a recording.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::ui) enum CaptureStep {
    Listening,
    Cancelled,
    Recorded(HotkeyChord),
    Refused(Phrase),
    /// Tab: the focus leaves the box, backward with Shift, and nothing is
    /// recorded.
    Left {
        backward: bool,
    },
}

impl Capture {
    pub(in crate::ui) fn new(row: RowId) -> Capture {
        Capture {
            row,
            held: [false; 4],
        }
    }

    /// The modifiers held, as keycaps.
    pub(in crate::ui) fn held_names<'catalog>(
        &self,
        catalog: &'catalog Catalog,
    ) -> Vec<&'catalog str> {
        [
            copy::KEY_CTRL,
            copy::KEY_ALT,
            copy::KEY_SHIFT,
            copy::KEY_WIN,
        ]
        .into_iter()
        .zip(self.held)
        .filter(|(_, held)| *held)
        .map(|(name, _)| catalog.text(name))
        .collect()
    }

    /// Fold one key in.
    pub(in crate::ui) fn key(&mut self, event: ChordKeyEvent) -> CaptureStep {
        self.held = [event.control, event.alt, event.shift, event.windows];
        if event.released {
            return CaptureStep::Listening;
        }
        let bare = !(event.control || event.alt || event.shift || event.windows);
        let key = match event.key {
            ChordKey::Modifier => return CaptureStep::Listening,
            ChordKey::Escape if bare => return CaptureStep::Cancelled,
            ChordKey::Tab => {
                return CaptureStep::Left {
                    backward: event.shift,
                };
            }
            ChordKey::Letter(code) => HotkeyKey::Letter(code),
            ChordKey::Digit(code) => HotkeyKey::Digit(code),
            ChordKey::Function(number) => HotkeyKey::Function(number),
            ChordKey::Space => HotkeyKey::Space,
            ChordKey::Escape => {
                return CaptureStep::Refused(Phrase::new(copy::ESCAPE_BELONGS_TO_WINDOWS));
            }
            ChordKey::Command
            | ChordKey::Backspace
            | ChordKey::Up
            | ChordKey::Down
            | ChordKey::Left
            | ChordKey::Right
            | ChordKey::Plus
            | ChordKey::Minus
            | ChordKey::PrintScreen
            | ChordKey::Other => {
                return CaptureStep::Refused(Phrase::new(copy::ENDS_ON_A_KEY));
            }
        };
        let chord = HotkeyChord {
            control: event.control,
            alt: event.alt,
            shift: event.shift,
            key,
        };
        match refusal(chord, event.windows) {
            Some(reason) => CaptureStep::Refused(reason),
            None => CaptureStep::Recorded(chord),
        }
    }
}

/// Why the capture refuses `chord`, if it does.
fn refusal(chord: HotkeyChord, windows: bool) -> Option<Phrase> {
    if windows {
        return Some(Phrase::new(copy::WIN_KEY_STAYS));
    }
    let character = matches!(chord.key, HotkeyKey::Letter(_) | HotkeyKey::Digit(_));
    if chord.control && chord.alt && character {
        return Some(Phrase::new(copy::ALTGR_CHARACTER).with_key("key", chord.key));
    }
    if chord.key == HotkeyKey::Function(12) {
        return Some(Phrase::new(copy::F12_FOR_DEBUGGERS));
    }
    if chord.alt && !chord.control {
        match chord.key {
            HotkeyKey::Function(4) => return Some(Phrase::new(copy::ALT_F4_CLOSES)),
            HotkeyKey::Space => return Some(Phrase::new(copy::ALT_SPACE_MENU)),
            _ => {}
        }
    }
    let template = match chord.discouraged()? {
        ChordConcern::CommonShortcut => copy::COMMON_SHORTCUT,
        ChordConcern::FunctionKeyAlone => copy::FUNCTION_KEY_ALONE,
        ChordConcern::SpaceWithOneModifier => copy::SPACE_WITH_ONE_MODIFIER,
    };
    Some(Phrase::new(template).with_chord("chord", chord))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Capture, CaptureStep, ChordKey, ChordKeyEvent};
    use crate::config::HotkeySetting;
    use crate::locale::Catalog;
    use crate::ui::settings::rows::RowId;

    fn press(key: ChordKey, modifiers: &str) -> ChordKeyEvent {
        ChordKeyEvent {
            key,
            control: modifiers.contains('c'),
            alt: modifiers.contains('a'),
            shift: modifiers.contains('s'),
            windows: modifiers.contains('w'),
            released: false,
        }
    }

    fn step(key: ChordKey, modifiers: &str) -> CaptureStep {
        Capture::new(RowId::StartHotkey).key(press(key, modifiers))
    }

    fn refused(step: &CaptureStep) -> bool {
        matches!(step, CaptureStep::Refused(_))
    }

    #[test]
    fn every_chord_recorded_reads_back_from_its_text_and_no_win_chord_is_recorded() {
        let keys = [
            ChordKey::Letter(b'K'),
            ChordKey::Digit(b'3'),
            ChordKey::Space,
            ChordKey::Function(1),
            ChordKey::Function(4),
            ChordKey::Function(11),
            ChordKey::Function(12),
            ChordKey::Function(13),
        ];
        for key in keys {
            for bits in 0..16u8 {
                let held: String = [(1, 'c'), (2, 'a'), (4, 's'), (8, 'w')]
                    .into_iter()
                    .filter(|(bit, _)| bits & bit != 0)
                    .map(|(_, letter)| letter)
                    .collect();
                let CaptureStep::Recorded(chord) = step(key, &held) else {
                    continue;
                };
                assert!(bits & 8 == 0, "{key:?} with Win was recorded");
                let text = HotkeySetting::Chord(chord).canonical_text();
                assert_eq!(
                    HotkeySetting::parse(&text),
                    Ok(HotkeySetting::Chord(chord)),
                    "{text}"
                );
            }
        }
    }

    #[test]
    fn a_safe_chord_is_recorded_and_esc_alone_cancels() {
        let CaptureStep::Recorded(chord) = step(ChordKey::Letter(b'K'), "cs") else {
            panic!("recorded");
        };
        assert_eq!(chord.to_string(), "Ctrl+Shift+K");
        assert_eq!(step(ChordKey::Escape, ""), CaptureStep::Cancelled);
        assert_eq!(step(ChordKey::Modifier, "c"), CaptureStep::Listening);
        assert!(matches!(
            step(ChordKey::Function(13), ""),
            CaptureStep::Recorded(_)
        ));
    }

    #[test]
    fn the_chords_that_break_windows_or_take_common_keys_are_refused() {
        for (key, modifiers) in [
            (ChordKey::Letter(b'S'), "cw"),
            (ChordKey::Letter(b'K'), "ca"),
            (ChordKey::Function(4), "a"),
            (ChordKey::Space, "a"),
            (ChordKey::Space, "as"),
            (ChordKey::Function(12), ""),
            (ChordKey::Letter(b'T'), "c"),
            (ChordKey::Letter(b'T'), "s"),
            (ChordKey::Function(5), ""),
            (ChordKey::Space, "c"),
            (ChordKey::Command, "cs"),
            (ChordKey::Escape, "c"),
        ] {
            assert!(refused(&step(key, modifiers)), "{key:?} {modifiers}");
        }
    }

    #[test]
    fn the_held_modifiers_show_until_they_come_up() {
        let mut capture = Capture::new(RowId::StartHotkey);
        capture.key(press(ChordKey::Modifier, "cs"));
        assert_eq!(capture.held_names(Catalog::english()), ["Ctrl", "Shift"]);
        let released = ChordKeyEvent {
            released: true,
            ..press(ChordKey::Modifier, "")
        };
        assert_eq!(capture.key(released), CaptureStep::Listening);
        assert!(capture.held_names(Catalog::english()).is_empty());
    }
}
