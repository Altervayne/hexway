//! Joining a thread that sends no word of its own end, at most until a
//! deadline: its end is looked at every few milliseconds, and one still
//! running then is handed back for its owner to let go. A watch a sentinel
//! thread keeps (its handle wakes the watcher) is stopped the same way, its
//! sentinel joined only once the watcher is gone, since the watcher waits on
//! the sentinel's handle; a watcher let go keeps that handle open for good.

// -- Std Imports --
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

/// How often a thread's end is looked at.
const LOOK_EVERY: Duration = Duration::from_millis(5);

/// How long a watch dropped on its own waits for its threads: they hold
/// nothing of the person's, and their stop wakes them at once.
pub(super) const WATCH_STOP_LIMIT: Duration = Duration::from_millis(500);

/// Join `thread` once it has ended, waiting until `deadline` at most; one
/// still running then comes back.
pub(super) fn join_by(thread: JoinHandle<()>, deadline: Instant) -> Result<(), JoinHandle<()>> {
    loop {
        if thread.is_finished() {
            let _ = thread.join();
            return Ok(());
        }
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(thread);
        }
        thread::sleep(left.min(LOOK_EVERY));
    }
}

/// Wait for a watch named `name` whose stop was raised until `deadline`:
/// its `watcher`, then its `sentinel`. Returns whether both were joined. A
/// watcher still waiting is let go and said, its sentinel's handle left
/// open, so the handle it waits on is never closed under it.
pub(super) fn finish_watch_by(
    name: &str,
    watcher: &mut Option<JoinHandle<()>>,
    sentinel: &mut Option<JoinHandle<()>>,
    deadline: Instant,
) -> bool {
    if let Some(thread) = watcher.take() {
        if join_by(thread, deadline).is_err() {
            eprintln!("hexway: the {name} watch did not stop in time; leaving it to the process exit");
            if let Some(sentinel) = sentinel.take() {
                std::mem::forget(sentinel);
            }
            return false;
        }
    }
    // The sentinel ended as its stop was raised; one late is let go.
    sentinel.take().is_none_or(|sentinel| join_by(sentinel, deadline).is_ok())
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{finish_watch_by, join_by};
    use std::sync::mpsc::channel;
    use std::time::{Duration, Instant};

    #[test]
    fn an_ended_thread_is_joined_and_a_running_one_comes_back_at_the_deadline() {
        let ended = std::thread::spawn(|| {});
        assert!(join_by(ended, Instant::now() + Duration::from_secs(10)).is_ok());
        let (release, held) = channel::<()>();
        let running = std::thread::spawn(move || {
            let _ = held.recv();
        });
        let started = Instant::now();
        let running = join_by(running, started + Duration::from_millis(50)).expect_err("still running");
        // Generous: the suite runs in parallel under load.
        assert!(started.elapsed() < Duration::from_secs(3));
        drop(release);
        assert!(join_by(running, Instant::now() + Duration::from_secs(10)).is_ok());
    }

    #[test]
    fn a_watcher_still_waiting_is_let_go_and_its_sentinel_kept() {
        let (release, held) = channel::<()>();
        let mut watcher = Some(std::thread::spawn(move || {
            let _ = held.recv();
        }));
        let mut sentinel = Some(std::thread::spawn(|| {}));
        assert!(!finish_watch_by("test", &mut watcher, &mut sentinel, Instant::now() + Duration::from_millis(20)));
        assert!(watcher.is_none() && sentinel.is_none(), "both let go, the sentinel's handle never closed");
        drop(release);
        let (mut watcher, mut sentinel) = (Some(std::thread::spawn(|| {})), Some(std::thread::spawn(|| {})));
        assert!(finish_watch_by("test", &mut watcher, &mut sentinel, Instant::now() + Duration::from_secs(10)));
    }
}
