//! What changed among other processes' windows since the list last read them,
//! kept as a dirty set: each window marked with what happened to it, where a
//! mark means "read this window again", never a delta, so two marks are one
//! re-read and the set is bounded by the live windows. Past its cap it clears
//! itself and asks for a full reconcile instead. Two things are events rather
//! than state and ride beside it, each bounded: the foreground windows in the
//! order they came forward, and the windows a hung window's ghost replaced.
//! The shell hook's codes are decoded here too.

// -- Std Imports --
use std::cell::RefCell;

// ###############
// # Change mask #
// ###############

/// What happened to one window, as bits.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WindowChange(u16);

impl WindowChange {
    pub const CREATED: WindowChange = WindowChange(1 << 0);
    pub const DESTROYED: WindowChange = WindowChange(1 << 1);
    pub const REPLACED: WindowChange = WindowChange(1 << 2);
    pub const ACTIVATED: WindowChange = WindowChange(1 << 3);
    /// Its title or icon changed.
    pub const REDRAWN: WindowChange = WindowChange(1 << 4);
    pub const MINIMIZED: WindowChange = WindowChange(1 << 5);
    pub const CLOAKED: WindowChange = WindowChange(1 << 6);
    /// It asked for attention.
    pub const FLASHED: WindowChange = WindowChange(1 << 7);
    pub const MOVED_SCREEN: WindowChange = WindowChange(1 << 8);
    /// A person started dragging or sizing it.
    pub const MOVE_SIZE_STARTED: WindowChange = WindowChange(1 << 9);
    pub const MOVE_SIZE_ENDED: WindowChange = WindowChange(1 << 10);

    pub fn contains(self, change: WindowChange) -> bool {
        self.0 & change.0 == change.0
    }

    fn with(self, change: WindowChange) -> WindowChange {
        WindowChange(self.0 | change.0)
    }
}

// #############
// # Dirty set #
// #############

/// The most windows the set holds before it asks for a reconcile.
const MAXIMUM_MARKED_WINDOWS: usize = 4096;
/// The most foreground windows and replacements kept between reads.
const MAXIMUM_EVENTS: usize = 32;

/// The changes noted since the last read.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WindowChanges {
    /// Each marked window's handle bits and what happened to it.
    pub marks: Vec<(isize, WindowChange)>,
    /// The set overflowed: every window must be read again.
    pub overflowed: bool,
    /// The windows that came forward, oldest first.
    pub foreground: Vec<isize>,
    /// Each window a ghost stood in for, and the ghost, in order.
    pub replacements: Vec<(isize, isize)>,
}

impl WindowChanges {
    fn mark(&mut self, window: isize, change: WindowChange) {
        if self.overflowed {
            return;
        }
        if let Some((_, marked)) = self.marks.iter_mut().find(|(bits, _)| *bits == window) {
            *marked = marked.with(change);
            return;
        }
        if self.marks.len() >= MAXIMUM_MARKED_WINDOWS {
            self.marks.clear();
            self.overflowed = true;
            return;
        }
        self.marks.push((window, change));
    }

    fn came_forward(&mut self, window: isize) {
        if self.foreground.len() == MAXIMUM_EVENTS {
            self.foreground.remove(0);
        }
        self.foreground.push(window);
    }

    fn replaced(&mut self, old: isize, new: isize) {
        if self.replacements.len() == MAXIMUM_EVENTS {
            self.replacements.remove(0);
        }
        self.replacements.push((old, new));
    }
}

thread_local! {
    static PENDING_CHANGES: RefCell<WindowChanges> = RefCell::new(WindowChanges::default());
}

/// Mark `window` changed. Runs on the UI thread from the shell hook and the
/// event hooks, before the re-entrancy guard, so nothing is lost to a nested
/// pump.
pub(in crate::platform) fn mark_window(window: isize, change: WindowChange) {
    PENDING_CHANGES.with(|pending| {
        let mut pending = pending.borrow_mut();
        pending.mark(window, change);
        if change.contains(WindowChange::ACTIVATED) {
            pending.came_forward(window);
        }
    });
}

/// Note that the ghost `new` stands in for the hung `old`, or the reverse.
pub(in crate::platform) fn mark_replacement(old: isize, new: isize) {
    PENDING_CHANGES.with(|pending| pending.borrow_mut().replaced(old, new));
}

/// Take every change noted since the last call, leaving none.
pub fn take_window_changes() -> WindowChanges {
    PENDING_CHANGES.with(|pending| pending.replace(WindowChanges::default()))
}

// ##############
// # Shell hook #
// ##############

const HSHELL_WINDOWCREATED: u32 = 1;
const HSHELL_WINDOWDESTROYED: u32 = 2;
const HSHELL_WINDOWACTIVATED: u32 = 4;
const HSHELL_REDRAW: u32 = 6;
const HSHELL_LANGUAGE: u32 = 8;
const HSHELL_WINDOWREPLACED: u32 = 13;
const HSHELL_WINDOWREPLACING: u32 = 14;
const HSHELL_MONITORCHANGED: u32 = 16;
const HSHELL_HIGHBIT: u32 = 0x8000;

