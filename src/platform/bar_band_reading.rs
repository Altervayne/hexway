//! The z-order above a bar as the band check reads it, and the one call that
//! restacks the bar. Windows' own shell surfaces (quick settings, the
//! notification center, the clipboard history, the emoji panel, Start and
//! Search, the window switcher) stand in a band above the top-most one
//! without `WS_EX_TOPMOST`: they are read as above the band, never as an
//! ordinary window over the bar. A class found standing above the bar after
//! the bar was put back is taken as above the band too, for the rest of the
//! run. Every read is local; nothing is sent to another process's window.

// -- Std Imports --
use std::cell::RefCell;

// -- Windows Imports --
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    GW_HWNDPREV, GWL_EXSTYLE, GetWindow, GetWindowLongPtrW, IsIconic, IsWindowVisible, SWP_NOACTIVATE, SWP_NOMOVE,
    SWP_NOOWNERZORDER, SWP_NOSIZE, SetWindowPos, WS_EX_TOPMOST,
};

// -- Crate Imports --
use super::foreign::{class_of, is_cloaked, is_immersive_class};
use super::most_recent_error_code;

/// The most windows a walk up from a bar reads.
const MOST_STEPS: usize = 4096;

/// The shell's classes that stand above the top-most band, besides the
/// immersive core window: the window switcher's hosts and the shell's
/// XAML islands.
const ABOVE_BAND_CLASSES: &[&str] =
    &["XamlExplorerHostIslandWindow", "MultitaskingViewFrame", "TaskSwitcherWnd", "ForegroundStaging"];

thread_local! {
    /// The classes found standing above a bar just put back in the band.
    static FOUND_ABOVE_BAND: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// One window above a bar, as the walk read it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct AboveBar {
    pub(super) bits: isize,
    /// Visible, not minimized and not cloaked.
    pub(super) shown: bool,
    pub(super) topmost: bool,
    /// A shown window of a class that stands above the top-most band.
    pub(super) above_band: bool,
}

impl AboveBar {
    /// A shown window in the ordinary band, which a bar in the top-most
    /// band never sits below.
    pub(super) fn is_ordinary(self) -> bool {
        self.shown && !self.topmost && !self.above_band
    }
}

/// The windows above `bar`, lowest first.
pub(super) fn read_above(bar: HWND) -> Vec<AboveBar> {
    let mut above = Vec::new();
    let mut window = bar;
    for _ in 0..MOST_STEPS {
        // SAFETY: a plain read of the z-order; a handle the walk returns may
        // close meanwhile, and its reads then come back empty.
        match unsafe { GetWindow(window, GW_HWNDPREV) } {
            Ok(next) if !next.0.is_null() => {
                above.push(read_one(next));
                window = next;
            }
            _ => break,
        }
    }
    above
}

fn read_one(window: HWND) -> AboveBar {
    // SAFETY: plain reads of any process's window; nothing is sent to it.
    let (visible, minimized) = unsafe { (IsWindowVisible(window).as_bool(), IsIconic(window).as_bool()) };
    let shown = shows(visible, minimized, || is_cloaked(window));
    let topmost = has_topmost_style(window);
    let above_band = shown && !topmost && is_above_band_class(&class_of(window));
    AboveBar { bits: window.0 as isize, shown, topmost, above_band }
}

/// Whether a window shows: visible, not minimized and not `cloaked`, which
/// is read only for a window that passes the first two.
pub(super) fn shows(visible: bool, minimized: bool, cloaked: impl FnOnce() -> bool) -> bool {
    visible && !minimized && !cloaked()
}

/// Whether a window of `class` stands above the top-most band, classes found
/// there during this run included.
pub(super) fn is_above_band_class(class: &str) -> bool {
    FOUND_ABOVE_BAND.with(|found| stands_above_band(class, &found.borrow()))
}

/// Whether a window of `class` stands above the top-most band: one of the
/// shell's surfaces, or a class already `found` there.
pub(super) fn stands_above_band(class: &str, found: &[String]) -> bool {
    is_immersive_class(class) || ABOVE_BAND_CLASSES.contains(&class) || found.iter().any(|known| known == class)
}

/// Take the class of the window with `bits` as standing above the band for
/// the rest of the run.
pub(super) fn note_above_band(bits: isize) {
    let class = class_of(HWND(bits as *mut core::ffi::c_void));
    FOUND_ABOVE_BAND.with(|found| {
        let mut found = found.borrow_mut();
        if !class.is_empty() && !found.contains(&class) {
            found.push(class);
        }
    });
}

/// Whether `window` carries `WS_EX_TOPMOST`.
pub(super) fn has_topmost_style(window: HWND) -> bool {
    // SAFETY: a plain read of any process's window's extended style.
    let styles = unsafe { GetWindowLongPtrW(window, GWL_EXSTYLE) } as u32;
    styles & WS_EX_TOPMOST.0 != 0
}

/// Stand `bar` after `insert_after` in the z-order, neither moved, sized nor
/// activated. The error is the move's code when it failed.
pub(super) fn stack_after(bar: HWND, insert_after: HWND) -> Result<(), u32> {
    // SAFETY: a window owned by this thread, ordered after another handle or
    // a band marker; only the z-order changes.
    let placed = unsafe {
        SetWindowPos(
            bar,
            Some(insert_after),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER,
        )
    };
    placed.map_err(|_| most_recent_error_code())
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{AboveBar, shows, stands_above_band};

    #[test]
    fn a_cloaked_or_minimized_window_does_not_show_and_a_hidden_one_is_never_asked() {
        assert!(shows(true, false, || false));
        assert!(!shows(true, false, || true), "cloaked");
        assert!(!shows(true, true, || false), "minimized");
        assert!(!shows(false, false, || panic!("a hidden window's cloak is never read")));
        assert!(!shows(true, true, || panic!("a minimized window's cloak is never read")));
    }

    #[test]
    fn the_shell_s_surfaces_and_classes_found_there_stand_above_the_band() {
        for class in [
            "Windows.UI.Core.CoreWindow",
            "XamlExplorerHostIslandWindow",
            "MultitaskingViewFrame",
            "TaskSwitcherWnd",
            "ForegroundStaging",
        ] {
            assert!(stands_above_band(class, &[]), "{class}");
        }
        for class in ["Chrome_WidgetWin_1", "CabinetWClass", "ApplicationFrameWindow", ""] {
            assert!(!stands_above_band(class, &[]), "{class}");
        }
        assert!(stands_above_band("SomeShellBand", &["SomeShellBand".to_owned()]), "found above the band");
    }

    #[test]
    fn only_a_shown_window_of_the_ordinary_band_is_ordinary() {
        let window = |shown, topmost, above_band| AboveBar { bits: 1, shown, topmost, above_band };
        assert!(window(true, false, false).is_ordinary());
        assert!(!window(false, false, false).is_ordinary(), "hidden, cloaked or minimized");
        assert!(!window(true, true, false).is_ordinary(), "top-most");
        assert!(!window(true, false, true).is_ordinary(), "a shell surface above the band");
    }
}
