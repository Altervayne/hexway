//! The signature check: ECDSA on P-256 over SHA-256, through BCrypt. A
//! signature is its r then its s, 32 bytes each.

// -- Windows Imports --
use windows::Win32::Security::Cryptography::{
    BCRYPT_ECCPUBLIC_BLOB, BCRYPT_ECDSA_P256_ALG_HANDLE, BCRYPT_ECDSA_PUBLIC_P256_MAGIC, BCRYPT_FLAGS,
    BCRYPT_KEY_HANDLE, BCryptDestroyKey, BCryptImportKeyPair, BCryptVerifySignature,
};

// -- Crate Imports --
use super::public_keys::{KEY_BYTES, PublicKey, TRUSTED};
use crate::sha256::sha256;

const SIGNATURE_BYTES: usize = 64;
/// The magic, the length of X and of Y, then both.
const BLOB_HEAD_BYTES: usize = 8;

/// Whether `signature` was made over `signed` by a key this build trusts.
pub fn update_signature_holds(signed: &[u8], signature: &[u8; SIGNATURE_BYTES]) -> bool {
    holds(&TRUSTED, signed, signature)
}

fn holds(trusted: &[Option<PublicKey>], signed: &[u8], signature: &[u8; SIGNATURE_BYTES]) -> bool {
    let hash = sha256(signed);
    trusted.iter().flatten().any(|key| VerifyKey::import(key).is_some_and(|key| key.verifies(&hash, signature)))
}

/// A public key BCrypt holds, destroyed on drop.
struct VerifyKey(BCRYPT_KEY_HANDLE);

impl VerifyKey {
    /// None when `key` is no point of the curve.
    fn import(key: &PublicKey) -> Option<VerifyKey> {
        let mut blob = [0; BLOB_HEAD_BYTES + KEY_BYTES];
        blob[..4].copy_from_slice(&BCRYPT_ECDSA_PUBLIC_P256_MAGIC.to_le_bytes());
        blob[4..8].copy_from_slice(&(KEY_BYTES as u32 / 2).to_le_bytes());
        blob[8..].copy_from_slice(key);
        let mut handle = BCRYPT_KEY_HANDLE::default();
        // SAFETY: the algorithm is a constant pseudo handle for ECDSA on P-256
        // and the blob, copied by the call, has the shape its type names.
        let status = unsafe {
            BCryptImportKeyPair(BCRYPT_ECDSA_P256_ALG_HANDLE, None, BCRYPT_ECCPUBLIC_BLOB, &mut handle, &blob, 0)
        };
        status.is_ok().then_some(VerifyKey(handle))
    }

    fn verifies(&self, hash: &[u8; 32], signature: &[u8; SIGNATURE_BYTES]) -> bool {
        // SAFETY: the key is open and both slices outlive the call; ECDSA
        // takes no padding.
        unsafe { BCryptVerifySignature(self.0, None, hash, signature, BCRYPT_FLAGS(0)) }.is_ok()
    }
}

