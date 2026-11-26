//! The icon groups a program carries, by resource id: the build writes them
//! and a window loads the one it shows. `build.rs` compiles this file too,
//! so it holds plain constants only.

/// A program's own icon, the one its file shows: the lowest id.
pub const PROGRAM_ICON: u16 = 1;

/// Hexsnap's icon in Hexway, which runs the Hexsnap editor too.
pub const HEXSNAP_ICON: u16 = 2;
