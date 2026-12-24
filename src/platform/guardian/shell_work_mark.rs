//! The mark a Hexway's host carries while Hexway starts, and while it takes
//! the Windows taskbar's place or gives it back: work that waits on Explorer
//! with nothing read from the UI thread's queue, so a guardian spares it a
//! while before it asks whether to end Hexway. A window property, which the
//! guardian reads without asking Hexway's threads anything. It holds when
//! the last such work began, on the clock since boot both processes read, so
//! one left standing by mistake goes stale; one left by a crash went with
//! its host.

// -- Std Imports --
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

// -- Windows Imports --
use windows::Win32::Foundation::{HANDLE, HWND};
use windows::Win32::UI::WindowsAndMessaging::{GetPropW, RemovePropW, SetPropW};
use windows::core::{PCWSTR, w};

// -- Crate Imports --
use crate::platform::milliseconds_since_boot;
use crate::platform::window::WindowHandle;

/// The property's name.
const SHELL_WORK_MARK: PCWSTR = w!("Hexway.ShellWork");

/// This process's work.
static WORK: Mutex<Work> = Mutex::new(Work { host: 0, under_way: 0 });

/// The host the mark goes on, by its handle bits, none before Hexway
/// started; and how many pieces of work are under way, one inside another or
/// on two threads.
struct Work {
    host: isize,
    under_way: u32,
}

fn work() -> MutexGuard<'static, Work> {
    WORK.lock().unwrap_or_else(PoisonError::into_inner)
}

/// One piece of work under way, over when dropped. The mark goes with the
/// last of them.
pub struct ShellWorkMark(());

impl ShellWorkMark {
    /// Hexway starts: the mark goes on its `host`, now and for all later work.
    pub fn starting(host: WindowHandle) -> ShellWorkMark {
        work().host = host.hwnd().0 as isize;
        ShellWorkMark::begin()
    }

    /// Hexway takes the taskbar's place or gives it back. The mark counts
    /// from now, also inside other work.
    pub fn begin() -> ShellWorkMark {
        let mut work = work();
        work.under_way += 1;
        put_mark(HWND(work.host as *mut core::ffi::c_void), milliseconds_since_boot());
        ShellWorkMark(())
    }
}

impl Drop for ShellWorkMark {
    fn drop(&mut self) {
        let mut work = work();
        work.under_way = work.under_way.saturating_sub(1);
        if work.under_way == 0 {
            remove_mark(HWND(work.host as *mut core::ffi::c_void));
        }
    }
}

pub(super) fn put_mark(host: HWND, now: u64) {
    // SAFETY: a property on this process's own window, holding a number;
    // Windows sends the window nothing for it. No window at all is refused.
    unsafe {
        let _ = SetPropW(host, SHELL_WORK_MARK, Some(HANDLE(now as usize as *mut core::ffi::c_void)));
    }
}

fn remove_mark(host: HWND) {
    // SAFETY: as for the set; an absent property is fine.
    unsafe {
        let _ = RemovePropW(host, SHELL_WORK_MARK);
    }
}

/// How long ago the work the mark on `host` stands for began, `None` with no
/// mark. Only reads.
pub(super) fn shell_work_age(host: HWND) -> Option<Duration> {
    // SAFETY: reads a property of another window; never sends to it.
    let mark = unsafe { GetPropW(host, SHELL_WORK_MARK) }.0 as usize as u64;
    age_of(mark, milliseconds_since_boot())
}

/// The age at `now` of a mark that says `mark`, both in milliseconds since
/// boot; `None` for no mark, or one from later than `now`.
fn age_of(mark: u64, now: u64) -> Option<Duration> {
    now.checked_sub(mark).filter(|_| mark != 0).map(Duration::from_millis)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{ShellWorkMark, age_of, put_mark, remove_mark, shell_work_age};
    use crate::platform::milliseconds_since_boot;
    use crate::platform::window_roles::create_host_window;
    use std::time::Duration;
    use windows::Win32::Foundation::HWND;

    #[test]
    fn a_mark_ages_and_none_or_one_from_later_has_no_age() {
        assert_eq!(age_of(5_000, 65_000), Some(Duration::from_secs(60)));
        assert_eq!(age_of(5_000, 5_000), Some(Duration::ZERO));
        assert_eq!(age_of(0, 65_000), None, "no mark");
        assert_eq!(age_of(65_001, 65_000), None, "no work begins later than now");
    }

    #[test]
    fn the_mark_stands_until_the_last_work_ends_and_goes_with_its_host() {
        let host = create_host_window().expect("a Hexway host");
        let window = host.handle().hwnd();
        assert_eq!(shell_work_age(window), None);
        let starting = ShellWorkMark::starting(host.handle());
        assert!(shell_work_age(window).is_some());
        // The start began long ago: a take inside it counts from its own.
        put_mark(window, milliseconds_since_boot().saturating_sub(3_600_000).max(1));
        let stale = shell_work_age(window).expect("still marked");
        let taking = ShellWorkMark::begin();
        assert!(shell_work_age(window).is_some_and(|age| age < stale), "renewed");
        drop(taking);
        assert!(shell_work_age(window).is_some(), "the start is still under way");
        // A panic on the way out of the work clears it all the same.
        let panicked = std::panic::catch_unwind(|| {
            let _giving_back = ShellWorkMark::begin();
            panic!("the give-back fails");
        });
        assert!(panicked.is_err());
        drop(starting);
        assert_eq!(shell_work_age(window), None, "every way out clears it");
        put_mark(window, milliseconds_since_boot());
        drop(host);
        assert_eq!(shell_work_age(window), None, "a host that is gone marks nothing");
        remove_mark(HWND::default());
    }
}
