//! The Windows taskbar from Hexway's side: reading where it sits, hiding it
//! and putting it back with its auto-hide setting, hearing it show again,
//! what binds the takeover to this installation and build, which process
//! holds it, the lock that lets one settle or take run at a time, and
//! whether it shows apps' badges.

// Submodules.
mod badge_switch;
mod holder;
mod machine;
mod settle_lock;
mod show_notes;
mod taskbar_exemption;
mod taskbar_hide;
mod taskbar_release;
mod taskbar_report;
mod taskbar_watch;
mod windows_taskbar;

pub use badge_switch::taskbar_badges_shown;
pub(in crate::platform) use badge_switch::reread_taskbar_badges;
pub use machine::{machine_guid, windows_build};
pub use holder::{own_process, process_runs};
pub use settle_lock::SettleLock;
pub use taskbar_hide::{
    await_taskbar_hidden, hide_shown_taskbars, hide_windows_taskbars, set_taskbar_state, show_windows_taskbars, taskbar_state,
    windows_taskbar_hidden, windows_taskbar_process,
};
pub use taskbar_exemption::{EXEMPT_LIMIT, end_taskbar_exemption, hide_taskbar_window, show_taskbar_window};
pub use taskbar_release::{TaskbarRelease, await_taskbar_release};
pub use taskbar_report::{TaskbarWindowFacts, taskbar_windows_on};
pub use taskbar_watch::TaskbarShowWatch;
pub use windows_taskbar::{hidden_taskbar_front, windows_taskbar_depths, windows_taskbar_edges};

/// Tell every app to add its icons again, to whichever tray it finds first:
/// when Hexway gives the taskbar back without its tray thread's own
/// give-back, Explorer's tray may lack icons Hexway heard.
pub fn announce_taskbar_to_apps() {
    super::tray::broadcast_taskbar_created();
}
