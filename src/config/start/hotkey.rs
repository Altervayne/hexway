//! A hotkey's value: a chord such as `ctrl+shift+space`, or `none`. A chord
//! must hold Ctrl or Alt (an F key may stand alone), and never the Win key,
//! which stays Explorer's. Chords that break Windows itself are refused in
//! any file: Ctrl+Alt with a letter or a digit (on layouts with AltGr, such as
//! French AZERTY, German or Polish, AltGr arrives as Ctrl+Alt, so such a chord
//! would steal a character in every app), Alt+F4, Alt+Space and anything with
//! F12. Chords that would take a common key from every app are only
//! discouraged: the capture refuses them, a hand-written one still works.

// -- Std Imports --
use std::fmt::{self, Display, Formatter};

// #########
// # Chord #
// #########

/// The key a chord ends on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HotkeyKey {
    /// An ASCII letter, upper case.
    Letter(u8),
    Digit(u8),
    /// F1 to F24.
    Function(u8),
    Space,
}

/// A valid hotkey chord.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HotkeyChord {
    pub control: bool,
    pub alt: bool,
    pub shift: bool,
    pub key: HotkeyKey,
}

impl HotkeyChord {
    /// The chord Start opens with when nothing sets one.
    pub const DEFAULT: HotkeyChord = HotkeyChord {
        control: true,
        alt: false,
        shift: true,
        key: HotkeyKey::Space,
    };

    /// Why the capture refuses this chord though a file may still use it: a
    /// registered hotkey takes its chord in every app. `None` when it takes
    /// nothing common.
    pub fn discouraged(self) -> Option<ChordConcern> {
        let modifiers = [self.control, self.alt, self.shift]
            .into_iter()
            .filter(|held| *held)
            .count();
        match self.key {
            HotkeyKey::Letter(_) | HotkeyKey::Digit(_) if modifiers < 2 => {
                Some(ChordConcern::CommonShortcut)
            }
            HotkeyKey::Function(1..=11) if modifiers == 0 => Some(ChordConcern::FunctionKeyAlone),
            HotkeyKey::Space if modifiers < 2 => Some(ChordConcern::SpaceWithOneModifier),
            _ => None,
        }
    }
}

/// Why a valid chord is still discouraged as a hotkey.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChordConcern {
    /// A letter or a digit with one modifier: Ctrl+T, Alt+K.
    CommonShortcut,
    /// F1 to F11 alone: F5 refreshes every browser, F2 renames in Explorer.
    FunctionKeyAlone,
    /// Space with one modifier: Ctrl+Space completes code and switches input
    /// methods.
    SpaceWithOneModifier,
}

impl Display for HotkeyChord {
    /// The chord as a person reads it: `Ctrl+Shift+Space`.
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        for (held, name) in [
            (self.control, "Ctrl+"),
            (self.alt, "Alt+"),
            (self.shift, "Shift+"),
        ] {
            if held {
                formatter.write_str(name)?;
            }
        }
        match self.key {
            HotkeyKey::Letter(letter) | HotkeyKey::Digit(letter) => {
                write!(formatter, "{}", letter as char)
            }
            HotkeyKey::Function(number) => write!(formatter, "F{number}"),
            HotkeyKey::Space => formatter.write_str("Space"),
        }
    }
}

/// What the hotkey key holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HotkeySetting {
    /// No hotkey: Start opens from the bar only.
    Off,
    Chord(HotkeyChord),
}

impl HotkeySetting {
    pub const DEFAULT: HotkeySetting = HotkeySetting::Chord(HotkeyChord::DEFAULT);

    /// The value as Hexway writes it: lowercase, the modifiers in the order
    /// ctrl, alt, shift, then the key; `none` for no hotkey.
    pub fn canonical_text(self) -> String {
        match self {
            HotkeySetting::Off => "none".to_owned(),
            HotkeySetting::Chord(chord) => chord.to_string().to_ascii_lowercase(),
        }
    }

    /// Parse a written value, naming what a valid one looks like when it is not.
    pub fn parse(raw_value: &str) -> Result<HotkeySetting, &'static str> {
        const EXPECTED: &str = "none, or a chord with ctrl or alt such as ctrl+shift+space \
                                (never win, ctrl+alt with a letter or a digit, alt+f4, \
                                alt+space or f12)";
        let value = raw_value.trim();
        if value.eq_ignore_ascii_case("none") || value.eq_ignore_ascii_case("off") {
            return Ok(HotkeySetting::Off);
        }
        let mut chord = (false, false, false, None);
        for token in value.split('+').map(str::trim) {
            let lower = token.to_ascii_lowercase();
            match lower.as_str() {
                "ctrl" | "control" if !chord.0 => chord.0 = true,
                "alt" if !chord.1 => chord.1 = true,
                "shift" if !chord.2 => chord.2 = true,
                _ if chord.3.is_none() => chord.3 = Some(parse_key(&lower).ok_or(EXPECTED)?),
                _ => return Err(EXPECTED),
            }
        }
        let (control, alt, shift, key) = chord;
        let key = key.ok_or(EXPECTED)?;
        let character_key = matches!(key, HotkeyKey::Letter(_) | HotkeyKey::Digit(_));
        let function_key = matches!(key, HotkeyKey::Function(_));
        let alt_gr_character = control && alt && character_key;
        let window_command = !control && matches!(key, HotkeyKey::Function(4) | HotkeyKey::Space);
        let breaks_windows =
            alt_gr_character || (alt && window_command) || key == HotkeyKey::Function(12);
        if breaks_windows || !(control || alt || function_key) {
            return Err(EXPECTED);
        }
        Ok(HotkeySetting::Chord(HotkeyChord {
            control,
            alt,
            shift,
            key,
        }))
    }
}

