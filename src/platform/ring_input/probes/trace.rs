//! What the ring's hooks did with each key and side button, noted by their
//! callbacks in a test build only, so a probe that fails can show whether an
//! event was never heard, passed on or swallowed. Noting takes two atomics, as
//! the callback may neither wait nor allocate.

// -- Std Imports --
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

// -- Crate Imports --
use super::part::say_at;
use crate::platform::milliseconds_since_boot;

/// More than any probe sends one ring.
const CAPACITY: usize = 1024;
const DOWN: u64 = 1 << 8;
const SWALLOWED: u64 = 1 << 9;
const LATE_BITS: u32 = 16;
const TIME_BITS: u32 = 32;

static EVENTS: [AtomicU64; CAPACITY] = [const { AtomicU64::new(0) }; CAPACITY];
static NOTED: AtomicUsize = AtomicUsize::new(0);
static TOLD: AtomicUsize = AtomicUsize::new(0);

/// Note one event, sent at `sent` on the clock of 32-bit milliseconds. A side
/// button goes by its virtual key.
pub(in crate::platform::ring_input) fn note(key: u32, down: bool, swallowed: bool, sent: u32) {
    let now = milliseconds_since_boot();
    let late = (now as u32).wrapping_sub(sent).cast_signed().clamp(0, i32::from(u16::MAX)) as u64;
    let word = u64::from(key & 0xFF)
        | if down { DOWN } else { 0 }
        | if swallowed { SWALLOWED } else { 0 }
        | late << LATE_BITS
        | now << TIME_BITS;
    let place = NOTED.load(Ordering::Relaxed);
    if let Some(event) = EVENTS.get(place) {
        event.store(word, Ordering::Relaxed);
        NOTED.store(place + 1, Ordering::Release);
    }
}

/// Say every event noted since the last telling.
pub(super) fn tell() {
    let noted = NOTED.load(Ordering::Acquire);
    for event in &EVENTS[TOLD.swap(noted, Ordering::Relaxed)..noted] {
        let word = event.load(Ordering::Relaxed);
        let way = if word & DOWN != 0 { "down" } else { "up" };
        let fate = if word & SWALLOWED != 0 { "swallowed" } else { "passed on" };
        let late = word >> LATE_BITS & u64::from(u16::MAX);
        say_at(word >> TIME_BITS, &format!("hook: key {} {way}, {fate}, heard {late} ms after it was sent", word & 0xFF));
    }
}
