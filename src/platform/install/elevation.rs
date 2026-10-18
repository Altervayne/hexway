//! Whether this process runs elevated through a UAC prompt. Setup refuses to
//! install then: the per-user folders would be whoever elevated, and a
//! Hexway it opened would run elevated too. A token that is full because UAC
//! is off is not elevated in this sense, and is allowed.

// -- Windows Imports --
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::Security::{GetTokenInformation, TOKEN_ELEVATION_TYPE, TOKEN_QUERY, TokenElevationType, TokenElevationTypeFull};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

/// Whether this process's token is the full one a UAC prompt gave.
pub fn runs_elevated() -> bool {
    let mut token = HANDLE::default();
    // SAFETY: this process's own pseudo handle; the token opened is closed
    // below.
    if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) }.is_err() {
        return false;
    }
    let mut kind = TOKEN_ELEVATION_TYPE::default();
    let mut written = 0u32;
    // SAFETY: the token is open for query; the information is written into
    // `kind`, exactly its size.
    let read = unsafe {
        GetTokenInformation(
            token,
            TokenElevationType,
            Some((&mut kind as *mut TOKEN_ELEVATION_TYPE).cast()),
            size_of::<TOKEN_ELEVATION_TYPE>() as u32,
            &mut written,
        )
    };
    // SAFETY: the token opened above, closed once.
    unsafe {
        let _ = CloseHandle(token);
    }
    read.is_ok() && kind == TokenElevationTypeFull
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::runs_elevated;

    #[test]
    fn the_answer_is_stable_for_this_process() {
        assert_eq!(runs_elevated(), runs_elevated());
    }
}
