//! What the click trace says of a window's input: whether it never
//! activates, lets clicks through, and is layered, as its extended style
//! stands; whether it was made layered since it last came up from hidden;
//! and the first `WM_NCHITTEST` it gets after it is watched, which shows
//! Windows hit-tests it at all.

// -- Std Imports --
use std::sync::{Mutex, OnceLock};

// -- Windows Imports --
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GetWindowLongPtrW, WM_NCHITTEST, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TRANSPARENT,
};

// -- Crate Imports --
use super::trace_click;
use super::window::WindowHandle;

/// The windows whose next hit test the trace says, by handle.
static WATCHED: Mutex<Vec<isize>> = Mutex::new(Vec::new());
/// The windows made layered since they last came up from hidden, by handle.
static LAYERED_SINCE_SHOWN: Mutex<Vec<isize>> = Mutex::new(Vec::new());

/// The diagnostic that keeps a leaving window catching clicks, so it is
/// never layered: `HEXWAY_EXIT_CLICKS=0`, read once.
const EXIT_CLICKS_VARIABLE: &str = "HEXWAY_EXIT_CLICKS";
static EXIT_CLICKS_OFF: OnceLock<bool> = OnceLock::new();

impl WindowHandle {
    /// Let clicks pass through this window to whatever lies below, or take
    /// them again: a window on its way out is dead to the pointer. It is
    /// layered only while clicks pass; with no redirection surface it stays
    /// drawn meanwhile, as the shadow window shows. Under the diagnostic it
    /// does nothing, and a leaving window catches clicks until it hides.
    pub fn set_click_through(self, through: bool) {
        let off = EXIT_CLICKS_OFF.get_or_init(|| std::env::var_os(EXIT_CLICKS_VARIABLE).is_some_and(|value| value == "0"));
        if !*off {
            self.set_extended_style(WS_EX_LAYERED.0 | WS_EX_TRANSPARENT.0, through);
            let bits = self.hwnd().0 as isize;
            if through
                && let Ok(mut layered) = LAYERED_SINCE_SHOWN.lock()
                && !layered.contains(&bits)
            {
                layered.push(bits);
            }
        }
    }

    /// Whether the window was made layered since it last came up from
    /// hidden, though it may take clicks again now.
    pub fn layered_since_shown(self) -> bool {
        let bits = self.hwnd().0 as isize;
        LAYERED_SINCE_SHOWN.lock().is_ok_and(|layered| layered.contains(&bits))
    }

    /// Whether the window never activates, lets clicks through, and is
    /// layered, as its extended style says now.
    pub fn input_styles(self) -> (bool, bool, bool) {
        // SAFETY: reads a window's extended style, nothing more.
        let style = unsafe { GetWindowLongPtrW(self.hwnd(), GWL_EXSTYLE) } as u32;
        let has = |flag: u32| style & flag == flag;
        (has(WS_EX_NOACTIVATE.0), has(WS_EX_TRANSPARENT.0), has(WS_EX_LAYERED.0))
    }

    /// Say in the click trace the first hit test the window gets from now.
    pub fn watch_first_hit_test(self) {
        let bits = self.hwnd().0 as isize;
        if let Ok(mut watched) = WATCHED.lock()
            && !watched.contains(&bits)
        {
            watched.push(bits);
        }
    }
}

/// `window` came up from hidden: it starts with no layering behind it.
pub(in crate::platform) fn note_shown(window: HWND) {
    let bits = window.0 as isize;
    if let Ok(mut layered) = LAYERED_SINCE_SHOWN.lock() {
        layered.retain(|layered| *layered != bits);
    }
}

/// `message` reached `window`: the first hit test of a watched window is
/// traced.
pub(in crate::platform) fn note_first_hit_test(window: HWND, message: u32) {
    if message != WM_NCHITTEST {
        return;
    }
    let bits = window.0 as isize;
    let first = WATCHED.lock().is_ok_and(|mut watched| {
        let before = watched.len();
        watched.retain(|watched| *watched != bits);
        watched.len() != before
    });
    if first {
        trace_click(|| format!("first hit test on window 0x{bits:X} since it opened"));
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use crate::platform::{ScreenRectangle, create_flyout_window};

    #[test]
    #[ignore = "creates a real top-level window; run by hand on a desktop session"]
    fn letting_clicks_through_and_taking_them_again_leaves_the_style_as_created() {
        let placement = ScreenRectangle { left: -32000, top: -32000, right: -31900, bottom: -31900 };
        let window = create_flyout_window(placement).expect("a window");
        let handle = window.handle();
        let created = handle.input_styles();
        handle.set_click_through(true);
        assert_eq!(handle.input_styles(), (created.0, true, true), "layered and transparent while leaving");
        handle.set_click_through(false);
        assert_eq!(handle.input_styles(), created, "as created once it takes clicks");
        assert!(!created.2, "never layered at rest");
    }
}
