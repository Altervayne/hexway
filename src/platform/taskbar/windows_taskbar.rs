//! The Windows taskbar's windows, read and never watched: the main screen's
//! `Shell_TrayWnd` and each other screen's `Shell_SecondaryTrayWnd`, the edge
//! each sits on and how far into its screen it reaches. Only a window of
//! those classes that `explorer.exe` owns is the Windows taskbar: Hexway's
//! own tray window, seen from any process, or another shell's never is. While
//! Hexway hides the Windows taskbar, its hidden windows reserve no strip, but
//! the edge stays the taskbar's: it keeps that edge's auto-hide slot, so no
//! bar of Hexway's pops out there.

// -- Windows Imports --
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::WindowsAndMessaging::{FindWindowExW, GetWindowRect, GetWindowThreadProcessId, IsWindowVisible};
use windows::core::PCWSTR;

// -- Crate Imports --
use super::taskbar_hide::hexway_hides_taskbars;
use crate::config::DockEdge;
use crate::platform::foreign::process_facts;
use crate::platform::monitor::ScreenRectangle;

/// The window classes of the Windows taskbar on the main screen and on the
/// others.
pub(super) const TASKBAR_CLASSES: [&str; 2] = ["Shell_TrayWnd", "Shell_SecondaryTrayWnd"];

/// Every window of the Windows taskbar, on every screen, with the process
/// that owns it: windows of those classes another program owns are left
/// out, each owner's image read once per call.
pub(super) fn windows_taskbar_windows() -> Vec<(HWND, u32)> {
    // SAFETY: reads this process's id.
    let own = unsafe { GetCurrentProcessId() };
    let mut explorers: Vec<(u32, bool)> = Vec::new();
    let mut runs_explorer = |owner: u32| match explorers.iter().find(|(process, _)| *process == owner) {
        Some((_, explorer)) => *explorer,
        None => {
            let explorer = is_explorer_image(&process_facts(owner).image_path);
            explorers.push((owner, explorer));
            explorer
        }
    };
    let mut windows = Vec::new();
    for class in TASKBAR_CLASSES {
        let wide: Vec<u16> = class.encode_utf16().chain(Some(0)).collect();
        let mut after: Option<HWND> = None;
        // SAFETY: a NUL-terminated class name; top-level windows only.
        while let Ok(taskbar) = unsafe { FindWindowExW(None, after, PCWSTR(wide.as_ptr()), PCWSTR::null()) } {
            after = Some(taskbar);
            let mut owner = 0;
            // SAFETY: a window the system just named, and an out process id.
            unsafe { GetWindowThreadProcessId(taskbar, Some(&mut owner)) };
            if is_windows_taskbar(owner, own) && runs_explorer(owner) {
                windows.push((taskbar, owner));
            }
        }
    }
    windows
}

/// The edges of the screen `monitor` the Windows taskbar sits on, shown,
/// auto-hidden, or hidden by Hexway.
/// Whether Explorer's hidden taskbar window took the foreground (WK-6): what
/// Hexway gives back to the window that had the keyboard, so a Win+T or Win+B
/// that reached the hidden taskbar loses nothing.
pub fn hidden_taskbar_front() -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{GetClassNameW, GetForegroundWindow, IsWindowVisible};
    // SAFETY: plain queries about the foreground window.
    unsafe {
        let front = GetForegroundWindow();
        if front.0.is_null() || IsWindowVisible(front).as_bool() {
            return false;
        }
        let mut name = [0u16; 32];
        let length = GetClassNameW(front, &mut name);
        let name = String::from_utf16_lossy(&name[..length as usize]);
        TASKBAR_CLASSES.iter().any(|class| name.eq_ignore_ascii_case(class))
    }
}

pub fn windows_taskbar_edges(monitor: ScreenRectangle) -> Vec<DockEdge> {
    taskbars_on(monitor, false).into_iter().map(|(edge, _)| edge).collect()
}

/// Whether a taskbar-class window of the process `owner` may be the Windows
/// taskbar: one of Hexway's own is not, nor a window no process owns.
fn is_windows_taskbar(owner: u32, own: u32) -> bool {
    owner != 0 && owner != own
}

/// Whether the full image path `image` names the program `explorer.exe`; an
/// image that cannot be read is not.
fn is_explorer_image(image: &str) -> bool {
    image.to_ascii_lowercase().ends_with("\\explorer.exe")
}

