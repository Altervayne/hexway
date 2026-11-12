//! Which windows get a button: Explorer's rule, extended. A top-level window
//! counts when it is visible; it is an app window, or it has no owner and is
//! neither a tool window nor a no-activate one; DWM does not cloak it; it is
//! not the shell's desktop; it is not one of Windows' own shell surfaces; and
//! it is not one of Hexway's. The rule is a pure function over the traits;
//! only the reader touches Win32, and none of its reads sends anything to the
//! window.

// -- Windows Imports --
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::WindowsAndMessaging::{
    GW_OWNER, GWL_EXSTYLE, GetShellWindow, GetWindow, GetWindowLongPtrW, IsWindowVisible,
    WS_EX_APPWINDOW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
};

// -- Crate Imports --
use super::foreign_window::{class_of, is_cloaked, process_of};

/// The classes of Windows' own shell surfaces: a toast, the notification
/// center, a flyout. Each stays visible and is shown and hidden by cloaking,
/// so the style clauses pass it; Explorer never lists one. A Store app lists
/// through its frame window, never through its core window.
const IMMERSIVE_CLASSES: &[&str] = &["Windows.UI.Core.CoreWindow"];

// ##########
// # Traits #
// ##########

/// What the rule reads of one window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::platform) struct WindowTraits {
    pub(in crate::platform) visible: bool,
    pub(in crate::platform) app_window: bool,
    pub(in crate::platform) tool_window: bool,
    pub(in crate::platform) no_activate: bool,
    pub(in crate::platform) owned: bool,
    pub(in crate::platform) cloaked: bool,
    pub(in crate::platform) is_shell: bool,
    /// One of Windows' own shell surfaces, such as a toast.
    pub(in crate::platform) immersive_shell: bool,
    pub(in crate::platform) is_ours: bool,
}

/// Whether a window passes every clause but cloaking: such a window is kept
/// track of while cloaked, so a desktop switch lists it again without reading
/// it afresh.
pub(in crate::platform) fn is_tracked(traits: WindowTraits) -> bool {
    let shown_by_style =
        traits.app_window || (!traits.owned && !traits.tool_window && !traits.no_activate);
    traits.visible
        && shown_by_style
        && !traits.is_shell
        && !traits.immersive_shell
        && !traits.is_ours
}

/// Whether the taskbar list's badge calls for a window are taken, apart from
/// the book's own caps: `alive` and `is_root` say the handle names a window
/// that is its own root. A window counts whether it is shown or not, since an
/// app hides to its tray and goes on sending its badges, and the badge waits
/// for the button; everything else is `is_tracked`'s rule. Answers whether
/// the window is shown, or the reason it is refused.
pub(in crate::platform) fn badge_window_verdict(
    alive: bool,
    is_root: bool,
    traits: WindowTraits,
) -> Result<bool, &'static str> {
    if !alive {
        Err("no such window")
    } else if traits.is_ours {
        Err("own window")
    } else if !is_root {
        Err("child window")
    } else if !is_tracked(WindowTraits { visible: true, ..traits }) {
        Err("not a taskbar window")
    } else {
        Ok(traits.visible)
    }
}

/// Whether a window gets a button now.
#[cfg(test)]
fn is_listed(traits: WindowTraits) -> bool {
    is_tracked(traits) && !traits.cloaked
}

// ##########
// # Reader #
// ##########

/// The traits of `window`, read without sending it anything.
pub(in crate::platform) fn read_traits(window: HWND) -> WindowTraits {
    let class = class_of(window);
    // SAFETY: each call reads the window's own state on any handle; a handle
    // that names no window reads as invisible.
    unsafe {
        let extended = GetWindowLongPtrW(window, GWL_EXSTYLE) as u32;
        WindowTraits {
            visible: IsWindowVisible(window).as_bool(),
            app_window: extended & WS_EX_APPWINDOW.0 != 0,
            tool_window: extended & WS_EX_TOOLWINDOW.0 != 0,
            no_activate: extended & WS_EX_NOACTIVATE.0 != 0,
            owned: GetWindow(window, GW_OWNER).is_ok_and(|owner| !owner.0.is_null()),
            cloaked: is_cloaked(window),
            is_shell: GetShellWindow() == window || is_desktop_class(&class),
            immersive_shell: is_immersive_class(&class),
            is_ours: process_of(window) == Some(GetCurrentProcessId()),
        }
    }
}

