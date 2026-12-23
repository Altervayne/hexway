//! Sealing for the clipboard history: the keys of `config`'s sealed store.
//! Each key is 256 random bits, wrapped by the data protection of the
//! signed-in Windows account (`wrap`), and seals with AES-256-GCM
//! (`aes_gcm`). No key leaves this folder: the store sees wrapped bytes and a
//! sealer. It protects against other accounts and a stolen disk, not against
//! a program running as the same person.

#![cfg_attr(not(test), expect(dead_code, reason = "nothing records the clipboard yet"))]

// Submodules.
mod aes_gcm;
mod wrap;

// -- Windows Imports --
use windows::Win32::Security::Cryptography::{BCRYPT_USE_SYSTEM_PREFERRED_RNG, BCryptGenRandom};

// -- Crate Imports --
use self::aes_gcm::GcmKey;
use crate::config::{KeyKeeper, KeyRefused, MadeKey, SealError, Sealer};

const KEY_BYTES: usize = 32;

/// The keys of the signed-in Windows account.
pub struct AccountKeys;

impl KeyKeeper for AccountKeys {
    fn make(&self) -> Result<MadeKey, u32> {
        let mut secret = Secret(Box::new([0; KEY_BYTES]));
        fill_random(&mut *secret.0)?;
        let wrapped = wrap::protect(&*secret.0)?;
        Ok(MadeKey { wrapped, sealer: Box::new(GcmKey::import(&secret.0)?) })
    }

    fn unwrap(&self, wrapped: &[u8]) -> Result<Box<dyn Sealer>, KeyRefused> {
        let secret = wrap::unprotect(wrapped)?;
        let secret = secret.bytes().try_into().map_err(|_| KeyRefused::Lost)?;
        Ok(Box::new(GcmKey::import(secret).map_err(KeyRefused::Failed)?))
    }
}

impl Sealer for GcmKey {
    fn seal(&self, plain: &[u8], context: &[u8]) -> Result<Vec<u8>, SealError> {
        GcmKey::seal(self, plain, context)
    }

    fn open(&self, sealed: &[u8], context: &[u8]) -> Result<Vec<u8>, SealError> {
        GcmKey::open(self, sealed, context)
    }
}

/// A key's bytes, on the heap so a move leaves no copy, cleared on drop.
struct Secret(Box<[u8; KEY_BYTES]>);

impl Drop for Secret {
    fn drop(&mut self) {
        clear(&mut *self.0);
    }
}

/// Zero `bytes` with writes the compiler keeps though nothing reads them.
fn clear(bytes: &mut [u8]) {
    for byte in bytes {
        // SAFETY: a valid, aligned and exclusive reference to one byte.
        unsafe { std::ptr::write_volatile(byte, 0) };
    }
    std::sync::atomic::compiler_fence(std::sync::atomic::Ordering::SeqCst);
}

/// Fill `bytes` from the system's random generator, or its error code.
fn fill_random(bytes: &mut [u8]) -> Result<(), u32> {
    // SAFETY: the call writes only inside the slice; the system generator
    // takes no provider handle.
    let status = unsafe { BCryptGenRandom(None, bytes, BCRYPT_USE_SYSTEM_PREFERRED_RNG) };
    if status.is_ok() { Ok(()) } else { Err(status.0 as u32) }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{AccountKeys, clear};
    use crate::config::scratch::ScratchDirectory;
    use crate::config::{HistoryStore, KeyKeeper, KeyRefused, SealError, StoreCondition, StoredFormat};
    use crate::hexboard::{Item, Kind};

    #[test]
    fn a_wrapped_key_opens_what_it_sealed_and_a_changed_one_is_lost() {
        let made = AccountKeys.make().expect("a key");
        let sealed = made.sealer.seal(b"private words", b"here").expect("sealed");
        let again = AccountKeys.unwrap(&made.wrapped).expect("unwrapped");
        assert_eq!(again.open(&sealed, b"here").expect("opened"), b"private words");

        let other = AccountKeys.make().expect("another key");
        assert_ne!(other.wrapped, made.wrapped);
        assert!(matches!(other.sealer.open(&sealed, b"here"), Err(SealError::NotAuthentic)));

        let mut changed = made.wrapped.clone();
        *changed.last_mut().unwrap() ^= 1;
        for lost in [&changed[..], &made.wrapped[..made.wrapped.len() / 2], b"", b"not a key"] {
            assert!(matches!(AccountKeys.unwrap(lost), Err(KeyRefused::Lost)));
        }
    }

    #[test]
    fn clearing_zeroes_every_byte() {
        let mut bytes = [7u8; 32];
        clear(&mut bytes);
        assert_eq!(bytes, [0; 32]);
    }

    #[test]
    fn a_store_sealed_by_windows_reads_back_in_a_later_run() {
        let scratch = ScratchDirectory::new("seal_real_store");
        let folder = scratch.path.join("store");
        let open = || HistoryStore::new(folder.clone(), Box::new(AccountKeys), crate::platform::rename_never_replacing);
        let item = Item {
            id: 0,
            kind: Kind::Text,
            key: [3; 32],
            copied: 5,
            used: 5,
            copies: 1,
            source: None,
            pinned: false,
            bytes: 5,
            head: "words".to_owned(),
            names: Vec::new(),
            dimensions: None,
        };
        let mut first = open();
        let added = first.add_blob(item, None, &[StoredFormat::Text("words".to_owned())], 5).expect("added");
        first.save(5, |contents| contents.push_front(added.clone())).expect("saved");
        drop(first);

        let mut later = open();
        let contents = later.load(5);
        assert_eq!(contents.condition, StoreCondition::Read);
        assert_eq!(contents.entries[0].item, added);
        assert_eq!(later.read_body(added.id).expect("body"), [StoredFormat::Text("words".to_owned())]);
    }
}
