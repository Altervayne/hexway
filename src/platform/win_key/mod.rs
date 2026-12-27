//! The opt-in takeover of the Windows key (NS6 increment 5): a low-level
//! keyboard hook on its own thread takes a solo Win tap to Hexway's Start and
//! Win+1 to 9, Win+T, Win+B to Hexway's bar and Win+V to Hexboard, only while
//! Hexway holds the Windows taskbar's place and only by the person's choice in
//! `state.ini` `[shell]`, and for Win+V in Hexboard's file. The pure rules live in `rules`, the thread and its injection in
//! `hook`. Ctrl+Esc is never taken; the hook stands aside for the excluded
//! apps, and never takes a Win press Windows did not register; Windows' own
//! behaviour returns the moment the hook ends or the UI hangs.

// Submodules.
mod chords;
#[cfg(test)]
mod clipboard_tests;
mod gate;
mod held_over;
mod hook;
mod inject;
mod key_config;
mod rules;

pub use hook::{WinKeyHook, set_config, start};
pub use rules::{WinChord, WinChordMods, WinKeyConfig};
#[cfg(test)]
pub(super) use rules::{HookDirective, HookGate, HookKey, HookRules};

/// The id the masking chord is registered under on the host: an injected
/// Ctrl+Alt+F24 both masks the swallowed Windows key release and grants
/// Hexway the foreground (WK-3), as a `WM_HOTKEY` the procedure consumes.
pub(super) const WIN_KEY_MASK_HOTKEY_ID: i32 = 4;

/// Every chord pressed since the last call, oldest first.
pub fn take_pressed_win_chords() -> Vec<WinChord> {
    hook::take_pressed_chords()
}
