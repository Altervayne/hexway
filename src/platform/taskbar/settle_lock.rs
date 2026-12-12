//! One settle or take of the Windows taskbar at a time: whoever puts the
//! taskbar back from the restore record, or takes its place, holds the named
//! mutex `Local\Hexway.ShellRestore` meanwhile, so two processes never both
//! read the record, set auto-hide and write the release at once. A second
//! one finds it taken and stops before it changes anything, or waits a
//! bounded while for it. Windows releases it when its holder ends, however
//! it ends.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Windows Imports --
use windows::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE};
use windows::Win32::System::Threading::CreateMutexW;
use windows::core::w;

/// How often a bounded wait looks at the lock again.
const LOOK_EVERY: Duration = Duration::from_millis(50);

/// The held mutex, released on drop.
pub struct SettleLock {
    mutex: HANDLE,
}

impl SettleLock {
    /// Take the lock, or `None` when another settle or take holds it, or it
    /// cannot be made.
    pub fn take() -> Option<SettleLock> {
        // SAFETY: a static name and no security attributes; the handle is
        // kept for the lock's life or closed at once.
        unsafe {
            let mutex = CreateMutexW(None, false, w!("Local\\Hexway.ShellRestore")).ok()?;
            if GetLastError() == ERROR_ALREADY_EXISTS {
                let _ = CloseHandle(mutex);
                return None;
            }
            Some(SettleLock { mutex })
        }
    }

    /// Take the lock, waiting at most `limit` for another settle or take to
    /// let it go.
    pub fn take_within(limit: Duration) -> Option<SettleLock> {
        let deadline = Instant::now() + limit;
        loop {
            if let Some(lock) = SettleLock::take() {
                return Some(lock);
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return None;
            }
            std::thread::sleep(left.min(LOOK_EVERY));
        }
    }
}

impl Drop for SettleLock {
    fn drop(&mut self) {
        // SAFETY: the handle opened by `take`, closed once.
        unsafe {
            let _ = CloseHandle(self.mutex);
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::SettleLock;
    use std::time::Duration;

    #[test]
    fn a_second_settle_is_refused_until_the_first_lets_go() {
        let first = SettleLock::take().expect("the lock is free");
        assert!(SettleLock::take().is_none(), "one settle or take at a time");
        assert!(SettleLock::take_within(Duration::from_millis(120)).is_none(), "a bounded wait gives up");
        let freed = std::thread::spawn(|| SettleLock::take_within(Duration::from_secs(10)).is_some());
        std::thread::sleep(Duration::from_millis(100));
        drop(first);
        assert!(freed.join().expect("the waiter ran"), "a waiter takes it once let go");
        assert!(SettleLock::take().is_some(), "free again once let go");
    }
}
