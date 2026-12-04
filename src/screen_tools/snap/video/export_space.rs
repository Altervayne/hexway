//! The room an export of an edited recording needs on its folder's volume:
//! the bytes its video is expected to take at the rate it is written at,
//! with a fifth to spare, and the floor a recording stops at beside them.
//! Replace needs the same: the recording it replaces stays whole until the
//! finished file takes its place, so the whole export counts. Room that
//! cannot be read refuses nothing.

// -- Crate Imports --
use crate::screen_tools::snap::record_space::STOP_FLOOR;

/// The bytes an output lasting `output_ms` at `bits_per_second` is expected
/// to take, a fifth over its rate.
pub fn export_estimate(output_ms: u64, bits_per_second: u32) -> u64 {
    let bytes = u128::from(output_ms) * u128::from(bits_per_second) / 8_000;
    u64::try_from(bytes * 6 / 5).unwrap_or(u64::MAX)
}

/// Whether an export expected to take `estimate` bytes may start with
/// `free` bytes left on its volume, when known.
pub fn export_has_room(free: Option<u64>, estimate: u64) -> bool {
    free.is_none_or(|free| free >= estimate.saturating_add(STOP_FLOOR))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{export_estimate, export_has_room};

    const MEGABYTE: u64 = 1 << 20;

    #[test]
    fn the_estimate_is_the_rate_over_the_length_and_a_fifth() {
        assert_eq!(export_estimate(10_000, 8_000_000), 12_000_000, "10 MB of video, and a fifth");
        assert_eq!(export_estimate(0, 8_000_000), 0);
        assert_eq!(export_estimate(60_000, 0), 0);
        assert_eq!(export_estimate(u64::MAX, u32::MAX), u64::MAX, "never wraps");
    }

    #[test]
    fn an_export_needs_its_estimate_and_the_stop_floor_and_unknown_room_refuses_nothing() {
        let estimate = 50 * MEGABYTE;
        assert!(export_has_room(Some(350 * MEGABYTE), estimate), "exactly enough");
        assert!(!export_has_room(Some(350 * MEGABYTE - 1), estimate));
        assert!(!export_has_room(Some(300 * MEGABYTE), 1), "the floor alone is not room for a byte");
        assert!(export_has_room(Some(300 * MEGABYTE), 0));
        assert!(!export_has_room(Some(u64::MAX - 1), u64::MAX), "an estimate past every volume");
        assert!(export_has_room(None, u64::MAX), "room that cannot be read refuses nothing");
    }
}
