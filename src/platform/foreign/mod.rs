//! Other processes' windows: which ones the window list counts, how they are
//! followed live, what they are, and the acts Hexway makes on them. Only
//! opaque tokens and plain data leave this module.

// Submodules.
mod activation;
mod app_menu;
mod foreign_window;
mod frame_bounds;
mod menu_watch;
mod peek;
mod own_window;
mod placed_watch;
mod placement_geometry;
mod preview_source;
mod shell_surface;
mod shell_windows;
mod taskbar_rule;
mod thumbnail;
mod window_arrangement;
mod window_changes;
mod window_dialogs;
mod window_enumeration;
mod window_hits;
mod window_icon;
mod window_menu_state;
mod window_snapshot;
mod window_stacking;
mod window_identity;
mod window_presence;
mod window_requests;
mod window_watch;

pub use activation::{
    Activation, accepts_messages, allow_foreground, bring_forward, refocus_dialog, return_focus, switch_back,
};
pub(in crate::platform) use activation::grant_foreground;
pub use app_menu::{MenuChoice, MenuEntry, MenuHeld, MenuSession, MenuStep, MenuTrouble, read_app_menu};
pub use window_requests::{
    PostAnswer, PostedRequest, minimize_async, request_close, request_minimize, trace_look, window_cloaked,
    window_hidden, window_hidden_bits,
};
#[cfg(test)]
pub use foreign_window::WindowFlags;
pub use foreign_window::{
    ForeignWindow, ProcessFacts, WindowOwner, foreign_window, has_owner_window, process_facts, window_owner,
    window_process,
};
pub use menu_watch::{MenuWatch, take_menu_signals};
pub use peek::{LivePeek, end_any_peek};
pub use placed_watch::{PlacedWatch, is_maximized, own_window_dragged, standing_frame, take_placed_windows};
pub(in crate::platform) use placed_watch::{note_own_drag, note_own_window_placed};
pub use shell_surface::{ShellSurfaceKind, traced_foreground, traced_window_of};
pub(in crate::platform) use shell_surface::{front_shell_surface, traced_window};
pub use thumbnail::ThumbnailLink;
pub use window_arrangement::{PlaceFrame, PlaceOutcome, PlaceState, PlaceTarget, place_window, wait_for_a_front};
pub use window_changes::{WindowChange, take_window_changes};
pub use window_dialogs::owner_window;
pub use window_enumeration::{
    Foreground, WindowReading, enumerate_windows, foreground, front_window, is_desktop_window, is_hexway_window, read_window,
};
pub use window_hits::{WindowHit, windows_at_freeze};
pub use window_icon::window_icon;
pub use window_menu_state::{WindowMenuState, is_ghost, topmost_of, window_menu_state};
pub(in crate::platform) use foreign_window::{class_of, is_cloaked, is_listed_program, process_of, process_start};
pub(in crate::platform) use frame_bounds::{outer_rect, visible_rect};
pub(in crate::platform) use taskbar_rule::{is_immersive_class, is_tracked, read_traits};
pub(in crate::platform) use placement_geometry::overlaps;
pub(in crate::platform) use window_identity::{app_process, read_text};
pub(in crate::platform) use window_enumeration::{check_badge_window, screen_of, top_level_handles, tracked_handles};
pub(in crate::platform) use window_icon::icon_pixels;
pub use window_snapshot::{SavedPlacement, WindowSnapshot, snapshot_windows};
pub use window_stacking::{
    QuietOutcome, maximize_in_front, minimize_quietly, restore_quietly, stack_behind,
};
pub use window_identity::{WindowIdentity, window_identity};
pub use window_presence::{WindowPresence, switch_target_presence, window_presence, window_presence_bits};
pub use window_watch::WindowWatch;
pub(super) use window_watch::{is_shell_hook, receive_shell_hook, shell_hook_message};
