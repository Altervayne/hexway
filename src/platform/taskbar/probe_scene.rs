//! The probe icon's trace line, `probe detail`, while the shell trace is on:
//! the probe's calls, notes and rule, then the scene around it, every
//! top-level `Shell_TrayWnd` in z-order with whose it is, the one apps find
//! now, and the other processes of this program in this session, each told
//! a guardian, a host or windowless by the windows it owns. Facts only;
//! nothing is sent to any window. No title and no path is said.

// -- Windows Imports --
use windows::Win32::Foundation::HWND;
use windows::Win32::System::RemoteDesktop::{WTS_CURRENT_SERVER_HANDLE, WTS_PROCESS_INFOW, WTSEnumerateProcessesW, WTSFreeMemory};
use windows::Win32::UI::WindowsAndMessaging::{FindWindowExW, FindWindowW};
use windows::core::{PCWSTR, w};

// -- Crate Imports --
use crate::platform::foreign::window_process;
use crate::platform::program_identity::{GUARDIAN, HEXWAY};
use crate::platform::single_instance::hosts_of;
use crate::platform::tray::{is_explorer_process, trace_start};
use crate::tray::{IconProbe, probe_notes_detail};

/// Whose a `Shell_TrayWnd` is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TrayOwner {
    Own,
    Explorer,
    /// Another process of this program's.
    Hexway,
    Other,
}

/// One `Shell_TrayWnd`: its handle bits, its process, and whose it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct TraySeen {
    window: usize,
    process: Option<u32>,
    owner: TrayOwner,
}

/// What another process of this program shows itself as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum OtherHexway {
    Guardian,
    Host,
    Windowless,
}

/// The windows and processes around a probe.
#[derive(Clone, Debug, PartialEq, Eq)]
struct ProbeScene {
    trays: Vec<TraySeen>,
    first: Option<usize>,
    others: Vec<(u32, OtherHexway)>,
}

/// Trace `probe`, judged `verdict` by the app, with the scene around it.
pub(crate) fn trace_probe_detail(probe: &IconProbe, verdict: &str) {
    trace_start("probe detail", || format!("(verdict {verdict}, {}; {})", probe_notes_detail(probe), scene_detail(&look_at_scene())));
}

/// The first `Shell_TrayWnd`, the one the shell asks, by its handle bits.
pub(super) fn first_tray_window() -> Option<usize> {
    // SAFETY: a static class name; finds the window the shell would ask.
    unsafe { FindWindowW(w!("Shell_TrayWnd"), PCWSTR::null()) }.ok().map(|window| window.0 as usize)
}

fn look_at_scene() -> ProbeScene {
    let own = std::process::id();
    let hexways = this_program_processes();
    let mut trays = Vec::new();
    let mut after: Option<HWND> = None;
    // SAFETY: a static class name; top-level windows only, in z-order.
    while let Ok(found) = unsafe { FindWindowExW(None, after, w!("Shell_TrayWnd"), PCWSTR::null()) } {
        after = Some(found);
        let process = window_process(found.0 as isize);
        let owner = match process {
            Some(process) if process == own => TrayOwner::Own,
            Some(process) if hexways.contains(&process) => TrayOwner::Hexway,
            Some(process) if is_explorer_process(process) => TrayOwner::Explorer,
            _ => TrayOwner::Other,
        };
        trays.push(TraySeen { window: found.0 as usize, process, owner });
    }
    let (guardians, hosts) = (hosts_of(&GUARDIAN), hosts_of(&HEXWAY));
    let owns = |hosts: &[(HWND, u32)], process: u32| hosts.iter().any(|(_, owner)| *owner == process);
    let others = hexways
        .into_iter()
        .map(|process| {
            let shown = if owns(&guardians, process) {
                OtherHexway::Guardian
            } else if owns(&hosts, process) {
                OtherHexway::Host
            } else {
                OtherHexway::Windowless
            };
            (process, shown)
        })
        .collect();
    ProbeScene { trays, first: first_tray_window(), others }
}