/// Each edge of the screen `monitor` the Windows taskbar sits on, with how
/// far into the screen it reaches, in pixels: its thickness when shown, a
/// sliver when auto-hidden, nothing while Hexway hides it.
pub fn windows_taskbar_depths(monitor: ScreenRectangle) -> Vec<(DockEdge, i32)> {
    taskbars_on(monitor, true)
}

/// Whether a window of the Windows taskbar, `visible` or not, reaches into
/// its screen while Hexway hides the taskbar (`hexway_hides`) or not: a
/// window Hexway hid reaches nothing.
fn reaches_into_screen(hexway_hides: bool, visible: bool) -> bool {
    visible || !hexway_hides
}

/// The edges of `monitor` the taskbar's windows sit on, with their depths;
/// with `reaching`, only the windows that reach into the screen.
fn taskbars_on(monitor: ScreenRectangle, reaching: bool) -> Vec<(DockEdge, i32)> {
    let hiding = hexway_hides_taskbars();
    let mut edges = Vec::new();
    for (taskbar, _) in windows_taskbar_windows() {
        // SAFETY: asks whether a window the system just named is visible.
        let visible = unsafe { IsWindowVisible(taskbar) }.as_bool();
        if reaching && !reaches_into_screen(hiding, visible) {
            continue;
        }
        let mut rect = RECT::default();
        // SAFETY: a window the system just named, and an out rectangle.
        if unsafe { GetWindowRect(taskbar, &mut rect) }.is_ok() {
            let bounds = ScreenRectangle { left: rect.left, top: rect.top, right: rect.right, bottom: rect.bottom };
            if let Some(edge) = taskbar_edge(bounds, monitor) {
                let depth = if reaches_into_screen(hiding, visible) { depth_into(bounds, monitor, edge) } else { 0 };
                edges.push((edge, depth));
            }
        }
    }
    edges
}

/// How far a taskbar at `taskbar` on `edge` reaches into `monitor`.
pub(super) fn depth_into(taskbar: ScreenRectangle, monitor: ScreenRectangle, edge: DockEdge) -> i32 {
    let depth = match edge {
        DockEdge::Top => taskbar.bottom - monitor.top,
        DockEdge::Bottom => monitor.bottom - taskbar.top,
        DockEdge::Left => taskbar.right - monitor.left,
        DockEdge::Right => monitor.right - taskbar.left,
    };
    depth.clamp(0, monitor.width().min(monitor.height()))
}

/// The rows an auto-hidden taskbar leaves showing on its own screen, at most.
pub(super) const SLIVER: i32 = 4;