/// Whether `class` is one of the desktop's own windows behind the icons.
fn is_desktop_class(class: &str) -> bool {
    class == "Progman" || class == "WorkerW"
}

/// Whether `class` is one of Windows' own shell surfaces. Exact and
/// case-sensitive, as every class compare here is: Windows reports a class
/// in the spelling it was registered with.
pub(in crate::platform) fn is_immersive_class(class: &str) -> bool {
    IMMERSIVE_CLASSES.contains(&class)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{WindowTraits, badge_window_verdict, is_immersive_class, is_listed, is_tracked};

    fn plain() -> WindowTraits {
        WindowTraits {
            visible: true,
            ..WindowTraits::default()
        }
    }

    #[test]
    fn a_plain_visible_unowned_window_is_listed() {
        assert!(is_listed(plain()));
        assert!(!is_listed(WindowTraits {
            visible: false,
            ..plain()
        }));
    }

    #[test]
    fn owned_tool_and_no_activate_windows_are_left_out_unless_app_windows() {
        for traits in [
            WindowTraits {
                owned: true,
                ..plain()
            },
            WindowTraits {
                tool_window: true,
                ..plain()
            },
            WindowTraits {
                no_activate: true,
                ..plain()
            },
        ] {
            assert!(!is_listed(traits), "{traits:?}");
            assert!(is_listed(WindowTraits {
                app_window: true,
                ..traits
            }));
        }
    }

    #[test]
    fn a_cloaked_window_is_tracked_but_not_listed() {
        let cloaked = WindowTraits {
            cloaked: true,
            ..plain()
        };
        assert!(is_tracked(cloaked));
        assert!(!is_listed(cloaked));
    }

    #[test]
    fn the_desktop_and_our_own_windows_never_count_even_as_app_windows() {
        for traits in [
            WindowTraits {
                is_shell: true,
                app_window: true,
                ..plain()
            },
            WindowTraits {
                is_ours: true,
                app_window: true,
                ..plain()
            },
        ] {
            assert!(!is_tracked(traits), "{traits:?}");
        }
    }

    #[test]
    fn a_shown_shell_surface_is_never_tracked_even_as_an_app_window() {
        for app_window in [false, true] {
            let surface = WindowTraits {
                immersive_shell: true,
                app_window,
                ..plain()
            };
            assert!(!is_tracked(surface), "{surface:?}");
            assert!(!is_listed(surface), "{surface:?}");
        }
        assert!(is_listed(plain()), "a plain window still lists");
    }

    #[test]
    fn a_hidden_top_level_window_of_another_process_takes_badges() {
        let hidden = WindowTraits { visible: false, ..plain() };
        assert_eq!(badge_window_verdict(true, true, hidden), Ok(false));
        assert_eq!(badge_window_verdict(true, true, plain()), Ok(true));
        assert_eq!(badge_window_verdict(true, true, WindowTraits { cloaked: true, ..hidden }), Ok(false));
    }

    #[test]
    fn badges_are_refused_for_own_child_dead_and_non_taskbar_windows_shown_or_not() {
        for visible in [false, true] {
            let traits = WindowTraits { visible, ..plain() };
            assert_eq!(badge_window_verdict(false, true, traits), Err("no such window"));
            assert_eq!(badge_window_verdict(true, false, traits), Err("child window"));
            let ours = WindowTraits { is_ours: true, app_window: true, ..traits };
            assert_eq!(badge_window_verdict(true, true, ours), Err("own window"));
            for refused in [
                WindowTraits { is_shell: true, ..traits },
                WindowTraits { immersive_shell: true, app_window: true, ..traits },
                WindowTraits { tool_window: true, ..traits },
                WindowTraits { owned: true, ..traits },
            ] {
                assert_eq!(badge_window_verdict(true, true, refused), Err("not a taskbar window"), "{refused:?}");
            }
        }
    }

    #[test]
    fn only_the_exact_core_window_class_is_a_shell_surface() {
        assert!(is_immersive_class("Windows.UI.Core.CoreWindow"));
        for near_miss in [
            "Windows.UI.Core.",
            "windows.ui.core.corewindow",
            "WINDOWS.UI.CORE.COREWINDOW",
            "Windows.UI.Core.CoreWindow ",
            "ApplicationFrameWindow",
            "",
        ] {
            assert!(!is_immersive_class(near_miss), "{near_miss:?}");
        }
    }
}
