//! Windows' own shell surfaces in front: the notification center or a flyout,
//! the control center, Windows' Start and Search. Each is an immersive core
//! window run by one of the shell's own hosts; a Store app's core window under
//! its own program, or its frame window, is none of them. The window is read
//! with nothing sent to it.

// -- Windows Imports --
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

// -- Crate Imports --
use super::foreign_window::{class_of, process_facts, process_of};
use super::taskbar_rule::is_immersive_class;

/// One of Windows' own shell surfaces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShellSurfaceKind {
    NotificationsOrFlyout,
    ControlCenter,
    WindowsStart,
    Search,
}

/// The shell's hosts, by image file name, and the surface each runs.
const HOSTS: [(&str, ShellSurfaceKind); 4] = [
    ("ShellExperienceHost.exe", ShellSurfaceKind::NotificationsOrFlyout),
    ("ShellHost.exe", ShellSurfaceKind::ControlCenter),
    ("StartMenuExperienceHost.exe", ShellSurfaceKind::WindowsStart),
    ("SearchHost.exe", ShellSurfaceKind::Search),
];

/// The surface a window of `class` in a process running `image_file_name`
/// is: an immersive class under one of the shell's hosts, the file name in
/// any case.
pub(in crate::platform) fn shell_surface_kind(class: &str, image_file_name: &str) -> Option<ShellSurfaceKind> {
    if !is_immersive_class(class) {
        return None;
    }
    HOSTS
        .iter()
        .find(|(host, _)| host.eq_ignore_ascii_case(image_file_name))
        .map(|(_, kind)| *kind)
}

/// The file name at the end of `path`.
fn file_name(path: &str) -> &str {
    path.rsplit(['\\', '/']).next().unwrap_or(path)
}

/// The image file name of the process owning `window`, empty when unread.
fn image_file_name(window: HWND) -> String {
    let path = process_of(window).map(|process| process_facts(process).image_path).unwrap_or_default();
    file_name(&path).to_owned()
}

/// The shell surface `window` is, if it is one: the class is read first, and
/// the process only for an immersive one.
pub(in crate::platform) fn shell_surface_of(window: HWND) -> Option<ShellSurfaceKind> {
    if window.0.is_null() {
        return None;
    }
    let class = class_of(window);
    if !is_immersive_class(&class) {
        return None;
    }
    shell_surface_kind(&class, &image_file_name(window))
}

/// The shell surface in front, if one is.
pub(in crate::platform) fn front_shell_surface() -> Option<ShellSurfaceKind> {
    // SAFETY: a parameterless query.
    shell_surface_of(unsafe { GetForegroundWindow() })
}

/// `window` as the click trace says it: its class and its program's file
/// name, never its title.
pub(in crate::platform) fn traced_window(window: HWND) -> String {
    if window.0.is_null() {
        return "none".to_owned();
    }
    format!("{}/{}", class_of(window), image_file_name(window))
}

/// The window in front as the click trace says it.
pub fn traced_foreground() -> String {
    // SAFETY: a parameterless query.
    traced_window(unsafe { GetForegroundWindow() })
}

/// The window with handle `bits` as the click trace says it.
pub fn traced_window_of(bits: isize) -> String {
    traced_window(HWND(bits as *mut core::ffi::c_void))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{ShellSurfaceKind, file_name, shell_surface_kind};

    const CORE: &str = "Windows.UI.Core.CoreWindow";

    #[test]
    fn each_shell_host_s_core_window_is_its_surface_in_any_case() {
        let table = [
            ("ShellExperienceHost.exe", ShellSurfaceKind::NotificationsOrFlyout),
            ("shellhost.exe", ShellSurfaceKind::ControlCenter),
            ("STARTMENUEXPERIENCEHOST.EXE", ShellSurfaceKind::WindowsStart),
            ("SearchHost.exe", ShellSurfaceKind::Search),
        ];
        for (image, kind) in table {
            assert_eq!(shell_surface_kind(CORE, image), Some(kind), "{image}");
        }
    }

    #[test]
    fn a_store_app_s_core_window_its_frame_and_a_host_s_other_windows_are_none() {
        assert_eq!(shell_surface_kind(CORE, "Calculator.exe"), None, "a Store app's own core window");
        assert_eq!(shell_surface_kind("ApplicationFrameWindow", "ApplicationFrameHost.exe"), None);
        assert_eq!(shell_surface_kind("ApplicationFrameWindow", "ShellExperienceHost.exe"), None);
        assert_eq!(shell_surface_kind("windows.ui.core.corewindow", "ShellHost.exe"), None, "a class is exact");
        assert_eq!(shell_surface_kind(CORE, ""), None, "an unread program");
        assert_eq!(shell_surface_kind(CORE, "ShellExperienceHost.exe.bak"), None);
    }

    #[test]
    fn the_file_name_is_the_last_part_of_the_path() {
        assert_eq!(file_name("C:\\Windows\\SystemApps\\ShellHost.exe"), "ShellHost.exe");
        assert_eq!(file_name("SearchHost.exe"), "SearchHost.exe");
        assert_eq!(file_name(""), "");
    }
}
