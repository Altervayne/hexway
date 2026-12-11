//! The chords the hook took and the app has not yet handled: the hook thread
//! notes them and the UI thread takes them, so the queue is shared, never per
//! thread.

// -- Std Imports --
use std::sync::Mutex;

// -- Crate Imports --
use super::WinChord;

/// The chords pressed and not yet taken, oldest first.
static PRESSED: Mutex<Vec<WinChord>> = Mutex::new(Vec::new());

/// Note a chord the app takes at the next handler call.
pub(super) fn note_chord(chord: WinChord) {
    if let Ok(mut pressed) = PRESSED.lock() {
        pressed.push(chord);
    }
}

/// Every chord pressed since the last call, oldest first.
pub(in super::super) fn take_pressed_chords() -> Vec<WinChord> {
    let Ok(mut pressed) = PRESSED.lock() else {
        return Vec::new();
    };
    std::mem::take(&mut *pressed)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::super::super::rules::WinChordMods;
    use super::{WinChord, note_chord, take_pressed_chords};

    #[test]
    fn a_chord_noted_on_the_hook_thread_is_taken_on_another_thread() {
        let _ = take_pressed_chords();
        std::thread::spawn(|| {
            note_chord(WinChord::Start);
            note_chord(WinChord::Number(2, WinChordMods::default()));
        })
        .join()
        .expect("the noting thread");
        assert_eq!(
            take_pressed_chords(),
            vec![WinChord::Start, WinChord::Number(2, WinChordMods::default())]
        );
        assert!(take_pressed_chords().is_empty(), "each chord is taken once");
    }
}
