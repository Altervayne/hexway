//! One installer at a time: a setup and the uninstaller each hold the named
//! mutex `Local\Hexway.Setup` while they run, so a second one, or an
//! uninstall during an install, finds it taken and stops before it changes
//! anything. Windows releases it when its holder ends, however it ends.

// -- Windows Imports --
use windows::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, ERROR_FILE_NOT_FOUND, GetLastError, HANDLE};
use windows::Win32::System::Threading::{CreateMutexW, OpenMutexW, SYNCHRONIZATION_SYNCHRONIZE};
use windows::core::w;

/// The held mutex, released on drop.
pub struct SetupLock {
    mutex: HANDLE,
}

impl SetupLock {
    /// Take the lock, or `None` when another setup or uninstaller holds it,
    /// or it cannot be made.
    pub fn take() -> Option<SetupLock> {
        // SAFETY: a static name and no security attributes; the handle is
        // kept for the lock's life or closed at once.
        unsafe {
            let mutex = CreateMutexW(None, false, w!("Local\\Hexway.Setup")).ok()?;
            if GetLastError() == ERROR_ALREADY_EXISTS {
                let _ = CloseHandle(mutex);
                return None;
            }
            Some(SetupLock { mutex })
        }
    }

    /// Whether a setup or an uninstaller holds the lock, without taking it: a
    /// Setup that starts meanwhile is never refused. A lock that cannot be
    /// read counts as held.
    pub fn is_held() -> bool {
        // SAFETY: a static name; the handle is closed at once.
        unsafe {
            match OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, w!("Local\\Hexway.Setup")) {
                Ok(mutex) => {
                    let _ = CloseHandle(mutex);
                    true
                }
                Err(error) => error.code() != ERROR_FILE_NOT_FOUND.to_hresult(),
            }
        }
    }
}

impl Drop for SetupLock {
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
    use super::SetupLock;

    #[test]
    fn a_second_taker_is_refused_until_the_first_lets_go() {
        let first = SetupLock::take().expect("the lock is free");
        assert!(SetupLock::take().is_none(), "one installer at a time");
        assert!(SetupLock::is_held());
        drop(first);
        assert!(!SetupLock::is_held(), "looking never takes it");
        assert!(SetupLock::take().is_some(), "free again once let go");
    }
}
