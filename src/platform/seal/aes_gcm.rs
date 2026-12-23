//! AES-256 in GCM mode through BCrypt. Sealed bytes are the 96-bit nonce, the
//! ciphertext, then the 16-byte tag. Every seal draws a new random nonce, so
//! none repeats under one key in practice: at a seal each second, the 2^32
//! seals random nonces allow a key take more than a century. The context is
//! authenticated and not stored.

// -- Windows Imports --
use windows::Win32::Foundation::STATUS_AUTH_TAG_MISMATCH;
use windows::Win32::Security::Cryptography::{
    BCRYPT_AES_GCM_ALG_HANDLE, BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO, BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO_VERSION,
    BCRYPT_FLAGS, BCRYPT_KEY_HANDLE, BCryptDecrypt, BCryptDestroyKey, BCryptEncrypt, BCryptGenerateSymmetricKey,
};

// -- Crate Imports --
use super::{KEY_BYTES, fill_random};
use crate::config::SealError;

const NONCE_BYTES: usize = 12;
const TAG_BYTES: usize = 16;

/// A key BCrypt holds; its bytes are not kept here.
pub(super) struct GcmKey(BCRYPT_KEY_HANDLE);

// SAFETY: a key handle belongs to the process, not to the thread that made it.
// The type is not `Sync`, so only one thread uses it at a time.
unsafe impl Send for GcmKey {}

impl Drop for GcmKey {
    fn drop(&mut self) {
        // SAFETY: the handle `import` made, destroyed once.
        let _ = unsafe { BCryptDestroyKey(self.0) };
    }
}

impl GcmKey {
    /// The key of `secret`, which BCrypt copies, or the error code.
    pub(super) fn import(secret: &[u8; KEY_BYTES]) -> Result<GcmKey, u32> {
        let mut handle = BCRYPT_KEY_HANDLE::default();
        // SAFETY: the algorithm is a constant pseudo handle for AES in GCM
        // mode, the secret outlives the call and BCrypt allocates the key
        // object itself.
        let status = unsafe { BCryptGenerateSymmetricKey(BCRYPT_AES_GCM_ALG_HANDLE, &mut handle, None, secret, 0) };
        if status.is_ok() { Ok(GcmKey(handle)) } else { Err(status.0 as u32) }
    }

    pub(super) fn seal(&self, plain: &[u8], context: &[u8]) -> Result<Vec<u8>, SealError> {
        let mut nonce = [0; NONCE_BYTES];
        fill_random(&mut nonce).map_err(SealError::Failed)?;
        self.seal_with(nonce, plain, context)
    }

    /// Seal under `nonce`, which must never be used twice with this key.
    fn seal_with(&self, nonce: [u8; NONCE_BYTES], plain: &[u8], context: &[u8]) -> Result<Vec<u8>, SealError> {
        let total = plain.len().checked_add(NONCE_BYTES + TAG_BYTES).ok_or(SealError::Failed(0))?;
        // The call's lengths are 32-bit.
        if u32::try_from(total).is_err() {
            return Err(SealError::Failed(0));
        }
        let mut sealed = vec![0; total];
        let (head, tag) = sealed.split_at_mut(total - TAG_BYTES);
        let (stored_nonce, cipher) = head.split_at_mut(NONCE_BYTES);
        stored_nonce.copy_from_slice(&nonce);
        let mode = mode_info(stored_nonce, context, tag)?;
        let mut written = 0;
        // SAFETY: `mode` points at the nonce, the context and the tag, which
        // are disjoint from both slices and outlive the call; the output is
        // as long as the input.
        let status = unsafe {
            BCryptEncrypt(
                self.0,
                Some(plain),
                Some((&raw const mode).cast()),
                None,
                Some(cipher),
                &mut written,
                BCRYPT_FLAGS(0),
            )
        };
        if !status.is_ok() || written as usize != plain.len() {
            return Err(SealError::Failed(status.0 as u32));
        }
        Ok(sealed)
    }

    pub(super) fn open(&self, sealed: &[u8], context: &[u8]) -> Result<Vec<u8>, SealError> {
        if sealed.len() < NONCE_BYTES + TAG_BYTES {
            return Err(SealError::NotAuthentic);
        }
        if u32::try_from(sealed.len()).is_err() {
            return Err(SealError::Failed(0));
        }
        let (head, tag) = sealed.split_at(sealed.len() - TAG_BYTES);
        let (nonce, cipher) = head.split_at(NONCE_BYTES);
        let (mut nonce, mut tag) = (nonce.to_vec(), tag.to_vec());
        let mode = mode_info(&mut nonce, context, &mut tag)?;
        let mut plain = vec![0; cipher.len()];
        let mut written = 0;
        // SAFETY: as in `seal_with`.
        let status = unsafe {
            BCryptDecrypt(
                self.0,
                Some(cipher),
                Some((&raw const mode).cast()),
                None,
                Some(&mut plain),
                &mut written,
                BCRYPT_FLAGS(0),
            )
        };
        if status == STATUS_AUTH_TAG_MISMATCH {
            return Err(SealError::NotAuthentic);
        }
        if !status.is_ok() || written as usize != plain.len() {
            return Err(SealError::Failed(status.0 as u32));
        }
        Ok(plain)
    }
}

