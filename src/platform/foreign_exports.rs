//! What the layers above use of other programs' windows (`foreign`): reading,
//! following, placing and bringing them forward, and the previews of them.

#[cfg(test)]
pub use super::foreign::WindowFlags;
pub use super::foreign::{
    Activation, Foreground, ForeignWindow, MenuWatch, PlaceFrame, PlaceOutcome, PlaceState, PlaceTarget, PostAnswer,
    PostedRequest, ProcessFacts, QuietOutcome, SavedPlacement, ThumbnailLink, WindowChange, WindowIdentity, WindowOwner,
    WindowMenuState, WindowReading, WindowSnapshot, maximize_in_front, minimize_quietly, restore_quietly, snapshot_windows,
    stack_behind, WindowWatch, accepts_messages, allow_foreground, bring_forward, enumerate_windows, foreground,
    foreign_window, front_window, has_owner_window, owner_window,
    is_desktop_window, is_ghost, is_hexway_window, place_window, process_facts, read_window, request_close, request_minimize,
    refocus_dialog, return_focus, switch_back, take_menu_signals, take_window_changes, topmost_of, window_icon, window_identity, window_menu_state, window_owner,
    wait_for_a_front, window_process,
    minimize_async, trace_look, window_cloaked, window_hidden, window_hidden_bits, WindowHit, windows_at_freeze,
    WindowPresence, switch_target_presence, window_presence, window_presence_bits,
    PlacedWatch, is_maximized, own_window_dragged, standing_frame, take_placed_windows,
};
pub use super::foreign::{MenuChoice, MenuEntry, MenuHeld, MenuSession, MenuStep, MenuTrouble, read_app_menu};
pub use super::foreign::{LivePeek, ShellSurfaceKind, end_any_peek, traced_foreground, traced_window_of};
