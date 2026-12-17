//! AES-GCM with a 12-byte nonce and a 16-byte tag, for 128-, 192- and 256-bit keys.

use std::fmt;

use aes_gcm::aead::array::Array;
use aes_gcm::aead::consts::U12;
use aes_gcm::aead::{Aead as _, KeyInit, Payload};
use aes_gcm::aes::Aes192;
use aes_gcm::{Aes128Gcm, Aes256Gcm, AesGcm};

use crate::Error;

/// The nonce length both Tink and the vault use.
pub(crate) const NONCE: usize = 12;
/// The tag length both Tink and the vault use.
pub(crate) const TAG: usize = 16;

/// An AES-GCM cipher. Its key schedule is zeroized on drop (the `zeroize` feature of `aes-gcm`).
pub(crate) enum Gcm {
    Aes128(Box<Aes128Gcm>),
    Aes192(Box<AesGcm<Aes192, U12>>),
    Aes256(Box<Aes256Gcm>),
}

impl fmt::Debug for Gcm {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let bits = match self {
            Self::Aes128(_) => 128,
            Self::Aes192(_) => 192,
            Self::Aes256(_) => 256,
        };
        write!(f, "Gcm(AES-{bits}, key redacted)")
    }
}

impl Gcm {
    /// A cipher for a 16-, 24- or 32-byte key; `None` for any other length.
    pub(crate) fn new(key: &[u8]) -> Option<Self> {
        Some(match key.len() {
            16 => Self::Aes128(Box::new(Aes128Gcm::new_from_slice(key).ok()?)),
            24 => Self::Aes192(Box::new(AesGcm::<Aes192, U12>::new_from_slice(key).ok()?)),
            32 => Self::Aes256(Box::new(Aes256Gcm::new_from_slice(key).ok()?)),
            _ => return None,
        })
    }

    /// The ciphertext followed by its tag.
    pub(crate) fn seal(&self, nonce: &[u8; NONCE], plain: &[u8], aad: &[u8]) -> Result<Vec<u8>, Error> {
        let nonce = Array::from(*nonce);
        let payload = Payload { msg: plain, aad };
        match self {
            Self::Aes128(c) => c.encrypt(&nonce, payload),
            Self::Aes192(c) => c.encrypt(&nonce, payload),
            Self::Aes256(c) => c.encrypt(&nonce, payload),
        }
        .map_err(|_| Error::Encrypt)
    }

    /// Opens a ciphertext followed by its tag.
    pub(crate) fn open(&self, nonce: &[u8], sealed: &[u8], aad: &[u8]) -> Result<Vec<u8>, Error> {
        let nonce: [u8; NONCE] = nonce.try_into().map_err(|_| Error::Decrypt)?;
        if sealed.len() < TAG {
            return Err(Error::Decrypt);
        }
        let nonce = Array::from(nonce);
        let payload = Payload { msg: sealed, aad };
        match self {
            Self::Aes128(c) => c.decrypt(&nonce, payload),
            Self::Aes192(c) => c.decrypt(&nonce, payload),
            Self::Aes256(c) => c.decrypt(&nonce, payload),
        }
        .map_err(|_| Error::Decrypt)
    }
}
