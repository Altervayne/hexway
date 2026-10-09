//! Whether a run's last window may come forward at its end: only when no
//! window the run did not take came forward while it ran, so it never covers
//! one the person opened or turned to. Start closing as the run begins hands
//! the foreground back to the window that was in front before it opened;
//! that return, within the close, is Hexway's own and not the person's.

// -- Std Imports --
use std::time::{Duration, Instant};

/// How long after a run begins the window in front before Start may come
/// back as Start closes.
pub(in crate::app) const CLOSE_GRACE: Duration = Duration::from_secs(2);

/// Whether the person took over during the run: a window in `came_forward`
/// (each with when) that the run did not take (`claimed`), the window in
/// front before Start (`returned_to`) coming back within the close excepted.
pub(in crate::app) fn taken_over(
    came_forward: &[(isize, Instant)],
    claimed: &[isize],
    returned_to: Option<isize>,
    started: Instant,
) -> bool {
    came_forward.iter().any(|(bits, at)| {
        let start_closing =
            returned_to == Some(*bits) && at.saturating_duration_since(started) < CLOSE_GRACE;
        !claimed.contains(bits) && !start_closing
    })
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{CLOSE_GRACE, taken_over};
    use std::time::{Duration, Instant};

    #[test]
    fn start_handing_the_foreground_back_is_not_the_person_taking_over() {
        let started = Instant::now();
        let soon = started + Duration::from_millis(150);
        assert!(
            !taken_over(&[(5, soon)], &[], Some(5), started),
            "Start closing"
        );
        assert!(
            taken_over(&[(5, started + CLOSE_GRACE)], &[], Some(5), started),
            "turning back to it later is the person"
        );
        assert!(
            taken_over(&[(6, soon)], &[], Some(5), started),
            "another window"
        );
        assert!(
            !taken_over(&[(7, soon)], &[7], Some(5), started),
            "the run's own window"
        );
        assert!(!taken_over(&[], &[], None, started));
    }
}
