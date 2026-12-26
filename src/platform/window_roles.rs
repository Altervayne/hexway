//! What each Hexway window is for, and the creator for each role. Every role
//! shares the one class and window procedure; only the extended styles differ.
//! None of them has a redirection surface: each shows only what its
//! composition visual holds. The click-through roles' creators are in
//! `click_through_windows`, the quick ring's in `ring_window`.

// -- Windows Imports --
use windows::Win32::UI::WindowsAndMessaging::{
    SetWindowDisplayAffinity, WDA_EXCLUDEFROMCAPTURE, WS_EX_APPWINDOW, WS_EX_NOACTIVATE,
    WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_OVERLAPPED, WS_OVERLAPPEDWINDOW, WS_POPUP,
    WS_CAPTION, WS_MINIMIZEBOX, WS_SYSMENU, WS_THICKFRAME, WINDOW_STYLE,
};
use windows::core::{HSTRING, PCWSTR, w};

// -- Crate Imports --
use super::Error;
use super::monitor::ScreenRectangle;
use super::program_identity::{ProgramIdentity, program_identity};
use super::module_hand_off::allow_module_open;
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
    /// A strip of a recording's border or its countdown's face: click-through
    /// like an outline, and answering every hit test transparent as well, so
    /// no click ever lands on it.
    Mark,
    /// The hidden host: the only window that acts on system broadcasts.
    Host,
    /// The settings window: an ordinary app window that activates, resizes,
    /// minimizes, and shows on taskbars and in Alt+Tab.
    Settings,
    /// A screen tool's overlay over one whole screen: activated by a click,
    /// a cross pointer over its client area.
    Overlay,
    /// The open quick ring over one whole screen: clicked, never activated.
    Ring,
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
                | WindowRole::Mark
                | WindowRole::Chip
                | WindowRole::Flyout
                | WindowRole::Overlay
                | WindowRole::Ring
        )
    }

    /// Whether the window answers every hit test transparent, so the pointer
    /// passes to the window under it even where its style would not.
    pub(super) fn passes_hit_tests(self) -> bool {
        self == WindowRole::Mark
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

/// Create the run chip's window: a top-most tool window that takes clicks and
/// never activation, so pressing Stop never takes the focus from the window a
/// step just opened. Notice chips and balloons share it. Layered only while
/// its exit lets clicks through, as Start's popup is.
pub fn create_chip_window(placement: ScreenRectangle) -> Result<Window, Error> {
    never_activated_window(w!("Hexway Run"), placement)
}

/// Create the window of the notch under a top bar: a surface as the window
/// list's, which takes the activation only while its card is open
/// (`set_activatable`), and leaves it alone as a bar does until then.
pub fn create_notch_window(placement: ScreenRectangle) -> Result<Window, Error> {
    let style = WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_NOREDIRECTIONBITMAP;
    create_hexway_window(WindowRole::Flyout, WS_POPUP, style, w!("Hexway Shelf"), placement)
}

/// A chip's window, named `caption`.
fn never_activated_window(caption: PCWSTR, placement: ScreenRectangle) -> Result<Window, Error> {
    let style = WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_NOREDIRECTIONBITMAP;
    create_hexway_window(WindowRole::Chip, WS_POPUP, style, caption, placement)
}

/// Create a recording's control bar: a chip window, so it takes clicks and
/// never the activation and the focus stays with the recorded app, left out
/// of screen captures so it is never in the video. The flag returned says
/// whether Windows took that: without it the bar must stay outside the area.
pub fn create_record_bar_window(placement: ScreenRectangle) -> Result<(Window, bool), Error> {
    let window = never_activated_window(w!("Hexway Recording"), placement)?;
    // SAFETY: a window this thread just created; the affinity is a plain
    // flag on it.
    let excluded = unsafe { SetWindowDisplayAffinity(window.handle().hwnd(), WDA_EXCLUDEFROMCAPTURE) }.is_ok();
    Ok((window, excluded))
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

/// The window text of every screen tool overlay, which another process finds
/// them by.
pub(super) const OVERLAY_CAPTION: PCWSTR = w!("Hexway Overlay");

/// Create a screen tool's overlay at `placement`, a whole screen's bounds
/// (physical pixels), so it is born at that screen's DPI and never moves. Not
/// layered: it takes every click, and a click activates it, so its keys
/// arrive here. Never in Alt+Tab. It is born in screen captures, so a remote
/// tool sees it; a grab taken while it shows leaves it out first with
/// `set_capture_exclusion`.
pub fn create_overlay_window(placement: ScreenRectangle) -> Result<Window, Error> {
    create_hexway_window(
        WindowRole::Overlay,
        WS_POPUP,
        WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOREDIRECTIONBITMAP,
        OVERLAY_CAPTION,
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
    allow_module_open(host.handle().hwnd());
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
    create_framed_window(client, dpi, title, WS_OVERLAPPEDWINDOW)
}

/// Create a window on the settings window's frame without a maximize box:
/// the Maximize command, Win+Up and a double-click on its caption do not
/// maximize it. It keeps the sizing frame the caption handling is built on,
/// so it sizes from its borders down to `set_minimum_size`'s, and the system
/// may still snap it to half a screen or stretch it vertically from the top
/// or bottom edge. `set_fixed_size` turns its borders into plain ones and
/// pins that size.
pub fn create_fixed_window(client: ScreenRectangle, dpi: u32, title: &str) -> Result<Window, Error> {
    create_framed_window(client, dpi, title, WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_THICKFRAME | WS_MINIMIZEBOX)
}

fn create_framed_window(
    client: ScreenRectangle,
    dpi: u32,
    title: &str,
    style: WINDOW_STYLE,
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
        style,
        WS_EX_APPWINDOW | WS_EX_NOREDIRECTIONBITMAP,
        PCWSTR(title.as_ptr()),
        placement,
    )?;
    window.handle().refresh_frame();
    Ok(window)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{WindowRole, create_overlay_window, create_record_bar_window};
    use crate::platform::ScreenRectangle;
    use crate::platform::click_through_windows::create_recording_mark_window;
    use crate::platform::window_state::window_role;
    use windows::Win32::UI::WindowsAndMessaging::{
        GWL_EXSTYLE, GetWindowDisplayAffinity, GetWindowLongPtrW, IsWindowVisible, WDA_EXCLUDEFROMCAPTURE, WDA_NONE,
        WS_EX_NOACTIVATE,
    };

    #[test]
    fn an_overlay_is_made_hidden_in_its_role_and_in_captures() {
        let placement = ScreenRectangle { left: 0, top: 0, right: 2, bottom: 2 };
        let overlay = create_overlay_window(placement).expect("an overlay window");
        let window = overlay.handle().hwnd();
        assert_eq!(window_role(window), Some(WindowRole::Overlay));
        let mut affinity = 0u32;
        // SAFETY: plain reads of a window this thread made and never showed.
        let visible = unsafe {
            GetWindowDisplayAffinity(window, &mut affinity).expect("the affinity reads");
            IsWindowVisible(window).as_bool()
        };
        assert_eq!(affinity, WDA_NONE.0);
        assert!(!visible, "shown only once its first frame is drawn");
    }

    #[test]
    fn a_recording_s_bar_and_marks_are_made_hidden_never_activated_and_left_out_of_captures() {
        let placement = ScreenRectangle { left: 0, top: 0, right: 2, bottom: 2 };
        let (bar, bar_excluded) = create_record_bar_window(placement).expect("a bar window");
        let (mark, mark_excluded) = create_recording_mark_window(placement).expect("a mark window");
        assert!(bar_excluded && mark_excluded, "this Windows leaves both out of captures");
        for (window, role) in [(bar.handle().hwnd(), WindowRole::Chip), (mark.handle().hwnd(), WindowRole::Mark)] {
            assert_eq!(window_role(window), Some(role));
            let mut affinity = 0u32;
            // SAFETY: plain reads of a window this thread made and never showed.
            let (visible, styles) = unsafe {
                GetWindowDisplayAffinity(window, &mut affinity).expect("the affinity reads");
                (IsWindowVisible(window).as_bool(), GetWindowLongPtrW(window, GWL_EXSTYLE) as u32)
            };
            assert_eq!(affinity, WDA_EXCLUDEFROMCAPTURE.0);
            assert!(!visible);
            assert_ne!(styles & WS_EX_NOACTIVATE.0, 0, "never activated");
        }
    }

    #[test]
    fn only_a_recording_s_mark_answers_its_hit_tests_transparent() {
        assert!(WindowRole::Mark.passes_hit_tests());
        for role in [WindowRole::Outline, WindowRole::Chip, WindowRole::Overlay, WindowRole::Ring, WindowRole::Bar, WindowRole::Popup] {
            assert!(!role.passes_hit_tests(), "{role:?} takes its own hit tests");
        }
    }
}