/// The other processes in this session running a program of this one's
/// file name.
fn this_program_processes() -> Vec<u32> {
    let Some(name) = std::env::current_exe().ok().and_then(|path| Some(path.file_name()?.to_string_lossy().into_owned())) else {
        return Vec::new();
    };
    let mut list: *mut WTS_PROCESS_INFOW = std::ptr::null_mut();
    let mut count = 0;
    // SAFETY: out pointers to a list the system allocates, freed below.
    if unsafe { WTSEnumerateProcessesW(Some(WTS_CURRENT_SERVER_HANDLE), 0, 1, &mut list, &mut count) }.is_err() || list.is_null() {
        return Vec::new();
    }
    // SAFETY: the `count` entries the call just wrote, read before the free.
    let entries = unsafe { std::slice::from_raw_parts(list, count as usize) };
    let own = std::process::id();
    let session = entries.iter().find(|entry| entry.ProcessId == own).map(|entry| entry.SessionId);
    let named = |entry: &WTS_PROCESS_INFOW| {
        // SAFETY: a name the list holds, null-terminated, read before the free.
        !entry.pProcessName.is_null() && unsafe { entry.pProcessName.to_string() }.is_ok_and(|found| found.eq_ignore_ascii_case(&name))
    };
    let found = entries
        .iter()
        .filter(|entry| Some(entry.SessionId) == session && entry.ProcessId != own && named(entry))
        .map(|entry| entry.ProcessId)
        .collect();
    // SAFETY: the list the call allocated, freed once, not read after.
    unsafe { WTSFreeMemory(list.cast()) };
    found
}

/// The scene's part of the trace line.
fn scene_detail(scene: &ProbeScene) -> String {
    let handle = |bits: Option<usize>| bits.map_or_else(|| "none".to_owned(), |bits| format!("0x{bits:X}"));
    let trays: Vec<String> = scene
        .trays
        .iter()
        .map(|tray| {
            let process = tray.process.map_or_else(|| "unknown".to_owned(), |process| process.to_string());
            let owner = match tray.owner {
                TrayOwner::Own => "own",
                TrayOwner::Explorer => "explorer",
                TrayOwner::Hexway => "other hexway",
                TrayOwner::Other => "other",
            };
            format!("0x{:X} pid {process} {owner}", tray.window)
        })
        .collect();
    let others: Vec<String> = scene
        .others
        .iter()
        .map(|(process, shown)| {
            let shown = match shown {
                OtherHexway::Guardian => "guardian",
                OtherHexway::Host => "host",
                OtherHexway::Windowless => "windowless",
            };
            format!("{process} {shown}")
        })
        .collect();
    let listed = |items: Vec<String>| if items.is_empty() { "none".to_owned() } else { items.join(", ") };
    format!("trays: {}; first now {}; other hexway: {}", listed(trays), handle(scene.first), listed(others))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{OtherHexway, ProbeScene, TrayOwner, TraySeen, scene_detail};

    #[test]
    fn the_scene_names_each_tray_window_by_whose_it_is_and_each_other_process_by_what_it_shows() {
        let scene = ProbeScene {
            trays: vec![
                TraySeen { window: 0x3C4D, process: Some(5120), owner: TrayOwner::Own },
                TraySeen { window: 0x1A2B, process: Some(812), owner: TrayOwner::Explorer },
                TraySeen { window: 0x5E6F, process: Some(6044), owner: TrayOwner::Hexway },
                TraySeen { window: 0x7788, process: None, owner: TrayOwner::Other },
            ],
            first: Some(0x3C4D),
            others: vec![(6044, OtherHexway::Guardian), (7010, OtherHexway::Host), (7020, OtherHexway::Windowless)],
        };
        assert_eq!(
            scene_detail(&scene),
            concat!(
                "trays: 0x3C4D pid 5120 own, 0x1A2B pid 812 explorer, 0x5E6F pid 6044 other hexway, 0x7788 pid unknown other; ",
                "first now 0x3C4D; other hexway: 6044 guardian, 7010 host, 7020 windowless"
            )
        );
    }

    #[test]
    fn an_empty_scene_says_none_for_each_part() {
        let scene = ProbeScene { trays: Vec::new(), first: None, others: Vec::new() };
        assert_eq!(scene_detail(&scene), "trays: none; first now none; other hexway: none");
    }
}
