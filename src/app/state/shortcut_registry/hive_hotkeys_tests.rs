//! A hive hotkey refused inside Hexway says what holds its chord: Start's
//! hotkey, or another hive's, before Windows is asked. The tray panel's
//! chord is wanted only while Hexway holds the tray.

#[cfg(test)]
mod tests {
    use crate::app::state::hive_hotkeys::{clash_of, free_number, gated_chord};
    use crate::app::state::hive_state::HotkeyUse;
    use crate::config::{HotkeyChord, HotkeySetting};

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

    #[test]
    fn hive_and_screen_tool_hotkeys_draw_distinct_numbers_from_one_allocator() {
        // Registered in the order the settings ask for them, each taking the
        // lowest number free, as the sync does.
        let mut held: Vec<(HotkeyUse, u16)> = Vec::new();
        let usages = [HotkeyUse::Hive("work".to_owned()), HotkeyUse::Measure, HotkeyUse::Pick, HotkeyUse::Hive("music".to_owned())];
        for usage in usages {
            let number = free_number(held.iter().map(|(_, number)| *number));
            held.push((usage, number));
        }
        let numbers: Vec<u16> = held.iter().map(|(_, number)| *number).collect();
        assert_eq!(numbers, [0, 1, 2, 3], "no two share a number");
        held.retain(|(usage, _)| *usage != HotkeyUse::Measure);
        assert_eq!(free_number(held.iter().map(|(_, number)| *number)), 1, "the one let go is used again");
        held.push((HotkeyUse::Routine("morning".to_owned()), 1));
        assert_eq!(free_number(held.iter().map(|(_, number)| *number)), 4);
    }

    #[test]
    fn the_tray_panels_chord_is_registered_only_while_hexway_holds_the_tray() {
        let chord = HotkeySetting::Chord(other());
        assert_eq!(gated_chord(chord, true), Some(other()));
        assert_eq!(gated_chord(chord, false), None, "no tray, no panel: the chord stays other apps'");
        assert_eq!(gated_chord(HotkeySetting::Off, true), None);
    }
}
