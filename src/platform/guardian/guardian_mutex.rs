//! One guardian per Hexway: a guardian holds the named mutex
//! `Local\Hexway.Guardian.<pid>` for the Hexway process it watches, so a
//! second one started for the same Hexway finds it taken and ends before it
//! watches anything. `Local\` names are per session, as Hexway is. Windows
//! releases it when its holder ends, however it ends.

// -- Windows Imports --
use windows::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE};
use windows::Win32::System::Threading::CreateMutexW;
use windows::core::HSTRING;

/// The held mutex, released on drop.
pub struct GuardianMutex {
    mutex: HANDLE,
}

/// The mutex's name for the Hexway process `process_id`.
fn mutex_name(process_id: u32) -> String {
    format!("Local\\Hexway.Guardian.{process_id}")
}

impl GuardianMutex {
    /// Take the mutex for the Hexway process `process_id`, or `None` when
    /// another guardian holds it, or it cannot be made.
    pub fn take(process_id: u32) -> Option<GuardianMutex> {
        let name = HSTRING::from(mutex_name(process_id));
        // SAFETY: a name that outlives the call and no security attributes;
        // the handle is kept for the mutex's life or closed at once.
        unsafe {
            let mutex = CreateMutexW(None, false, &name).ok()?;
            if GetLastError() == ERROR_ALREADY_EXISTS {
                let _ = CloseHandle(mutex);
                return None;
            }
            Some(GuardianMutex { mutex })
        }
    }
}

impl Drop for GuardianMutex {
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
    use super::{GuardianMutex, mutex_name};

    #[test]
    fn one_guardian_per_hexway_and_each_hexway_its_own() {
        assert_eq!(mutex_name(4242), r"Local\Hexway.Guardian.4242");
        // An id no Hexway of this test run holds: `u32::MAX - 7` is never a
        // process id, as Windows hands out multiples of four.
        let first = GuardianMutex::take(u32::MAX - 7).expect("free");
        assert!(GuardianMutex::take(u32::MAX - 7).is_none(), "a second guardian for the same Hexway");
        assert!(GuardianMutex::take(u32::MAX - 11).is_some(), "another Hexway's is its own");
        drop(first);
        assert!(GuardianMutex::take(u32::MAX - 7).is_some(), "free again once let go");
    }
}
