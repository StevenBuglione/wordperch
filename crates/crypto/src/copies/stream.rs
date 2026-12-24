use std::fmt;

use aead_stream::{DecryptorBE32, EncryptorBE32};
use aes_gcm::Aes256Gcm;
use aes_gcm::aead::array::Array;
use aes_gcm::aead::{KeyInit as _, Payload};

use super::SetKey;
use crate::Error;
use crate::gcm::TAG;
use crate::tokens::to_hex;

pub const PIECE: usize = 64 * 1024;
pub const HEADER: usize = 44;
const PIECE_SIZE: u64 = 64 * 1024;
const HEADER_SIZE: u64 = 44;
const TAG_SIZE: u64 = 16;
const MAGIC: [u8; 4] = *b"WPBK";
const VERSION: u8 = 1;
const SALT: std::ops::Range<usize> = 5..37;
const NONCE: std::ops::Range<usize> = 37..HEADER;

pub fn sealed_size(plain: u64) -> u64 {
    let pieces = plain.div_ceil(PIECE_SIZE).max(1);
    plain
        .saturating_add(pieces.saturating_mul(TAG_SIZE))
        .saturating_add(HEADER_SIZE)
}

pub fn opened_size(sealed: u64) -> Option<u64> {
    let body = sealed.checked_sub(HEADER_SIZE)?;
    let pieces = body.div_ceil(PIECE_SIZE + TAG_SIZE);
    let plain = body.checked_sub(pieces.checked_mul(TAG_SIZE)?)?;
    (sealed_size(plain) == sealed).then_some(plain)
}

pub fn one_piece(sealed: u64) -> bool {
    opened_size(sealed).is_some_and(|plain| plain <= PIECE_SIZE)
}

pub struct Sealer {
    header: [u8; HEADER],
    stream: Option<EncryptorBE32<Aes256Gcm>>,
}

pub struct Opener {
    header: [u8; HEADER],
    stream: Option<DecryptorBE32<Aes256Gcm>>,
}

impl fmt::Debug for Sealer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Sealer(key redacted)")
    }
}

impl fmt::Debug for Opener {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Opener(key redacted)")
    }
}

fn parts(key: &SetKey, name: &str, header: &[u8; HEADER]) -> Result<(Aes256Gcm, [u8; 7]), Error> {
    let salt = header.get(SALT).ok_or(Error::Decrypt)?;
    let nonce = header.get(NONCE).and_then(|nonce| nonce.try_into().ok());
    let file = key.file(name, salt)?;
    let cipher = Aes256Gcm::new_from_slice(file.as_slice()).map_err(|_| Error::Decrypt)?;
    Ok((cipher, nonce.ok_or(Error::Decrypt)?))
}

impl Sealer {
    pub(super) fn new(key: &SetKey, name: &str) -> Result<Self, Error> {
        let mut header = [0; HEADER];
        crate::random(&mut header)?;
        let (start, _) = header.split_at_mut(SALT.start);
        start.copy_from_slice(&[MAGIC.as_slice(), &[VERSION]].concat());
        let (cipher, nonce) = parts(key, name, &header)?;
        Ok(Self {
            header,
            stream: Some(EncryptorBE32::from_aead(cipher, &Array::from(nonce))),
        })
    }

    pub const fn header(&self) -> &[u8; HEADER] {
        &self.header
    }

    pub fn identity(&self) -> String {
        to_hex(self.header.get(SALT).unwrap_or_default())
    }

    pub fn piece(&mut self, plain: &[u8], last: bool) -> Result<Vec<u8>, Error> {
        if plain.len() > PIECE || (!last && plain.len() != PIECE) {
            return Err(Error::Encrypt);
        }
        let payload = Payload {
            msg: plain,
            aad: &self.header,
        };
        let sealed = if last {
            self.stream.take().ok_or(Error::Encrypt)?.encrypt_last(payload)
        } else {
            self.stream.as_mut().ok_or(Error::Encrypt)?.encrypt_next(payload)
        };
        sealed.map_err(|_| Error::Encrypt)
    }
}

impl Opener {
    pub(super) fn new(key: &SetKey, name: &str, header: &[u8]) -> Result<Self, Error> {
        let header: [u8; HEADER] = header.try_into().map_err(|_| Error::Decrypt)?;
        if !header.starts_with(&MAGIC) || header.get(MAGIC.len()) != Some(&VERSION) {
            return Err(Error::Decrypt);
        }
        let (cipher, nonce) = parts(key, name, &header)?;
        Ok(Self {
            header,
            stream: Some(DecryptorBE32::from_aead(cipher, &Array::from(nonce))),
        })
    }

    pub fn identity(&self) -> String {
        to_hex(self.header.get(SALT).unwrap_or_default())
    }

    pub fn piece(&mut self, sealed: &[u8], last: bool) -> Result<Vec<u8>, Error> {
        if sealed.len() > PIECE + TAG || (!last && sealed.len() != PIECE + TAG) {
            return Err(Error::Decrypt);
        }
        let payload = Payload {
            msg: sealed,
            aad: &self.header,
        };
        let plain = if last {
            self.stream.take().ok_or(Error::Decrypt)?.decrypt_last(payload)
        } else {
            self.stream.as_mut().ok_or(Error::Decrypt)?.decrypt_next(payload)
        };
        plain.map_err(|_| Error::Decrypt)
    }

    pub const fn ended(&self) -> bool {
        self.stream.is_none()
    }
}
