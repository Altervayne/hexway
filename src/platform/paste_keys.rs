//! The keys of a paste, Ctrl+V, pressed for the window an item goes to. They
//! land in whatever has the focus, so that window is asked about once more
//! just before them, and any doubt presses nothing.
//!
//! They go out as one batch, so no real key lands among them. The modifiers
//! still held go up first, or the window would hear another chord; Alt, and
//! Ctrl with Shift, do something of their own when they are let go alone, so
//! the masking key goes before them. The Windows key is never let go here: that
//! opens Start. While it is held nothing is pressed.

// -- Windows Imports --
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, INPUT, SendInput, VK_ESCAPE, VK_LCONTROL, VK_LMENU, VK_LSHIFT, VK_LWIN, VK_RCONTROL, VK_RMENU, VK_RSHIFT, VK_RWIN,
};
use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

// -- Crate Imports --
use super::foreign::ForeignWindow;
use super::masking_key::{MASKING_KEY, acts_alone};
use super::most_recent_error_code;
use super::system_panel::{VK_V, held_modifiers, keyboard_input};

/// Why the keys were not pressed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PasteRefused {
    /// The window is not the one in front, or is gone.
    NotInFront,
    /// Windows calls the window not responding: it would paste much later.
    NotResponding,
    WinKeyHeld,
    /// Windows did not take the keys, with its error code. Those it took were
    /// let go again.
    KeysRefused(u32),
}

/// A key's code and whether it is let go.
type Stroke = (u16, bool);

/// Whether a Windows key is down.
pub fn win_key_held() -> bool {
    // SAFETY: reads one key's state; no pointer is passed.
    [VK_LWIN, VK_RWIN].into_iter().any(|key| unsafe { GetAsyncKeyState(i32::from(key.0)) } < 0)
}

/// Whether Esc is down.
pub fn escape_key_held() -> bool {
    // SAFETY: reads one key's state; no pointer is passed.
    unsafe { GetAsyncKeyState(i32::from(VK_ESCAPE.0)) < 0 }
}

/// Press Ctrl+V for `window`, which must be in front. A window run as
/// administrator drops the keys unseen: the caller asks `accepts_messages`.
pub fn press_paste(window: ForeignWindow) -> Result<(), PasteRefused> {
    if win_key_held() {
        return Err(PasteRefused::WinKeyHeld);
    }
    if window.flags().hung {
        return Err(PasteRefused::NotResponding);
    }
    let strokes = paste_strokes(&held_modifiers());
    // SAFETY: a parameterless query.
    let front = unsafe { GetForegroundWindow() };
    if front != window.handle() || !window.is_alive() {
        return Err(PasteRefused::NotInFront);
    }
    press(&strokes, |strokes| {
        let events: Vec<INPUT> = strokes.iter().map(|(key, released)| keyboard_input(*key, *released)).collect();
        // SAFETY: live, fully made keyboard events and the size of one; the
        // call copies them.
        let sent = unsafe { SendInput(&events, size_of::<INPUT>() as i32) };
        if sent as usize == events.len() { Ok(()) } else { Err((sent as usize, most_recent_error_code())) }
    })
}

/// The whole batch, with `held` the modifiers still down.
fn paste_strokes(held: &[u16]) -> Vec<Stroke> {
    let holds = |keys: [u16; 2]| held.iter().any(|key| keys.contains(key));
    let (control, alt) = (holds([VK_LCONTROL.0, VK_RCONTROL.0]), holds([VK_LMENU.0, VK_RMENU.0]));
    let mut strokes = Vec::new();
    if acts_alone(control, alt, holds([VK_LSHIFT.0, VK_RSHIFT.0])) {
        strokes.extend([(MASKING_KEY.0, false), (MASKING_KEY.0, true)]);
    }
    strokes.extend(held.iter().map(|key| (*key, true)));
    strokes.extend([(VK_LCONTROL.0, false), (VK_V, false), (VK_V, true), (VK_LCONTROL.0, true)]);
    strokes
}

