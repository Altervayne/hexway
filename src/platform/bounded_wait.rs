//! The bounded wait for a WinRT call that answers later: its completion
//! handler only signals that it is done, the waiting thread reads the result
//! itself, and the wait gives up at its limit. A result that is not `Send`
//! (a vector view of sessions) never has to cross a thread, and a call that
//! never completes holds its worker for the limit and no longer; its late
//! completion signals a receiver that is gone, which is harmless. Nothing in
//! Hexway waits on WinRT without one.

// -- Std Imports --
use std::sync::mpsc::{Sender, channel};
use std::time::Duration;

/// How long a start-up call or a read may take before it is abandoned.
pub(super) const CALL_LIMIT: Duration = Duration::from_secs(3);

/// Arm a completion signal with `arm`, then wait for it at most `limit`.
/// Returns whether the operation completed in time; only then may its result
/// be read. `arm` hands the sender to the operation's completion handler.
pub(super) fn finished_within(
    limit: Duration,
    arm: impl FnOnce(Sender<()>) -> windows::core::Result<()>,
) -> bool {
    let (done, finished) = channel();
    if arm(done).is_err() {
        return false;
    }
    finished.recv_timeout(limit).is_ok()
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::finished_within;
    use std::time::{Duration, Instant};

    #[test]
    fn a_signal_in_time_finishes_and_one_that_never_comes_gives_up_at_the_limit() {
        assert!(finished_within(Duration::from_secs(1), |done| {
            let _ = done.send(());
            Ok(())
        }));
        let started = Instant::now();
        let mut kept = None;
        assert!(!finished_within(Duration::from_millis(50), |done| {
            kept = Some(done);
            Ok(())
        }));
        assert!(started.elapsed() < Duration::from_secs(1));
        assert!(!finished_within(Duration::from_secs(1), |_| Err(windows::core::Error::empty())));
    }
}