/// The parameters of one call, pointing into the three slices: it may be used
/// only while they live.
fn mode_info(nonce: &mut [u8], context: &[u8], tag: &mut [u8]) -> Result<BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO, SealError> {
    let length = |bytes: &[u8]| u32::try_from(bytes.len()).map_err(|_| SealError::Failed(0));
    Ok(BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO {
        cbSize: size_of::<BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO>() as u32,
        dwInfoVersion: BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO_VERSION,
        cbNonce: length(nonce)?,
        pbNonce: nonce.as_mut_ptr(),
        cbAuthData: length(context)?,
        // Read only, though the field is not const.
        pbAuthData: context.as_ptr().cast_mut(),
        cbTag: length(tag)?,
        pbTag: tag.as_mut_ptr(),
        ..Default::default()
    })
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{GcmKey, NONCE_BYTES, SealError, TAG_BYTES};

    fn hex(text: &str) -> Vec<u8> {
        (0..text.len()).step_by(2).map(|at| u8::from_str_radix(&text[at..at + 2], 16).unwrap()).collect()
    }

    #[test]
    fn the_published_aes_256_vectors_come_out() {
        // Test cases 13 to 16 of the GCM specification, by McGrew and Viega.
        let zero = GcmKey::import(&[0; 32]).unwrap();
        let empty = zero.seal_with([0; 12], &[], &[]).unwrap();
        assert_eq!(empty[NONCE_BYTES..], hex("530f8afbc74536b9a963b4f1c4cb738b"));
        let block = zero.seal_with([0; 12], &[0; 16], &[]).unwrap();
        assert_eq!(block[NONCE_BYTES..], hex("cea7403d4d606b6e074ec5d3baf39d18d0d1c8a799996bf0265b98b5d48ab919"));

        let secret = hex("feffe9928665731c6d6a8f9467308308feffe9928665731c6d6a8f9467308308");
        let key = GcmKey::import(&secret.try_into().unwrap()).unwrap();
        let nonce = hex("cafebabefacedbaddecaf888").try_into().unwrap();
        let plain = hex(
            "d9313225f88406e5a55909c5aff5269a86a7a9531534f7da2e4c303d8a318a721c3c0c95956809532fcf0e2449a6b525\
             b16aedf5aa0de657ba637b39",
        );
        let sealed = key.seal_with(nonce, &plain, &hex("feedfacedeadbeeffeedfacedeadbeefabaddad2")).unwrap();
        assert_eq!(
            sealed[NONCE_BYTES..],
            hex(
                "522dc1f099567d07f47f37a32a84427d643a8cdcbfe5c0c97598a2bd2555d1aa8cb08e48590dbb3da7b08b1056828838\
                 c5f61e6393ba7a0abcc9f66276fc6ece0f4e1768cddf8853bb2d551b"
            )
        );
    }

    #[test]
    fn each_seal_draws_its_own_nonce() {
        let key = GcmKey::import(&[9; 32]).unwrap();
        let nonces: std::collections::HashSet<Vec<u8>> =
            (0..1000).map(|_| key.seal(b"same", b"").unwrap()[..NONCE_BYTES].to_vec()).collect();
        assert_eq!(nonces.len(), 1000);
    }

    #[test]
    fn nothing_changed_cut_or_moved_opens() {
        let key = GcmKey::import(&[9; 32]).unwrap();
        for plain in [&b""[..], b"private words"] {
            let sealed = key.seal(plain, b"item 1").unwrap();
            assert_eq!(sealed.len(), NONCE_BYTES + plain.len() + TAG_BYTES);
            assert_eq!(key.open(&sealed, b"item 1").unwrap(), plain);
            let refused = |bytes: &[u8], context: &[u8]| {
                assert!(matches!(key.open(bytes, context), Err(SealError::NotAuthentic)));
            };
            refused(&sealed, b"item 2");
            for at in 0..sealed.len() {
                refused(&sealed[..at], b"item 1");
                let mut flipped = sealed.clone();
                flipped[at] ^= 0x10;
                refused(&flipped, b"item 1");
            }
        }
    }
}
