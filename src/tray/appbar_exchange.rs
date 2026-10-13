//! One appbar message sent straight to Explorer's tray, as shell32 sends it
//! when Explorer's tray is first: a message that brings a rectangle back
//! gets a shared section made for Explorer's process, the copy names that
//! process and carries the section's handle whole, and once Explorer has
//! answered the rectangle is read from the section through Explorer's
//! process. The section is freed through Explorer's process on every
//! outcome. The calls are hands a test can fake.

// -- Crate Imports --
use super::appbar_copy::{APPBAR_COPY_SIZE, APPBAR_DATA_SIZE, AppbarData, appbar_copy, rect_read_back};

/// What one exchange asks of Windows.
pub(crate) trait ExchangeHands {
    /// Make a section holding `bytes`, its handle valid in `process`.
    fn make_section(&mut self, bytes: &[u8; APPBAR_DATA_SIZE], process: u32) -> Option<u64>;
    /// The section's bytes as the tray left them, mapped from `process`.
    fn read_section(&mut self, handle: u64, process: u32) -> Option<[u8; APPBAR_DATA_SIZE]>;
    fn free_section(&mut self, handle: u64, process: u32);
    /// Send `copy` to Explorer's tray; its answer, or `None` when none came
    /// within the wait.
    fn send(&mut self, copy: &[u8; APPBAR_COPY_SIZE]) -> Option<usize>;
}

/// What came back from Explorer's tray.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Exchanged {
    pub(crate) answer: usize,
    /// The rectangle the tray left, for a message that brings one back.
    pub(crate) rect: Option<(i32, i32, i32, i32)>,
}

/// Send `message` with `data` to the tray of Explorer's `process`;
/// `carries_rect` for a message that brings a rectangle back. `None` when
/// no answer came, or a rectangle was due and could not be read.
pub(crate) fn exchange(
    hands: &mut impl ExchangeHands,
    data: &AppbarData,
    message: u32,
    carries_rect: bool,
    process: u32,
) -> Option<Exchanged> {
    let section = if carries_rect { Some(hands.make_section(&data.bytes(), process)?) } else { None };
    let answer = hands.send(&appbar_copy(data, message, section.unwrap_or(0), process));
    let rect = section.and_then(|handle| {
        let bytes = answer.and_then(|_| hands.read_section(handle, process));
        hands.free_section(handle, process);
        bytes.as_ref().and_then(|bytes| rect_read_back(bytes))
    });
    let answer = answer?;
    if carries_rect && rect.is_none() {
        return None;
    }
    Some(Exchanged { answer, rect })
}
