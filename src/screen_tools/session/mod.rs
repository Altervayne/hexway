//! The overlay session every screen tool shares: the frozen frames with their
//! screens' places on the desktop (`frame_set`), and the session's phases and
//! the intents its host carries out (`session_state`).

// Submodules.
pub(super) mod frame_set;
pub(super) mod session_state;