/// The key a lower-case token names. `win` names none, so it is refused.
fn parse_key(token: &str) -> Option<HotkeyKey> {
    let bytes = token.as_bytes();
    match bytes {
        [letter] if letter.is_ascii_lowercase() => {
            Some(HotkeyKey::Letter(letter.to_ascii_uppercase()))
        }
        [digit] if digit.is_ascii_digit() => Some(HotkeyKey::Digit(*digit)),
        _ if token == "space" => Some(HotkeyKey::Space),
        [b'f', digits @ ..] if !digits.is_empty() && digits.iter().all(u8::is_ascii_digit) => {
            let number: u8 = token[1..].parse().ok()?;
            (1..=24)
                .contains(&number)
                .then_some(HotkeyKey::Function(number))
        }
        _ => None,
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{ChordConcern, HotkeyChord, HotkeyKey, HotkeySetting};

    fn chord(value: &str) -> Option<HotkeyChord> {
        match HotkeySetting::parse(value) {
            Ok(HotkeySetting::Chord(chord)) => Some(chord),
            _ => None,
        }
    }

    #[test]
    fn the_default_chord_reads_back_from_its_text() {
        assert_eq!(chord("ctrl+shift+space"), Some(HotkeyChord::DEFAULT));
        assert_eq!(chord(" Ctrl + Shift + SPACE "), Some(HotkeyChord::DEFAULT));
        assert_eq!(HotkeyChord::DEFAULT.to_string(), "Ctrl+Shift+Space");
        assert_eq!(HotkeySetting::parse("none"), Ok(HotkeySetting::Off));
    }

    #[test]
    fn altgr_clashes_the_win_key_and_bare_keys_are_refused() {
        for value in [
            "ctrl+alt+e",
            "ctrl+alt+0",
            "win+s",
            "ctrl+win+s",
            "space",
            "shift+a",
            "a",
            "ctrl+",
            "ctrl+ctrl+a",
            "ctrl+a+b",
            "ctrl+f25",
            "ctrl+f0",
            "alt+f4",
            "ALT + F4",
            "alt+space",
            "alt+shift+space",
            "f12",
            "ctrl+shift+f12",
            "",
        ] {
            assert!(HotkeySetting::parse(value).is_err(), "{value:?}");
        }
    }

    #[test]
    fn safe_chords_are_allowed() {
        assert_eq!(
            chord("ctrl+alt+space").map(|chord| chord.key),
            Some(HotkeyKey::Space)
        );
        assert_eq!(
            chord("ctrl+alt+f5").map(|chord| chord.key),
            Some(HotkeyKey::Function(5))
        );
        assert_eq!(
            chord("ctrl+shift+k").map(|chord| chord.key),
            Some(HotkeyKey::Letter(b'K'))
        );
        assert_eq!(
            chord("alt+3").map(|chord| chord.key),
            Some(HotkeyKey::Digit(b'3'))
        );
        assert_eq!(
            chord("f13").map(|chord| chord.key),
            Some(HotkeyKey::Function(13))
        );
        assert_eq!(
            chord("shift+f13").map(|chord| chord.to_string()),
            Some("Shift+F13".to_owned())
        );
    }

    #[test]
    fn a_chord_is_written_lowercase_with_its_modifiers_in_one_order() {
        let written = |value: &str| HotkeySetting::parse(value).unwrap().canonical_text();
        assert_eq!(written(" Shift + CTRL + Space"), "ctrl+shift+space");
        assert_eq!(written("shift+alt+2"), "alt+shift+2");
        assert_eq!(written("F9"), "f9");
        assert_eq!(written("off"), "none");
        assert_eq!(written(&written("alt+shift+k")), "alt+shift+k");
    }

    #[test]
    fn chords_that_take_a_common_key_are_discouraged_but_still_read() {
        let concern = |value: &str| chord(value).and_then(HotkeyChord::discouraged);
        assert_eq!(concern("ctrl+t"), Some(ChordConcern::CommonShortcut));
        assert_eq!(concern("alt+3"), Some(ChordConcern::CommonShortcut));
        assert_eq!(concern("f5"), Some(ChordConcern::FunctionKeyAlone));
        assert_eq!(concern("f1"), Some(ChordConcern::FunctionKeyAlone));
        assert_eq!(concern("f11"), Some(ChordConcern::FunctionKeyAlone));
        assert_eq!(
            concern("ctrl+space"),
            Some(ChordConcern::SpaceWithOneModifier)
        );
        for allowed in [
            "ctrl+shift+t",
            "alt+shift+2",
            "f13",
            "shift+f5",
            "ctrl+shift+space",
        ] {
            assert_eq!(concern(allowed), None, "{allowed}");
        }
    }
}
