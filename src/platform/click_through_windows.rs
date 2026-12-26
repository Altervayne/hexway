//! The creators of the click-through windows: layered and transparent, so the
//! system passes every click through them to whatever lies below, and never
//! activated, but for the one that holds the keyboard. With no redirection
//! surface each still shows its composition content without any layered
//! attributes.

// -- Windows Imports --
use windows::Win32::UI::WindowsAndMessaging::{
    SetWindowDisplayAffinity, WDA_EXCLUDEFROMCAPTURE, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
    WS_EX_TRANSPARENT, WS_POPUP,
};
use windows::core::w;

// -- Crate Imports --
use super::Error;
use super::monitor::ScreenRectangle;
use super::window::Window;
use super::window_class::create_hexway_window;
use super::window_roles::WindowRole;

// ############
// # Creators #
// ############

/// Create the window that carries Start's outer shadow, placed directly
/// beneath Start. Layered and transparent, so the system passes every click
/// through it to whatever lies below; with no redirection surface it still
/// shows its composition content without any layered attributes.
pub fn create_shadow_window(placement: ScreenRectangle) -> Result<Window, Error> {
    create_hexway_window(
        WindowRole::Shadow,
        WS_POPUP,
        WS_EX_TOOLWINDOW
            | WS_EX_NOACTIVATE
            | WS_EX_TOPMOST
            | WS_EX_NOREDIRECTIONBITMAP
            | WS_EX_LAYERED
            | WS_EX_TRANSPARENT,
        w!("Hexway Start Shadow"),
        placement,
    )
}

/// Create the window that holds the keyboard for a bar, which never takes it
/// itself: it shows nothing and lets every click through, and is in front as
/// long as its keys are the bar's. Its role reports the front it loses as the
/// other surfaces' does. Never in Alt+Tab.
pub fn create_key_holder_window(placement: ScreenRectangle) -> Result<Window, Error> {
    create_hexway_window(
        WindowRole::Flyout,
        WS_POPUP,
        WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOREDIRECTIONBITMAP | WS_EX_LAYERED | WS_EX_TRANSPARENT,
        w!("Hexway Keyboard"),
        placement,
    )
}

/// Create the window a dragged tile rides in while Start holds the pointer.
/// Click-through like the shadow window, so whatever happens to the drag it
/// never catches a click; Hexway places it above Start at each drag.
pub fn create_drag_window(placement: ScreenRectangle) -> Result<Window, Error> {
    create_hexway_window(
        WindowRole::Drag,
        WS_POPUP,
        WS_EX_TOOLWINDOW
            | WS_EX_NOACTIVATE
            | WS_EX_TOPMOST
            | WS_EX_NOREDIRECTIONBITMAP
            | WS_EX_LAYERED
            | WS_EX_TRANSPARENT,
        w!("Hexway Drag"),
        placement,
    )
}

/// Create the window that shows where a hive's windows land on one screen.
/// Click-through like the drag window, and never activated, so a click aimed
/// at a window under an outline reaches that window.
pub fn create_outline_window(placement: ScreenRectangle) -> Result<Window, Error> {
    create_hexway_window(
        WindowRole::Outline,
        WS_POPUP,
        WS_EX_TOOLWINDOW
            | WS_EX_NOACTIVATE
            | WS_EX_TOPMOST
            | WS_EX_NOREDIRECTIONBITMAP
            | WS_EX_LAYERED
            | WS_EX_TRANSPARENT,
        w!("Hexway Outline"),
        placement,
    )
}

/// Create the volume popup's window: click-through like the outlines and
/// never activated, so a turn of the wheel over the bar never takes a click
/// or the focus from the window under it.
pub fn create_volume_window(placement: ScreenRectangle) -> Result<Window, Error> {
    create_hexway_window(
        WindowRole::Outline,
        WS_POPUP,
        WS_EX_TOOLWINDOW
            | WS_EX_NOACTIVATE
            | WS_EX_TOPMOST
            | WS_EX_NOREDIRECTIONBITMAP
            | WS_EX_LAYERED
            | WS_EX_TRANSPARENT,
        w!("Hexway Volume"),
        placement,
    )
}

/// Create the hover card's window: click-through and never activated, so a
/// card over the bar or a face never takes the pointer, a click or the focus
/// from what is under it.
pub fn create_card_window(placement: ScreenRectangle) -> Result<Window, Error> {
    create_hexway_window(
        WindowRole::Outline,
        WS_POPUP,
        WS_EX_TOOLWINDOW
            | WS_EX_NOACTIVATE
            | WS_EX_TOPMOST
            | WS_EX_NOREDIRECTIONBITMAP
            | WS_EX_LAYERED
            | WS_EX_TRANSPARENT,
        w!("Hexway Card"),
        placement,
    )
}

/// Create a window of a recording's chrome over the person's apps: a strip
/// of its border, or its countdown's face. Click-through and never
/// activated, its every hit test answered transparent too, so a click aimed
/// at the app under it lands there and the focus stays with that app, and
/// left out of screen captures, so it is never in
/// the video. The flag returned says whether Windows took that.
pub fn create_recording_mark_window(placement: ScreenRectangle) -> Result<(Window, bool), Error> {
    let window = create_hexway_window(
        WindowRole::Mark,
        WS_POPUP,
        WS_EX_TOOLWINDOW
            | WS_EX_NOACTIVATE
            | WS_EX_TOPMOST
            | WS_EX_NOREDIRECTIONBITMAP
            | WS_EX_LAYERED
            | WS_EX_TRANSPARENT,
        w!("Hexway Recording Mark"),
        placement,
    )?;
    // SAFETY: a window this thread just created; the affinity is a plain
    // flag on it.
    let excluded = unsafe { SetWindowDisplayAffinity(window.handle().hwnd(), WDA_EXCLUDEFROMCAPTURE) }.is_ok();
    Ok((window, excluded))
}

/// Create a tooltip's window: click-through and never activated like the
/// hover card's. It is born in screen captures; while a recording runs the
/// caller leaves it out with `set_capture_exclusion`, so no tip lands in the
/// video.
pub fn create_tip_window(placement: ScreenRectangle) -> Result<Window, Error> {
    create_hexway_window(
        WindowRole::Outline,
        WS_POPUP,
        WS_EX_TOOLWINDOW
            | WS_EX_NOACTIVATE
            | WS_EX_TOPMOST
            | WS_EX_NOREDIRECTIONBITMAP
            | WS_EX_LAYERED
            | WS_EX_TRANSPARENT,
        w!("Hexway Tip"),
        placement,
    )
}
