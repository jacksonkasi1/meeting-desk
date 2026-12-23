use aes_gcm::aead::{AeadInPlace, KeyInit};
use aes_gcm::{Aes256Gcm, Nonce, Tag};
use md_types::{AppError, ErrorCode, Result};
use zeroize::Zeroizing;

pub(crate) const TAG_LEN: usize = 16;
pub(crate) const NONCE_LEN: usize = 12;

/// A 256-bit key, wiped when dropped. Deliberately has no `Debug`.
#[derive(Clone)]
pub(crate) struct Key(Zeroizing<[u8; 32]>);

impl Key {
    pub fn generate() -> Result<Self> {
        let mut key = Zeroizing::new([0; 32]);
        random(key.as_mut_slice())?;
        Ok(Self(key))
    }

    pub fn from_slice(bytes: &[u8]) -> Result<Self> {
        let mut key = Zeroizing::new([0; 32]);
        if bytes.len() != key.len() {
            return Err(failed("A stored key has the wrong length."));
        }
        key.copy_from_slice(bytes);
        Ok(Self(key))
    }

    pub fn bytes(&self) -> &[u8; 32] {
        &self.0
    }

    fn cipher(&self) -> Aes256Gcm {
        Aes256Gcm::new(self.0.as_ref().into())
    }

    pub fn encrypt(
        &self,
        nonce: &[u8; NONCE_LEN],
        aad: &[u8],
        data: &mut [u8],
    ) -> Result<[u8; TAG_LEN]> {
        self.cipher()
            .encrypt_in_place_detached(Nonce::from_slice(nonce), aad, data)
            .map(Into::into)
            .map_err(|_| failed("Encryption failed."))
    }

    /// Returns false, leaving `data` unusable, when authentication fails.
    pub fn decrypt(
        &self,
        nonce: &[u8; NONCE_LEN],
        aad: &[u8],
        data: &mut [u8],
        tag: &[u8],
    ) -> bool {
        tag.len() == TAG_LEN
            && self
                .cipher()
                .decrypt_in_place_detached(
                    Nonce::from_slice(nonce),
                    aad,
                    data,
                    Tag::from_slice(tag),
                )
                .is_ok()
    }

    /// Encrypts `key` for storage as nonce, ciphertext, tag.
    pub fn wrap(&self, key: &Key, meeting_id: &str) -> Result<Vec<u8>> {
        let mut nonce = [0; NONCE_LEN];
        random(&mut nonce)?;
        let mut body = Zeroizing::new(*key.bytes());
        let tag = self.encrypt(&nonce, &wrap_aad(meeting_id), body.as_mut_slice())?;
        Ok([nonce.as_slice(), body.as_slice(), &tag].concat())
    }

    pub fn unwrap(&self, wrapped: &[u8], meeting_id: &str) -> Result<Key> {
        let broken = || failed("The key for this meeting's audio could not be unlocked.");
        if wrapped.len() != NONCE_LEN + 32 + TAG_LEN {
            return Err(broken());
        }
        let nonce: [u8; NONCE_LEN] = wrapped[..NONCE_LEN].try_into().map_err(|_| broken())?;
        let mut body = Zeroizing::new([0; 32]);
        body.copy_from_slice(&wrapped[NONCE_LEN..NONCE_LEN + 32]);
        if !self.decrypt(
            &nonce,
            &wrap_aad(meeting_id),
            body.as_mut_slice(),
            &wrapped[NONCE_LEN + 32..],
        ) {
            return Err(broken());
        }
        Ok(Key(body))
    }
}

fn wrap_aad(meeting_id: &str) -> Vec<u8> {
    [
        b"meeting-desk/audio-key/v1/".as_slice(),
        meeting_id.as_bytes(),
    ]
    .concat()
}

fn random(buffer: &mut [u8]) -> Result<()> {
    getrandom::fill(buffer).map_err(|_| failed("The system could not supply random data."))
}

pub(crate) fn failed(message: &str) -> AppError {
    AppError::new(ErrorCode::Encryption, message)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wrapped_key_opens_only_for_its_meeting_and_wrapping_key() {
        let (outer, inner) = (Key::generate().unwrap(), Key::generate().unwrap());
        let wrapped = outer.wrap(&inner, "a").unwrap();
        assert_eq!(outer.unwrap(&wrapped, "a").unwrap().bytes(), inner.bytes());
        assert!(outer.unwrap(&wrapped, "b").is_err());
        assert!(inner.unwrap(&wrapped, "a").is_err());
        assert!(!wrapped.windows(32).any(|w| w == inner.bytes()));
        for i in 0..wrapped.len() {
            let mut bad = wrapped.clone();
            bad[i] ^= 1;
            assert!(outer.unwrap(&bad, "a").is_err());
        }
    }
}
