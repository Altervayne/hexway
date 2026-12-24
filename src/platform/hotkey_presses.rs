//! The presses of numbered hotkeys, each kept with its own moment and the
//! pointer's place until the next handler call takes it, so one that lands
//! while the thread is busy is still judged from when it was made.

// -- Std Imports --
use std::cell::RefCell;
use std::time::Duration;

// -- Windows Imports --
use windows::Win32::UI::WindowsAndMessaging::{GetMessagePos, GetMessageTime};

// -- Crate Imports --
use super::input::PhysicalPoint;
use super::local_time::milliseconds_since_boot;

/// One press of a numbered hotkey.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HotkeyPress {
    pub number: u16,
    /// When, on the clock of `milliseconds_since_boot`.
    pub at: Duration,
    /// Where the pointer was on the desktop, in physical pixels.
    pub pointer: PhysicalPoint,
}

thread_local! {
    /// The presses not yet taken, oldest first.
    static PRESSED: RefCell<Vec<HotkeyPress>> = const { RefCell::new(Vec::new()) };
}

/// Note the press of numbered hotkey `number`, the message being processed.
pub(super) fn note_numbered_hotkey(number: u16) {
    // SAFETY: parameterless queries about the message being processed.
    let (time, place) = unsafe { (GetMessageTime() as u32, GetMessagePos()) };
    let press = HotkeyPress { number, at: message_moment(time, milliseconds_since_boot()), pointer: message_point(place) };
    PRESSED.with(|pressed| pressed.borrow_mut().push(press));
}

/// Every numbered hotkey pressed since the last call, oldest first.
pub fn take_pressed_hotkeys() -> Vec<HotkeyPress> {
    PRESSED.with(|pressed| std::mem::take(&mut *pressed.borrow_mut()))
}

/// The moment of a message's 32-bit `time`, which wraps every 49 days, at
/// `now` on the clock that does not.
fn message_moment(time: u32, now: u64) -> Duration {
    // A time just ahead of the clock reads as now.
    let age = i64::from((now as u32).wrapping_sub(time) as i32).max(0) as u64;
    Duration::from_millis(now.saturating_sub(age))
}

/// The point of a message's packed position: two signed 16-bit coordinates.
fn message_point(place: u32) -> PhysicalPoint {
    PhysicalPoint { x: i32::from(place as u16 as i16), y: i32::from((place >> 16) as u16 as i16) }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{message_moment, message_point};
    use crate::platform::PhysicalPoint;

    #[test]
    fn a_press_keeps_its_own_moment_and_place_however_late_it_is_taken() {
        let milliseconds = |time, now| message_moment(time, now).as_millis();
        assert_eq!(milliseconds(5_000, 5_300), 5_000);
        assert_eq!(milliseconds(5_010, 5_000), 5_000, "a clock read just behind the message");
        let wrapped = (1u64 << 32) + 40;
        assert_eq!(milliseconds(u32::MAX - 9, wrapped), u128::from(wrapped) - 50, "across the 49 day wrap");
        assert_eq!(message_point(0x0010_0020), PhysicalPoint { x: 32, y: 16 });
        assert_eq!(message_point(0xFF38_F600), PhysicalPoint { x: -2560, y: -200 }, "a screen left of and above the first");
    }
}
