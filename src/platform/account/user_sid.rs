//! The signed-in account's SID as text, read from this process's token and
//! formatted here, so no conversion call of the security API is needed. It
//! keys the account picture and the sign-in task, checks the sign-in
//! screen's cached name, and is never printed.

// -- Windows Imports --
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::Security::{
    GetSidIdentifierAuthority, GetSidSubAuthority, GetSidSubAuthorityCount, GetTokenInformation,
    TOKEN_QUERY, TOKEN_USER, TokenUser,
};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

/// The token's user record is small; this many bytes always hold it.
const TOKEN_ROOM: usize = 256;

/// This process's account SID, as `S-1-...`, or `None` when the token cannot
/// be read.
pub(in crate::platform) fn current_user_sid() -> Option<String> {
    let mut token = HANDLE::default();
    // SAFETY: the current process's pseudo handle; the token handle is
    // closed below.
    unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) }.ok()?;
    let text = sid_of_token(token);
    // SAFETY: the token opened above, closed once.
    let _ = unsafe { CloseHandle(token) };
    text
}

fn sid_of_token(token: HANDLE) -> Option<String> {
    // Aligned for the record the call writes at its start.
    let mut buffer = [0u64; TOKEN_ROOM / 8];
    let mut needed = 0u32;
    // SAFETY: the buffer holds `TOKEN_ROOM` bytes, which the call writes at
    // most.
    unsafe {
        GetTokenInformation(
            token,
            TokenUser,
            Some(buffer.as_mut_ptr().cast()),
            TOKEN_ROOM as u32,
            &mut needed,
        )
    }
    .ok()?;
    // SAFETY: the call wrote a `TOKEN_USER` at the buffer's start, and its SID
    // points into the same buffer, alive for this function.
    unsafe {
        let user = &*(buffer.as_ptr().cast::<TOKEN_USER>());
        let sid = user.User.Sid;
        let authority = (*GetSidIdentifierAuthority(sid)).Value;
        let count = u32::from(*GetSidSubAuthorityCount(sid));
        let parts: Vec<u32> = (0..count).map(|index| *GetSidSubAuthority(sid, index)).collect();
        Some(sid_text(authority, &parts))
    }
}

/// A SID's text: `S-1-`, the authority (in decimal when it fits 32 bits, else
/// in hexadecimal), then each sub-authority.
pub(super) fn sid_text(authority: [u8; 6], parts: &[u32]) -> String {
    let mut text = String::from("S-1-");
    if authority[0] == 0 && authority[1] == 0 {
        let low = u32::from_be_bytes([authority[2], authority[3], authority[4], authority[5]]);
        text.push_str(&low.to_string());
    } else {
        text.push_str("0x");
        for byte in authority {
            text.push_str(&format!("{byte:02X}"));
        }
    }
    for part in parts {
        text.push('-');
        text.push_str(&part.to_string());
    }
    text
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::sid_text;

    #[test]
    fn a_sid_reads_as_windows_writes_it() {
        let authority = [0, 0, 0, 0, 0, 5];
        assert_eq!(sid_text(authority, &[21, 1, 2, 3, 1001]), "S-1-5-21-1-2-3-1001");
        assert_eq!(sid_text([0, 0, 0, 0, 0, 1], &[0]), "S-1-1-0");
        assert_eq!(sid_text([0, 0, 0, 0, 0, 5], &[]), "S-1-5");
        assert_eq!(sid_text([1, 2, 0, 0, 0, 5], &[7]), "S-1-0x010200000005-7");
        assert_eq!(sid_text([0, 0, 255, 255, 255, 255], &[]), "S-1-4294967295");
    }
}
