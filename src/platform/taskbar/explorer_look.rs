//! A look at the Explorer that owns the Windows taskbar, which never sends
//! it anything: how long ago its process started. An Explorer still
//! starting its taskbar answers the shell's calls late, so a caller blocked
//! on them reads hung for a while that is Explorer's, not its own.

// -- Std Imports --
use std::time::Duration;

// -- Windows Imports --
use windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime;

// -- Crate Imports --
use super::windows_taskbar::windows_taskbar_windows;
use crate::platform::foreign::process_start;

/// What a look found of the Explorer that owns the Windows taskbar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExplorerLook {
    /// How long ago its process started, `None` when unread.
    pub age: Option<Duration>,
}

/// Look at the Explorer that owns the Windows taskbar, `None` while no
/// Explorer shows one. Only reads.
pub fn look_at_explorer() -> Option<ExplorerLook> {
    let (_, process) = windows_taskbar_windows().into_iter().next()?;
    Some(ExplorerLook { age: age_of(process_start(process), system_ticks()) })
}

/// The time now, in 100 ns ticks since 1601 in UTC, the clock a process's
/// start is read on.
fn system_ticks() -> u64 {
    // SAFETY: reads the system clock; no pointer is involved.
    let time = unsafe { GetSystemTimeAsFileTime() };
    (u64::from(time.dwHighDateTime) << 32) | u64::from(time.dwLowDateTime)
}

/// How long before `now` a process that started at `started` did, both in
/// 100 ns ticks; `None` for a start unread or after `now`.
fn age_of(started: u64, now: u64) -> Option<Duration> {
    let ticks = now.checked_sub(started).filter(|_| started != 0)?;
    Some(Duration::from_nanos(ticks.saturating_mul(100)))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{age_of, system_ticks};
    use crate::platform::foreign::process_start;
    use std::time::Duration;

    #[test]
    fn an_age_counts_the_ticks_since_the_start_and_an_unread_or_later_start_has_none() {
        assert_eq!(age_of(1_000, 1_000 + 300_000_000), Some(Duration::from_secs(30)));
        assert_eq!(age_of(1_000, 1_000), Some(Duration::ZERO));
        assert_eq!(age_of(0, 1_000), None, "unread");
        assert_eq!(age_of(2_000, 1_000), None, "a clock set back");
    }

    #[test]
    fn this_process_started_on_the_clock_the_age_reads() {
        let age = age_of(process_start(std::process::id()), system_ticks()).expect("this process's start reads");
        assert!(age < Duration::from_secs(3_600), "{age:?}");
    }
}
