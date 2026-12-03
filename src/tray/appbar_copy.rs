//! An appbar message (`dwData` 0) as shell32 sends it to the tray window:
//! the appbar's data with its window as a 32-bit value and a 64-bit
//! `lParam` (40 bytes), the message, a zero word, the 64-bit handle of the
//! shared section that brings the rectangle back (zero when none does), and
//! the process that handle is valid in, the tray window's own, padded to 64
//! bytes. The section holds the same 40 bytes. A caller in the tray
//! window's own process gets a pointer no other process can map in place of
//! a section, so while Hexway's tray window is the one `SHAppBarMessage`
//! finds, Hexway's own bars build this copy themselves, with a section made
//! for Explorer's process, and hand it to Explorer's tray. Explorer answers
//! 1 even to a copy it cannot use, so its answer proves nothing.
//! Reverse-engineered, like the icon payloads.

// -- Crate Imports --
use super::wire::word_at;

/// The size of the appbar's data, in the copy and in its shared section.
pub(crate) const APPBAR_DATA_SIZE: usize = 40;
/// The size of the whole copy.
pub(crate) const APPBAR_COPY_SIZE: usize = 64;

/// Where each field starts.
const WINDOW_AT: usize = 4;
const CALLBACK_AT: usize = 8;
pub(super) const EDGE_AT: usize = 12;
pub(super) const RECT_AT: usize = 16;
const LPARAM_AT: usize = 32;
pub(super) const MESSAGE_AT: usize = 40;
const SHARED_AT: usize = 48;
const PROCESS_AT: usize = 56;

/// One appbar's data, as the copy carries it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct AppbarData {
    /// The appbar's window, as its low 32 bits.
    pub(crate) window: u32,
    pub(crate) callback: u32,
    pub(crate) edge: u32,
    /// Left, top, right, bottom, in screen pixels.
    pub(crate) rect: (i32, i32, i32, i32),
    pub(crate) lparam: i64,
}

impl AppbarData {
    /// The 40 bytes: its own size first, then each field.
    pub(crate) fn bytes(&self) -> [u8; APPBAR_DATA_SIZE] {
        let (left, top, right, bottom) = self.rect;
        let mut bytes = [0u8; APPBAR_DATA_SIZE];
        put(&mut bytes, 0, &(APPBAR_DATA_SIZE as u32).to_le_bytes());
        put(&mut bytes, WINDOW_AT, &self.window.to_le_bytes());
        put(&mut bytes, CALLBACK_AT, &self.callback.to_le_bytes());
        put(&mut bytes, EDGE_AT, &self.edge.to_le_bytes());
        for (index, side) in [left, top, right, bottom].into_iter().enumerate() {
            put(&mut bytes, RECT_AT + index * 4, &side.to_le_bytes());
        }
        put(&mut bytes, LPARAM_AT, &self.lparam.to_le_bytes());
        bytes
    }
}

/// The whole copy of `data` for `message`, `shared` naming the section that
/// brings the rectangle back, whole, and `process` the one it is valid in.
pub(crate) fn appbar_copy(data: &AppbarData, message: u32, shared: u64, process: u32) -> [u8; APPBAR_COPY_SIZE] {
    let mut bytes = [0u8; APPBAR_COPY_SIZE];
    put(&mut bytes, 0, &data.bytes());
    put(&mut bytes, MESSAGE_AT, &message.to_le_bytes());
    put(&mut bytes, SHARED_AT, &shared.to_le_bytes());
    put(&mut bytes, PROCESS_AT, &process.to_le_bytes());
    bytes
}

/// The rectangle the tray left in a shared section's `bytes`; `None` when
/// the section is short or no longer says it is appbar data.
pub(crate) fn rect_read_back(bytes: &[u8]) -> Option<(i32, i32, i32, i32)> {
    if bytes.len() < APPBAR_DATA_SIZE || word_at(bytes, 0)? != APPBAR_DATA_SIZE as u32 {
        return None;
    }
    let side = |index: usize| word_at(bytes, RECT_AT + index * 4).map(|word| word as i32);
    Some((side(0)?, side(1)?, side(2)?, side(3)?))
}

fn put(bytes: &mut [u8], offset: usize, field: &[u8]) {
    bytes[offset..offset + field.len()].copy_from_slice(field);
}

// ###########
// # Routing #
// ###########

/// How one of Hexway's own appbar messages travels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AppbarRoute {
    /// Through `SHAppBarMessage`, to whichever tray window is first.
    Shell,
    /// Straight to Explorer's own tray window, by its handle bits.
    Direct(isize),
    /// Hexway holds the tray but Explorer's tray window is not found:
    /// through the shell all the same, and said.
    Fallback,
}

/// How a message travels while Hexway's tray is `held` or not; `explorer`
/// finds Explorer's tray window, and is asked only while held.
pub(crate) fn appbar_route(held: bool, explorer: impl FnOnce() -> Option<isize>) -> AppbarRoute {
    if !held {
        return AppbarRoute::Shell;
    }
    explorer().map_or(AppbarRoute::Fallback, AppbarRoute::Direct)
}