/// The edge of `monitor` a taskbar at `taskbar` sits on, if it sits on that
/// screen: the long side decides whether it runs along the top and bottom or
/// the sides, and its centre which of the two. A taskbar sits on an edge
/// when it lies inside the screen there, or hides past it leaving a sliver;
/// one hidden on a neighbouring screen, crossing onto this one past the
/// shared edge, does not.
pub(super) fn taskbar_edge(taskbar: ScreenRectangle, monitor: ScreenRectangle) -> Option<DockEdge> {
    let overlaps = taskbar.left < monitor.right
        && taskbar.right > monitor.left
        && taskbar.top < monitor.bottom
        && taskbar.bottom > monitor.top;
    if !overlaps {
        return None;
    }
    let center_x = (taskbar.left + taskbar.right) / 2;
    let center_y = (taskbar.top + taskbar.bottom) / 2;
    let edge = if taskbar.width() >= taskbar.height() {
        if center_y < (monitor.top + monitor.bottom) / 2 {
            DockEdge::Top
        } else {
            DockEdge::Bottom
        }
    } else if center_x < (monitor.left + monitor.right) / 2 {
        DockEdge::Left
    } else {
        DockEdge::Right
    };
    let sits = match edge {
        DockEdge::Top => taskbar.top >= monitor.top || taskbar.bottom <= monitor.top + SLIVER,
        DockEdge::Bottom => {
            taskbar.bottom <= monitor.bottom || taskbar.top >= monitor.bottom - SLIVER
        }
        DockEdge::Left => taskbar.left >= monitor.left || taskbar.right <= monitor.left + SLIVER,
        DockEdge::Right => {
            taskbar.right <= monitor.right || taskbar.left >= monitor.right - SLIVER
        }
    };
    sits.then_some(edge)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{is_explorer_image, is_windows_taskbar, reaches_into_screen, taskbar_edge};
    use crate::config::DockEdge;
    use crate::platform::ScreenRectangle;

    fn rect(left: i32, top: i32, right: i32, bottom: i32) -> ScreenRectangle {
        ScreenRectangle {
            left,
            top,
            right,
            bottom,
        }
    }

    #[test]
    fn a_taskbar_names_the_edge_of_the_screen_it_sits_on_shown_or_hidden() {
        let screen = rect(0, 0, 1920, 1080);
        assert_eq!(taskbar_edge(rect(0, 1032, 1920, 1080), screen), Some(DockEdge::Bottom));
        assert_eq!(
            taskbar_edge(rect(0, 1078, 1920, 1126), screen),
            Some(DockEdge::Bottom),
            "auto-hidden, two pixels showing"
        );
        assert_eq!(taskbar_edge(rect(0, 0, 1920, 48), screen), Some(DockEdge::Top));
        assert_eq!(taskbar_edge(rect(1872, 0, 1920, 1080), screen), Some(DockEdge::Right));
        assert_eq!(taskbar_edge(rect(1920, 1032, 3840, 1080), screen), None, "another screen");
    }

    #[test]
    fn a_hidden_taskbar_crossing_onto_the_screen_below_is_not_that_screens() {
        let upper = rect(0, 0, 1920, 1080);
        let lower = rect(0, 1080, 1920, 2160);
        let hidden = rect(0, 1078, 1920, 1126);
        assert_eq!(taskbar_edge(hidden, upper), Some(DockEdge::Bottom));
        assert_eq!(taskbar_edge(hidden, lower), None);
        let hidden_left = rect(1918, 0, 1966, 1080);
        assert_eq!(taskbar_edge(hidden_left, rect(1920, 0, 3840, 1080)), None);
        assert_eq!(taskbar_edge(hidden_left, upper), Some(DockEdge::Right));
    }

    #[test]
    fn a_taskbar_reaches_its_thickness_into_the_screen_or_a_sliver_when_hidden() {
        let screen = rect(0, 0, 1920, 1080);
        assert_eq!(super::depth_into(rect(0, 1032, 1920, 1080), screen, DockEdge::Bottom), 48);
        assert_eq!(super::depth_into(rect(0, 1078, 1920, 1126), screen, DockEdge::Bottom), 2);
        assert_eq!(super::depth_into(rect(0, 0, 1920, 40), screen, DockEdge::Top), 40);
        assert_eq!(super::depth_into(rect(1860, 0, 1920, 1080), screen, DockEdge::Right), 60);
    }

    #[test]
    fn a_squarish_taskbar_runs_along_its_longer_side() {
        let screen = rect(0, 0, 1920, 1080);
        assert_eq!(taskbar_edge(rect(0, 1000, 100, 1080), screen), Some(DockEdge::Bottom));
        assert_eq!(taskbar_edge(rect(1840, 900, 1920, 1000), screen), Some(DockEdge::Right));
    }

    #[test]
    fn a_taskbar_window_hexway_hid_reaches_nothing_and_any_other_reaches_its_strip() {
        assert!(!reaches_into_screen(true, false), "hidden by Hexway");
        assert!(reaches_into_screen(true, true), "shown again by Explorer");
        assert!(reaches_into_screen(false, false), "hidden by someone else: Hexway counts on nothing");
        assert!(reaches_into_screen(false, true));
    }

    #[test]
    fn a_taskbar_window_of_hexway_s_own_process_is_never_the_windows_taskbar() {
        assert!(is_windows_taskbar(4120, 9000));
        assert!(!is_windows_taskbar(9000, 9000), "Hexway's own tray window");
        assert!(!is_windows_taskbar(0, 9000), "a window that is gone");
    }

    #[test]
    fn only_a_window_explorer_exe_owns_is_the_windows_taskbar() {
        assert!(is_explorer_image("C:\\Windows\\explorer.exe"));
        assert!(is_explorer_image("C:\\WINDOWS\\EXPLORER.EXE"), "any case");
        assert!(!is_explorer_image("C:\\Users\\a\\AppData\\Local\\Programs\\Hexway\\hexway.exe"), "Hexway's tray window");
        assert!(!is_explorer_image("C:\\Tools\\cairo_explorer.exe"), "another shell");
        assert!(!is_explorer_image(""), "an image that cannot be read");
    }
}
