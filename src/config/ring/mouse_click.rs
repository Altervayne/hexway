//! `[quick_ring] mouse_click`: the keys held and the mouse button clicked that
//! open the ring. At least one of Ctrl, Alt and Shift, so a plain click is
//! never taken, and one of the left, right and middle buttons.

/// The mouse button of the click, as Windows' settings name it: left is the
/// primary button, whichever hand it is under.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ChordButton {
    Left,
    #[default]
    Right,
    Middle,
}

impl ChordButton {
    const TOKENS: [(ChordButton, &'static str); 3] =
        [(ChordButton::Left, "left"), (ChordButton::Right, "right"), (ChordButton::Middle, "middle")];
}

/// One of the keys held with the click.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChordKey {
    Control,
    Alt,
    Shift,
}

/// The keys and the button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MouseChord {
    pub control: bool,
    pub alt: bool,
    pub shift: bool,
    pub button: ChordButton,
}

impl MouseChord {
    /// The chord a person gets by switching the click on.
    pub const ALT_RIGHT: MouseChord =
        MouseChord { control: false, alt: true, shift: false, button: ChordButton::Right };

    pub fn holds(self, key: ChordKey) -> bool {
        match key {
            ChordKey::Control => self.control,
            ChordKey::Alt => self.alt,
            ChordKey::Shift => self.shift,
        }
    }

    /// The chord with `key` held or not; `None` when no key would be left.
    pub fn with(self, key: ChordKey, held: bool) -> Option<MouseChord> {
        let mut chord = self;
        match key {
            ChordKey::Control => chord.control = held,
            ChordKey::Alt => chord.alt = held,
            ChordKey::Shift => chord.shift = held,
        }
        (chord.control || chord.alt || chord.shift).then_some(chord)
    }

    /// Whether many programs use this click to select several items.
    pub fn selects_several(self) -> bool {
        self.button == ChordButton::Left && !self.alt && (self.control || self.shift)
    }
}

/// What the key says: no click, or this one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MouseClick {
    #[default]
    Off,
    On(MouseChord),
}

impl MouseClick {
    pub fn chord(self) -> Option<MouseChord> {
        match self {
            MouseClick::Off => None,
            MouseClick::On(chord) => Some(chord),
        }
    }

    pub fn token(self) -> String {
        let Some(chord) = self.chord() else {
            return "off".to_owned();
        };
        let keys = [(chord.control, "ctrl+"), (chord.alt, "alt+"), (chord.shift, "shift+")];
        let mut text: String = keys.into_iter().filter_map(|(held, word)| held.then_some(word)).collect();
        let button = ChordButton::TOKENS.iter().find(|(button, _)| *button == chord.button);
        text.push_str(button.map_or("", |(_, word)| word));
        text
    }

    /// `off`, or the keys and the button joined by `+`, in any order and any
    /// case.
    pub(super) fn parse(raw_value: &str) -> Result<MouseClick, &'static str> {
        const EXPECTED: &str = "off, or Ctrl, Alt or Shift with left, right or middle, such as alt+right";
        if raw_value.trim().eq_ignore_ascii_case("off") {
            return Ok(MouseClick::Off);
        }
        let (mut control, mut alt, mut shift, mut button) = (false, false, false, None);
        for part in raw_value.split('+').map(str::trim) {
            let named = ChordButton::TOKENS.iter().find(|(_, word)| part.eq_ignore_ascii_case(word));
            let twice = match named {
                Some((named, _)) => button.replace(*named).is_some(),
                None if part.eq_ignore_ascii_case("ctrl") => std::mem::replace(&mut control, true),
                None if part.eq_ignore_ascii_case("alt") => std::mem::replace(&mut alt, true),
                None if part.eq_ignore_ascii_case("shift") => std::mem::replace(&mut shift, true),
                None => return Err(EXPECTED),
            };
            if twice {
                return Err(EXPECTED);
            }
        }
        match button {
            Some(button) if control || alt || shift => Ok(MouseClick::On(MouseChord { control, alt, shift, button })),
            _ => Err(EXPECTED),
        }
    }
}


// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{ChordButton, ChordKey, MouseChord, MouseClick};

    #[test]
    fn a_click_is_read_with_its_keys_in_any_order_and_written_in_one() {
        let chord = MouseChord { control: true, alt: false, shift: true, button: ChordButton::Middle };
        assert_eq!(MouseClick::parse("Shift + middle + CTRL"), Ok(MouseClick::On(chord)));
        assert_eq!(MouseClick::On(chord).token(), "ctrl+shift+middle");
        assert_eq!(MouseClick::parse("alt+right"), Ok(MouseClick::On(MouseChord::ALT_RIGHT)));
        assert_eq!(MouseClick::parse("off"), Ok(MouseClick::Off));
        assert_eq!(MouseClick::Off.token(), "off");
    }

    #[test]
    fn a_plain_click_the_windows_key_and_nonsense_are_refused() {
        for bad in ["right", "left", "alt", "win+right", "alt+left+right", "alt+alt+left", "alt+x1", "", "alt+"] {
            assert!(MouseClick::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn the_last_key_stays_and_a_click_that_selects_is_told() {
        let chord = MouseChord::ALT_RIGHT;
        assert_eq!(chord.with(ChordKey::Alt, false), None);
        let both = chord.with(ChordKey::Control, true).expect("two keys");
        assert!(both.holds(ChordKey::Control) && both.holds(ChordKey::Alt));
        let left = |control, alt, shift| MouseChord { control, alt, shift, button: ChordButton::Left };
        assert!(left(true, false, false).selects_several() && left(false, false, true).selects_several());
        assert!(!left(false, true, false).selects_several() && !left(true, true, false).selects_several());
        assert!(!chord.selects_several());
    }
}
