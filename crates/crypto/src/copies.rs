mod recovery;
mod stream;

use std::fmt;

use ring::hkdf;
use zeroize::Zeroizing;

use crate::Error;
use crate::tokens::to_hex;

pub use recovery::{Mistake, RecoveryKey, same_end};
pub use stream::{HEADER, Opener, PIECE, Sealer, one_piece, opened_size, sealed_size};

const SET: &[u8] = b"wordperch.backup-copy/v1/set";
const NAMES: &[u8] = b"wordperch.backup-copy/v1/names";
const FILE: &[u8] = b"wordperch.backup-copy/v1/file/";

#[derive(Clone)]
pub struct SetKey(Zeroizing<[u8; 32]>);

impl fmt::Debug for SetKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SetKey(redacted)")
    }
}

fn derived(salt: &[u8], secret: &[u8], info: &[&[u8]]) -> Result<Zeroizing<[u8; 32]>, Error> {
    let mut out = Zeroizing::new([0; 32]);
    hkdf::Salt::new(hkdf::HKDF_SHA256, salt)
        .extract(secret)
        .expand(info, hkdf::HKDF_SHA256)
        .and_then(|okm| okm.fill(out.as_mut_slice()))
        .map_err(|_| Error::Encrypt)?;
    Ok(out)
}

impl SetKey {
    pub fn new(key: &RecoveryKey, set: &str) -> Result<Self, Error> {
        derived(set.as_bytes(), key.as_bytes(), &[SET]).map(Self)
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self, Error> {
        let key: [u8; 32] = bytes.try_into().map_err(|_| Error::Decrypt)?;
        Ok(Self(Zeroizing::new(key)))
    }

    pub fn as_bytes(&self) -> &[u8] {
        self.0.as_slice()
    }

    pub fn name_of(&self, digest: &str) -> Result<String, Error> {
        let key = derived(&[], self.as_bytes(), &[NAMES])?;
        let key = ring::hmac::Key::new(ring::hmac::HMAC_SHA256, key.as_slice());
        Ok(to_hex(ring::hmac::sign(&key, digest.as_bytes()).as_ref()))
    }

    fn file(&self, name: &str, salt: &[u8]) -> Result<Zeroizing<[u8; 32]>, Error> {
        derived(salt, self.as_bytes(), &[FILE, name.as_bytes()])
    }

    pub fn sealer(&self, name: &str) -> Result<Sealer, Error> {
        Sealer::new(self, name)
    }

    pub fn opener(&self, name: &str, header: &[u8]) -> Result<Opener, Error> {
        Opener::new(self, name, header)
    }

    pub fn made(&self, name: &str, start: &[u8], size: u64) -> bool {
        let Some((header, rest)) = start.split_at_checked(HEADER) else {
            return false;
        };
        self.opener(name, header)
            .and_then(|mut opener| opener.piece(rest, one_piece(size)))
            .is_ok()
    }
}

#[cfg(test)]
mod tests;