/// Send `strokes` in one go. `send` gives how many Windows took when it was
/// not all. The keys then left down are let go; when V was among the ones
/// taken the window heard the whole chord, and the paste stands.
fn press(strokes: &[Stroke], mut send: impl FnMut(&[Stroke]) -> Result<(), (usize, u32)>) -> Result<(), PasteRefused> {
    let Err((sent, code)) = send(strokes) else {
        return Ok(());
    };
    let taken = &strokes[..sent.min(strokes.len())];
    let left_down: Vec<Stroke> = (0..taken.len())
        .rev()
        .filter(|at| !taken[*at].1 && !taken[*at..].contains(&(taken[*at].0, true)))
        .map(|at| (taken[at].0, true))
        .collect();
    if !left_down.is_empty() {
        let _ = send(&left_down);
    }
    if taken.contains(&(VK_V, false)) { Ok(()) } else { Err(PasteRefused::KeysRefused(code)) }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{PasteRefused, Stroke, paste_strokes, press};
    use crate::platform::masking_key::MASKING_KEY;
    use crate::platform::system_panel::VK_V;
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        VK_LCONTROL, VK_LMENU, VK_LSHIFT, VK_LWIN, VK_RCONTROL, VK_RMENU, VK_RSHIFT, VK_RWIN,
    };

    const MODIFIERS: [u16; 6] = [VK_LCONTROL.0, VK_RCONTROL.0, VK_LMENU.0, VK_RMENU.0, VK_LSHIFT.0, VK_RSHIFT.0];
    const CHORD: [Stroke; 4] = [(VK_LCONTROL.0, false), (VK_V, false), (VK_V, true), (VK_LCONTROL.0, true)];

    /// Every set of held modifiers.
    fn every_hold() -> impl Iterator<Item = Vec<u16>> {
        (0..64u32).map(|bits| (0..6).filter(|bit| bits & 1 << bit != 0).map(|bit| MODIFIERS[bit]).collect())
    }

    #[test]
    fn held_modifiers_go_up_first_and_the_chord_ends_the_batch() {
        assert_eq!(paste_strokes(&[]), CHORD);
        assert_eq!(paste_strokes(&[VK_RSHIFT.0]), [&[(VK_RSHIFT.0, true)][..], &CHORD].concat());
        for held in every_hold() {
            let strokes = paste_strokes(&held);
            let (before, chord) = strokes.split_at(strokes.len() - 4);
            assert_eq!(chord, CHORD, "{held:?}");
            assert!(held.iter().all(|key| before.contains(&(*key, true))), "{held:?}");
        }
    }

    #[test]
    fn alt_and_ctrl_with_shift_are_masked_before_they_go_up() {
        let masked = |held: &[u16]| paste_strokes(held).starts_with(&[(MASKING_KEY.0, false), (MASKING_KEY.0, true)]);
        assert!(masked(&[VK_LMENU.0]) && masked(&[VK_RMENU.0]) && masked(&[VK_LCONTROL.0, VK_RSHIFT.0]));
        assert!(!masked(&[]) && !masked(&[VK_LCONTROL.0]) && !masked(&[VK_LSHIFT.0]));
    }

    #[test]
    fn every_key_pressed_is_let_go_and_win_is_never_touched() {
        for held in every_hold() {
            let strokes = paste_strokes(&held);
            assert!(strokes.iter().all(|(key, _)| ![VK_LWIN.0, VK_RWIN.0].contains(key)));
            for at in strokes.iter().enumerate().filter(|(_, (_, released))| !released).map(|(at, _)| at) {
                assert!(strokes[at..].contains(&(strokes[at].0, true)), "{held:?}");
            }
        }
    }

    /// What is sent when Windows takes only `first` of the batch.
    fn cut(held: &[u16], first: usize) -> (Result<(), PasteRefused>, Vec<Vec<Stroke>>) {
        let mut sent = Vec::new();
        let strokes = paste_strokes(held);
        let pressed = press(&strokes, |strokes| {
            sent.push(strokes.to_vec());
            if sent.len() == 1 && first < strokes.len() { Err((first, 5)) } else { Ok(()) }
        });
        (pressed, sent)
    }

    #[test]
    fn a_batch_cut_short_lets_go_what_it_pressed_and_nothing_else() {
        let refused = Err(PasteRefused::KeysRefused(5));
        let (whole, sent) = cut(&[], 4);
        assert_eq!((whole, sent.len()), (Ok(()), 1));
        assert_eq!(cut(&[], 0), (refused, vec![CHORD.to_vec()]), "nothing was pressed");
        assert_eq!(cut(&[], 1).1[1..], [vec![(VK_LCONTROL.0, true)]]);
        assert_eq!(cut(&[], 1).0, refused);
        assert_eq!(cut(&[], 2), (Ok(()), vec![CHORD.to_vec(), vec![(VK_V, true), (VK_LCONTROL.0, true)]]), "it was heard");
        assert_eq!(cut(&[], 3), (Ok(()), vec![CHORD.to_vec(), vec![(VK_LCONTROL.0, true)]]));
        for held in every_hold() {
            for first in 0..paste_strokes(&held).len() {
                let (_, sent) = cut(&held, first);
                let all = [&sent[0][..first], &sent[1..].concat()].concat();
                for key in [VK_LCONTROL.0, VK_V, MASKING_KEY.0] {
                    let downs = all.iter().filter(|stroke| **stroke == (key, false)).count();
                    let after = all.iter().rposition(|stroke| *stroke == (key, false));
                    assert!(downs == 0 || all[after.unwrap()..].contains(&(key, true)), "{held:?} cut at {first}");
                }
            }
        }
    }
}