/// What one shell hook notification says about a window, or `None` for a
/// code whose `lParam` is not a window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::platform) enum ShellHookNotice {
    Changed(WindowChange),
    /// The window is about to be replaced by its ghost, or the ghost by it.
    Replacing,
    Replaced,
    /// The input language changed.
    Language,
}

/// Decode a shell hook notification's `wParam`: its code in the low 15 bits,
/// with the high bit set on a flash (`HSHELL_REDRAW`) and on a full-screen
/// activation (`HSHELL_WINDOWACTIVATED`).
pub(in crate::platform) fn decode_shell_hook(wparam: usize) -> Option<ShellHookNotice> {
    let code = (wparam as u32) & !HSHELL_HIGHBIT;
    let flagged = (wparam as u32) & HSHELL_HIGHBIT != 0;
    let change = match code {
        HSHELL_WINDOWCREATED => WindowChange::CREATED,
        HSHELL_WINDOWDESTROYED => WindowChange::DESTROYED,
        HSHELL_WINDOWACTIVATED => WindowChange::ACTIVATED,
        HSHELL_REDRAW if flagged => WindowChange::FLASHED,
        HSHELL_REDRAW => WindowChange::REDRAWN,
        HSHELL_MONITORCHANGED => WindowChange::MOVED_SCREEN,
        HSHELL_WINDOWREPLACING => return Some(ShellHookNotice::Replacing),
        HSHELL_WINDOWREPLACED => return Some(ShellHookNotice::Replaced),
        HSHELL_LANGUAGE => return Some(ShellHookNotice::Language),
        _ => return None,
    };
    Some(ShellHookNotice::Changed(change))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{
        MAXIMUM_EVENTS, MAXIMUM_MARKED_WINDOWS, ShellHookNotice, WindowChange, WindowChanges,
        decode_shell_hook, mark_window, take_window_changes,
    };

    #[test]
    fn marks_on_one_window_merge_into_one_entry() {
        let mut changes = WindowChanges::default();
        changes.mark(7, WindowChange::REDRAWN);
        changes.mark(7, WindowChange::MINIMIZED);
        changes.mark(9, WindowChange::CREATED);
        assert_eq!(changes.marks.len(), 2);
        let (_, merged) = changes.marks[0];
        assert!(merged.contains(WindowChange::REDRAWN) && merged.contains(WindowChange::MINIMIZED));
        assert!(!merged.contains(WindowChange::CREATED));
    }

    #[test]
    fn past_its_cap_the_set_clears_and_asks_for_a_reconcile() {
        let mut changes = WindowChanges::default();
        for window in 0..=MAXIMUM_MARKED_WINDOWS as isize {
            changes.mark(window, WindowChange::CREATED);
        }
        assert!(changes.overflowed);
        assert!(changes.marks.is_empty());
        changes.mark(1, WindowChange::CREATED);
        assert!(changes.marks.is_empty());
    }

    #[test]
    fn the_foreground_sequence_keeps_its_order_and_its_bound() {
        for window in 0..(MAXIMUM_EVENTS as isize + 3) {
            mark_window(window, WindowChange::ACTIVATED);
        }
        let taken = take_window_changes();
        assert_eq!(taken.foreground.len(), MAXIMUM_EVENTS);
        assert_eq!(taken.foreground.first(), Some(&3));
        assert_eq!(
            taken.foreground.last(),
            Some(&(MAXIMUM_EVENTS as isize + 2))
        );
        assert_eq!(take_window_changes(), WindowChanges::default());
    }

    #[test]
    fn shell_hook_codes_decode_and_codes_without_a_window_do_not() {
        assert_eq!(
            decode_shell_hook(0x8006),
            Some(ShellHookNotice::Changed(WindowChange::FLASHED))
        );
        assert_eq!(
            decode_shell_hook(6),
            Some(ShellHookNotice::Changed(WindowChange::REDRAWN))
        );
        assert_eq!(
            decode_shell_hook(0x8004),
            Some(ShellHookNotice::Changed(WindowChange::ACTIVATED))
        );
        assert_eq!(decode_shell_hook(14), Some(ShellHookNotice::Replacing));
        assert_eq!(decode_shell_hook(8), Some(ShellHookNotice::Language));
        assert_eq!(decode_shell_hook(0x8008), Some(ShellHookNotice::Language));
        for code in [3, 5, 7, 9, 10, 11, 12] {
            assert_eq!(decode_shell_hook(code), None, "{code}");
        }
    }

    #[test]
    fn a_window_hidden_and_shown_in_one_batch_carries_both_marks() {
        let mut changes = WindowChanges::default();
        changes.mark(7, WindowChange::DESTROYED);
        changes.mark(7, WindowChange::CREATED);
        assert_eq!(changes.marks.len(), 1);
        let (_, merged) = changes.marks[0];
        assert!(merged.contains(WindowChange::DESTROYED));
        assert!(merged.contains(WindowChange::CREATED));
    }
}
