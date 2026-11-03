//! What each Hexway window is for, and the creator for each role. Every role
//! shares the one class and window procedure; only the extended styles differ.
//! None of them has a redirection surface: each shows only what its
//! composition visual holds.

// -- Windows Imports --
use windows::Win32::UI::WindowsAndMessaging::{
    WS_EX_APPWINDOW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_OVERLAPPEDWINDOW, WS_POPUP,
};
use windows::core::{HSTRING, PCWSTR, w};

// -- Crate Imports --
use super::Error;
use super::monitor::ScreenRectangle;
use super::program_identity::{ProgramIdentity, program_identity};
use super::quit_for_setup::allow_quit_for_setup;
use super::single_instance::allow_show_settings;
use super::taskbar_created::allow_taskbar_created;
use super::window::Window;
use super::window_class::create_hexway_window;
use super::window_frame::frame_thickness_at;

// ########
// # Role #
// ########

/// What a window is for, so the shared window procedure can tell them apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum WindowRole {
    Bar,
    /// Start: activatable, placed by Hexway at every open.
    Popup,
    /// The click-through window that carries Start's outer shadow.
    Shadow,
    /// The click-through window a dragged tile rides in, above Start.
    Drag,
    /// The run chip beside the Start button: clicked, never activated.
    Chip,
    /// A window list surface off a bar (the picker, a menu, the overflow
    /// list): activated by the click that opens it, placed by Hexway at each
    /// open.
    Flyout,
    /// The click-through window that shows, on one screen, where a hive's
    /// windows land while they move.
    Outline,
    /// The hidden host: the only window that acts on system broadcasts.
    Host,
    /// The settings window: an ordinary app window that activates, resizes,
    /// minimizes, and shows on taskbars and in Alt+Tab.
    Settings,
}

impl WindowRole {
    /// Whether the window ignores the rectangle `WM_DPICHANGED` suggests. Hexway
    /// places these itself at the target monitor's scale; the suggestion is
    /// computed from the old size and would scale them a second time.
    pub(super) fn ignores_dpi_suggestion(self) -> bool {
        matches!(
            self,
            WindowRole::Popup
                | WindowRole::Shadow
                | WindowRole::Drag
                | WindowRole::Outline
                | WindowRole::Chip
                | WindowRole::Flyout
        )
    }
}

// ############
// # Creators #
// ############

/// Create the undecorated, no-activate, top-most tool-window bar at `placement`
/// (physical pixels). Top-most like the shell's own taskbar, so a dragged window
/// passes under it; the appbar steps it out of that band while a fullscreen
/// window is open. The window is shown separately via `Window::show`, once its
/// surface has drawn a frame.
pub fn create_bar_window(placement: ScreenRectangle) -> Result<Window, Error> {
    create_hexway_window(
        WindowRole::Bar,
        WS_POPUP,
        WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_NOREDIRECTIONBITMAP,
        w!("Hexway"),
        placement,
    )
}

/// Create the activatable, top-most tool-window popup that backs Start. Unlike
/// the bar it takes activation, so it receives keyboard input and a click
/// outside it deactivates it; it never registers an appbar. Layered only
/// while its exit lets clicks through (`set_click_through`).
pub fn create_popup_window(placement: ScreenRectangle) -> Result<Window, Error> {
    create_hexway_window(
        WindowRole::Popup,
        WS_POPUP,
        WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOREDIRECTIONBITMAP,
        w!("Hexway Start"),
        placement,
    )
}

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

/// Create the run chip's window: a top-most tool window that takes clicks and
/// never activation, so pressing Stop never takes the focus from the window a
/// step just opened. Notice chips and balloons share it. Layered only while
/// its exit lets clicks through, as Start's popup is.
pub fn create_chip_window(placement: ScreenRectangle) -> Result<Window, Error> {
    create_hexway_window(
        WindowRole::Chip,
        WS_POPUP,
        WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_NOREDIRECTIONBITMAP,
        w!("Hexway Run"),
        placement,
    )
}

/// Create a window list surface: a top-most tool window that takes the
/// foreground when the click that opens it gives Hexway the right, so its
/// keys arrive here and a click elsewhere closes it. Never in Alt+Tab.
/// Layered only while its exit lets clicks through, as Start's popup is.
pub fn create_flyout_window(placement: ScreenRectangle) -> Result<Window, Error> {
    create_hexway_window(
        WindowRole::Flyout,
        WS_POPUP,
        WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOREDIRECTIONBITMAP,
        w!("Hexway Windows"),
        placement,
    )
}

/// Create the status panels' window: a surface of its own beside the window
/// list's, taking the foreground as that one does when a click opens it.
/// Layered only while its exit lets clicks through, as Start's popup is.
pub fn create_status_window(placement: ScreenRectangle) -> Result<Window, Error> {
    create_hexway_window(
        WindowRole::Flyout,
        WS_POPUP,
        WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOREDIRECTIONBITMAP,
        w!("Hexway Status"),
        placement,
    )
}

/// Create the never-shown host window: the stable target for worker wakeups and
/// the owner of the app-wide timers, alive for as long as the app runs, and the
/// one window that acts on system broadcasts. It is a zero-size, no-activate tool
/// window at the origin, and it is top-level on purpose: a message-only
/// (`HWND_MESSAGE`) window never receives the system's broadcast messages.
/// Its title is this process's identity's, which launches search for.
pub fn create_host_window() -> Result<Window, Error> {
    host_window_of(&program_identity())
}

/// Create the host window of a program of `identity`.
pub(super) fn host_window_of(identity: &ProgramIdentity) -> Result<Window, Error> {
    let placement = ScreenRectangle {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    let title = HSTRING::from(identity.host_title);
    let host = create_hexway_window(
        WindowRole::Host,
        WS_POPUP,
        WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
        PCWSTR(title.as_ptr()),
        placement,
    )?;
    allow_taskbar_created(host.handle().hwnd());
    allow_show_settings(host.handle().hwnd(), identity);
    allow_quit_for_setup(host.handle().hwnd());
    Ok(host)
}

/// Create the settings window, hidden, its client area at `client` (physical
/// pixels) on a screen of `dpi`: an ordinary overlapped window that
/// activates, resizes, and shows on every taskbar and in Alt+Tab. Not
/// top-most, so it sits among the person's own windows, under the bars. Its
/// caption is Hexway's own, drawn in the client area once the frame is
/// refreshed, so only the left, right and bottom frame lie outside `client`.
/// `title` names it in Alt+Tab and on Explorer's taskbar.
pub fn create_settings_window(
    client: ScreenRectangle,
    dpi: u32,
    title: &str,
) -> Result<Window, Error> {
    let title = HSTRING::from(title);
    let frame = frame_thickness_at(dpi);
    let placement = ScreenRectangle {
        left: client.left - frame,
        top: client.top,
        right: client.right + frame,
        bottom: client.bottom + frame,
    };
    let window = create_hexway_window(
        WindowRole::Settings,
        WS_OVERLAPPEDWINDOW,
        WS_EX_APPWINDOW | WS_EX_NOREDIRECTIONBITMAP,
        PCWSTR(title.as_ptr()),
        placement,
    )?;
    window.handle().refresh_frame();
    Ok(window)
}
