//! Wrapping a key with Windows' data protection, for the signed-in account
//! only and without ever asking the person anything. A wrapped key no longer
//! unwraps after the account's own protection is reset.

// -- Windows Imports --
use windows::Win32::Foundation::{HLOCAL, LocalFree};
use windows::Win32::Security::Cryptography::{
    CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
};
use windows::core::PCWSTR;

// -- Crate Imports --
use super::clear;
use crate::config::KeyRefused;

/// Mixed into the wrapping, so a key wrapped by another program is refused.
/// It is not a secret, and changing it loses every history.
const ENTROPY: &[u8] = b"Hexway.Hexboard.HistoryKey.1";
/// The errors that say the wrapped bytes are wrong for this account: the data
/// is invalid, a parameter is, and the key is not valid for use in its state.
const LOST: [u32; 3] = [0x8007_000D, 0x8007_0057, 0x8009_000B];

/// Bytes Windows allocated for a wrap or an unwrap, cleared and freed on drop.
pub(super) struct LocalBytes(CRYPT_INTEGER_BLOB);

impl LocalBytes {
    pub(super) fn bytes(&self) -> &[u8] {
        if self.0.pbData.is_null() {
            return &[];
        }
        // SAFETY: the call that filled the blob allocated `cbData` bytes at
        // `pbData`, freed only on drop.
        unsafe { std::slice::from_raw_parts(self.0.pbData, self.0.cbData as usize) }
    }
}

impl Drop for LocalBytes {
    fn drop(&mut self) {
        if self.0.pbData.is_null() {
            return;
        }
        // SAFETY: as in `bytes`, and `self` is borrowed exclusively.
        clear(unsafe { std::slice::from_raw_parts_mut(self.0.pbData, self.0.cbData as usize) });
        // SAFETY: the data protection calls allocate with `LocalAlloc`; the
        // block is freed once, here.
        unsafe { LocalFree(Some(HLOCAL(self.0.pbData.cast()))) };
    }
}

/// `bytes` as an input blob, which the calls only read; `None` when too long.
fn blob(bytes: &[u8]) -> Option<CRYPT_INTEGER_BLOB> {
    Some(CRYPT_INTEGER_BLOB { cbData: u32::try_from(bytes.len()).ok()?, pbData: bytes.as_ptr().cast_mut() })
}

/// `secret` wrapped for the signed-in account, or the error code.
pub(super) fn protect(secret: &[u8]) -> Result<Vec<u8>, u32> {
    protect_with(secret, ENTROPY, CRYPTPROTECT_UI_FORBIDDEN)
}

fn protect_with(secret: &[u8], entropy: &[u8], flags: u32) -> Result<Vec<u8>, u32> {
    let (Some(input), Some(entropy)) = (blob(secret), blob(entropy)) else {
        return Err(0);
    };
    let mut output = LocalBytes(CRYPT_INTEGER_BLOB::default());
    // SAFETY: both input blobs describe slices that outlive the call, which
    // only reads them; the output blob is owned by `output`.
    unsafe {
        CryptProtectData(&input, PCWSTR::null(), Some(&entropy), None, None, flags, &mut output.0)
    }
    .map_err(|error| error.code().0 as u32)?;
    Ok(output.bytes().to_vec())
}

/// The secret in `wrapped`.
pub(super) fn unprotect(wrapped: &[u8]) -> Result<LocalBytes, KeyRefused> {
    let (Some(input), Some(entropy)) = (blob(wrapped), blob(ENTROPY)) else {
        return Err(KeyRefused::Lost);
    };
    let mut output = LocalBytes(CRYPT_INTEGER_BLOB::default());
    // SAFETY: as in `protect`; no description is asked for.
    unsafe {
        CryptUnprotectData(&input, None, Some(&entropy), None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut output.0)
    }
    .map_err(|error| refusal(error.code().0 as u32))?;
    Ok(output)
}

/// Whether the failure `code` says the key is lost, or may pass: a key called
/// lost has its history moved aside, so an error not known is not enough.
fn refusal(code: u32) -> KeyRefused {
    if LOST.contains(&code) { KeyRefused::Lost } else { KeyRefused::Failed(code) }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{ENTROPY, protect, protect_with, refusal, unprotect};
    use crate::config::KeyRefused;
    use windows::Win32::Security::Cryptography::{CRYPTPROTECT_LOCAL_MACHINE, CRYPTPROTECT_UI_FORBIDDEN};

    #[test]
    fn a_secret_round_trips_and_is_not_in_its_wrapped_form() {
        let secret = *b"0123456789abcdef0123456789abcdef";
        let wrapped = protect(&secret).expect("wrapped");
        assert!(!wrapped.windows(16).any(|part| part == &secret[..16]));
        assert_eq!(unprotect(&wrapped).expect("unwrapped").bytes(), secret);
    }

    /// Where a wrapped key states its flags, after two versions and the ids of
    /// the provider and of the account's own key.
    const FLAGS_AT: usize = 40;
    const ACCOUNT_KEY_AT: usize = 24;

    #[test]
    fn a_key_is_wrapped_for_the_account_and_not_for_the_whole_machine() {
        let for_machine = |wrapped: &[u8]| {
            u32::from_le_bytes(wrapped[FLAGS_AT..FLAGS_AT + 4].try_into().unwrap()) & CRYPTPROTECT_LOCAL_MACHINE != 0
        };
        assert!(!for_machine(&protect(b"secret").unwrap()));
        // The flag does show where this looks for it.
        let open = protect_with(b"secret", ENTROPY, CRYPTPROTECT_UI_FORBIDDEN | CRYPTPROTECT_LOCAL_MACHINE).unwrap();
        assert!(for_machine(&open));
    }

    #[test]
    fn a_key_wrapped_without_this_program_s_entropy_is_refused() {
        let other = protect_with(b"secret", b"another program", CRYPTPROTECT_UI_FORBIDDEN).unwrap();
        assert!(matches!(unprotect(&other), Err(KeyRefused::Lost)));
    }

    #[test]
    fn a_key_wrapped_under_an_account_key_this_account_lacks_is_lost() {
        let mut wrapped = protect(b"secret").unwrap();
        wrapped[ACCOUNT_KEY_AT] ^= 1;
        let refused = unprotect(&wrapped).err();
        assert!(matches!(refused, Some(KeyRefused::Lost)), "{refused:?}");
    }

    #[test]
    fn only_the_errors_about_the_bytes_lose_a_key() {
        for lost in [0x8009_000B, 0x8007_000D, 0x8007_0057] {
            assert!(matches!(refusal(lost), KeyRefused::Lost));
        }
        // No RPC server, no memory, access denied, no logon session, and one
        // with no meaning.
        for passing in [0x8007_06BA, 0x8007_0008, 0x8007_0005, 0x8007_0520, 0x1234_5678] {
            assert!(matches!(refusal(passing), KeyRefused::Failed(code) if code == passing));
        }
    }
}
