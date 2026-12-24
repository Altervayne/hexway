//! The open quick ring's window.

// -- Windows Imports --
use windows::Win32::UI::WindowsAndMessaging::{
    WS_EX_NOACTIVATE, WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};
use windows::core::w;

// -- Crate Imports --
use super::Error;
use super::monitor::ScreenRectangle;
use super::window::Window;
use super::window_class::create_hexway_window;
use super::window_roles::WindowRole;

/// Create the ring's window at `placement`, a whole screen's bounds (physical
/// pixels), so every move and click on that screen reaches it and none lands
/// in the app below, which keeps the focus and its selection. Never in
/// Alt+Tab. Layered only while its exit lets clicks through.
///
/// While its thread hangs it keeps that screen's clicks: every documented way
/// for another thread to hide it or let clicks through posts to its thread or
/// waits for it.
pub fn create_ring_window(placement: ScreenRectangle) -> Result<Window, Error> {
    create_hexway_window(
        WindowRole::Ring,
        WS_POPUP,
        WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_NOREDIRECTIONBITMAP,
        w!("Hexway Ring"),
        placement,
    )
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::create_ring_window;
    use crate::platform::ScreenRectangle;
    use crate::platform::window_roles::WindowRole;
    use crate::platform::window_state::window_role;
    use windows::Win32::UI::WindowsAndMessaging::{
        GWL_EXSTYLE, GetWindowLongPtrW, IsWindowVisible, WS_EX_APPWINDOW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
        WS_EX_TOPMOST,
    };

    #[test]
    fn the_ring_s_window_is_made_hidden_top_most_and_never_activated() {
        let ring = create_ring_window(ScreenRectangle { left: 0, top: 0, right: 2, bottom: 2 }).expect("a ring window");
        let window = ring.handle().hwnd();
        assert_eq!(window_role(window), Some(WindowRole::Ring));
        assert!(WindowRole::Ring.ignores_dpi_suggestion() && !WindowRole::Ring.passes_hit_tests());
        // SAFETY: plain reads of a window this thread made and never showed.
        let (visible, styles) =
            unsafe { (IsWindowVisible(window).as_bool(), GetWindowLongPtrW(window, GWL_EXSTYLE) as u32) };
        assert!(!visible, "shown only once its first frame is drawn");
        for style in [WS_EX_NOACTIVATE, WS_EX_TOPMOST, WS_EX_TOOLWINDOW] {
            assert_ne!(styles & style.0, 0, "{style:?}");
        }
        assert_eq!(styles & WS_EX_APPWINDOW.0, 0);
    }
}