impl Drop for VerifyKey {
    fn drop(&mut self) {
        // SAFETY: the handle `import` made, destroyed once.
        let _ = unsafe { BCryptDestroyKey(self.0) };
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{BLOB_HEAD_BYTES, PublicKey, SIGNATURE_BYTES, VerifyKey, holds, update_signature_holds};
    use crate::platform::update_trust::public_keys::{KEY_BYTES, TRUSTED};
    use crate::sha256::sha256;
    use windows::Win32::Security::Cryptography::{
        BCRYPT_ECCPUBLIC_BLOB, BCRYPT_ECDSA_P256_ALG_HANDLE, BCRYPT_FLAGS, BCRYPT_KEY_HANDLE, BCryptExportKey,
        BCryptFinalizeKeyPair, BCryptGenerateKeyPair, BCryptSignHash,
    };

    /// A key pair in memory: its handle, and its public half.
    fn made_key() -> (VerifyKey, PublicKey) {
        let mut handle = BCRYPT_KEY_HANDLE::default();
        let mut blob = [0; BLOB_HEAD_BYTES + KEY_BYTES];
        let mut size = 0;
        // SAFETY: the handle is made, finished, then read into a buffer of the
        // public blob's size.
        unsafe {
            BCryptGenerateKeyPair(BCRYPT_ECDSA_P256_ALG_HANDLE, &mut handle, 256, 0).ok().unwrap();
            BCryptFinalizeKeyPair(handle, 0).ok().unwrap();
            BCryptExportKey(handle, None, BCRYPT_ECCPUBLIC_BLOB, Some(&mut blob), &mut size, 0).ok().unwrap();
        }
        (VerifyKey(handle), blob[BLOB_HEAD_BYTES..].try_into().unwrap())
    }

    fn sign(key: &VerifyKey, words: &[u8]) -> [u8; SIGNATURE_BYTES] {
        let mut signature = [0; SIGNATURE_BYTES];
        let mut size = 0;
        let hash = sha256(words);
        // SAFETY: the key pair is open and the buffer has a signature's size.
        unsafe { BCryptSignHash(key.0, None, &hash, Some(&mut signature), &mut size, BCRYPT_FLAGS(0)) }.ok().unwrap();
        signature
    }

    #[test]
    fn the_key_in_use_and_the_spare_are_trusted_and_no_other() {
        let ((in_use, in_use_public), (spare, spare_public), (other, _)) = (made_key(), made_key(), made_key());
        let trusted = [Some(in_use_public), Some(spare_public)];
        let words = b"hexway-update 1\n";
        assert!(holds(&trusted, words, &sign(&in_use, words)));
        assert!(holds(&trusted, words, &sign(&spare, words)));
        assert!(!holds(&trusted, words, &sign(&other, words)));
        assert!(holds(&[None, Some(spare_public)], words, &sign(&spare, words)));
        assert!(!holds(&[None, None], words, &sign(&in_use, words)), "no key, no trust");
    }

    #[test]
    fn a_changed_byte_anywhere_is_refused() {
        let (key, public) = made_key();
        let words = b"version = 1.4.1\n".to_vec();
        let signature = sign(&key, &words);
        for index in 0..words.len() {
            let mut changed = words.clone();
            changed[index] ^= 1;
            assert!(!holds(&[Some(public)], &changed, &signature), "word {index}");
        }
        for index in 0..signature.len() {
            let mut changed = signature;
            changed[index] ^= 1;
            assert!(!holds(&[Some(public)], &words, &changed), "signature {index}");
        }
        assert!(!holds(&[Some(public)], &words, &[0; SIGNATURE_BYTES]));
        assert!(!holds(&[Some([7; KEY_BYTES])], &words, &signature), "no point of the curve");
    }

    #[test]
    fn the_published_example_verifies() {
        // RFC 6979, A.2.5: P-256 with SHA-256 over "sample".
        let bytes = |hex: &str| -> [u8; 64] {
            std::array::from_fn(|index| u8::from_str_radix(&hex[2 * index..2 * index + 2], 16).unwrap())
        };
        let public = bytes(concat!(
            "60FED4BA255A9D31C961EB74C6356D68C049B8923B61FA6CE669622E60F29FB6",
            "7903FE1008B8BC99A41AE9E95628BC64F2F1B20C2D7E9F5177A3C294D4462299"
        ));
        let signature = bytes(concat!(
            "EFD48B2AACB6A8FD1140DD9CD45E81D69D2C877B56AAF991C34D0EA84EAF3716",
            "F7CB1C942D657C41D436C7A1B6E29F65F3E900DBB9AFF4064DC4AB2F843ACDA8"
        ));
        assert!(holds(&[Some(public)], b"sample", &signature));
        assert!(!update_signature_holds(b"sample", &signature));
    }

    #[test]
    fn every_key_built_in_is_a_point_of_the_curve() {
        for key in TRUSTED.iter().flatten() {
            assert!(VerifyKey::import(key).is_some());
        }
    }
}
