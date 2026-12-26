//! The Windows taskbar from Hexway's side: reading where it sits, hiding it
//! and putting it back with its auto-hide setting, hearing it show again,
//! what binds the takeover to this installation and build, which process
//! holds it, the lock that lets one settle or take run at a time, the looks
//! behind the self-checks of what it asks of Explorer undocumented, and
//! whether it shows apps' badges.

// Submodules.
mod badge_switch;
mod explorer_look;
mod holder;
mod machine;
mod probe_place;
mod probe_scene;
mod settle_lock;
mod show_notes;
mod state_calls;
mod state_line;
mod taskbar_exemption;
mod taskbar_hide;
mod taskbar_release;
mod taskbar_report;
mod taskbar_state;
mod taskbar_watch;
mod touch_probe;
mod windows_taskbar;

pub use badge_switch::taskbar_badges_shown;
pub use explorer_look::look_at_explorer;
pub(in crate::platform) use badge_switch::reread_taskbar_badges;
pub use machine::{machine_guid, windows_build};
pub use holder::{own_process, process_runs};
pub use settle_lock::SettleLock;
pub(in crate::platform) use state_line::CallEvent;
pub(in crate::platform) use taskbar_hide::hexway_hides_taskbars;
pub use show_notes::forget_unheard_finds;
pub use taskbar_hide::{
    await_taskbar_hidden, hide_shown_taskbars, hide_windows_taskbars, settle_unheard_shows, show_windows_taskbars,
    windows_taskbar_hidden, windows_taskbar_process,
};
pub use taskbar_exemption::{EXEMPT_LIMIT, end_taskbar_exemption, hide_taskbar_window, show_taskbar_window};
pub use taskbar_release::{TaskbarRelease, await_taskbar_release};
pub use taskbar_report::{TaskbarWindowFacts, taskbar_windows_on};
pub use taskbar_state::{TASKBAR_CALL_BOUND, set_taskbar_state, taskbar_state};
pub use taskbar_watch::TaskbarShowWatch;
pub use touch_probe::{
    TrayCommandLook, await_tray_first, end_tray_command_look, explorer_names_taskband, look_at_tray_command, stop_tray_commands,
};
pub(crate) use probe_scene::trace_probe_detail;
pub(crate) use touch_probe::probe_tray_icon;
pub(in crate::platform) use touch_probe::{note_tray_command, tray_commands_on};
pub use windows_taskbar::{hidden_taskbar_front, windows_taskbar_depths, windows_taskbar_edges};

/// Tell every app to add its icons again, to whichever tray it finds first:
/// when Hexway gives the taskbar back without its tray thread's own
/// give-back, Explorer's tray may lack icons Hexway heard.
pub fn announce_taskbar_to_apps() {
    super::tray::broadcast_taskbar_created();
}
