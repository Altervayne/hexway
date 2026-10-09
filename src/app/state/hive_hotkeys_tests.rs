//! A hive hotkey refused inside Hexway says what holds its chord: Start's
//! hotkey, or another hive's, before Windows is asked.

#[cfg(test)]
mod tests {
    use crate::app::state::hive_hotkeys::clash_of;
    use crate::config::HotkeyChord;

    fn other() -> HotkeyChord {
        HotkeyChord {
            alt: !HotkeyChord::DEFAULT.alt,
            ..HotkeyChord::DEFAULT
        }
    }

    #[test]
    fn a_chord_start_holds_names_start() {
        assert_eq!(
            clash_of(HotkeyChord::DEFAULT, Some(HotkeyChord::DEFAULT), &[]),
            Some("Start's hotkey already uses it".to_owned())
        );
        assert_eq!(clash_of(HotkeyChord::DEFAULT, None, &[]), None);
    }

    #[test]
    fn a_chord_another_hive_holds_names_that_hive() {
        let taken = [("Writing".to_owned(), other())];
        assert_eq!(
            clash_of(other(), Some(HotkeyChord::DEFAULT), &taken),
            Some("the hotkey for Writing already uses it".to_owned())
        );
        assert_eq!(clash_of(HotkeyChord::DEFAULT, None, &taken), None);
    }
}
