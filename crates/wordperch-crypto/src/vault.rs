//! The per-reader credential vault, as the Kotlin server's [`CredentialVault.kt`] kept it.
//!
//! Each reader has a random 256-bit data key in `reader_vault_key.wrapped_key`, encrypted by the installation key
//! ([`crate::Aead`]) with [`key_context`] as associated data. Each secret in `reader_credential.ciphertext` is sealed
//! with AES-256-GCM under that data key, with [`secret_context`] as associated data, in the layout
//! `0x01 || nonce (12) || ciphertext || tag (16)`. These are pure functions over bytes; the SQL lives elsewhere.
//!
//! [`CredentialVault.kt`]: https://github.com/StevenBuglione/wordperch/blob/337dcb69a751f28594397e3bdcaa7b81f43d4de7/services/server/src/main/kotlin/wordperch/server/vault/CredentialVault.kt

use std::fmt;

use zeroize::Zeroizing;

use crate::gcm::{Gcm, NONCE};
use crate::{Aead, Error};

/// The first byte of a sealed vault secret (`CredentialVault.VERSION`).
pub const VERSION: u8 = 1;

/// The length of a reader's data key, in bytes.
pub const DATA_KEY: usize = 32;

/// A reader's vault data key. Zeroized on drop; its `Debug` output is redacted.
#[derive(Clone)]
pub struct DataKey(Zeroizing<[u8; DATA_KEY]>);

impl fmt::Debug for DataKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("DataKey(redacted)")
    }
}

impl DataKey {
    /// A new random data key, as `CredentialVault.dataKey` makes one for a reader's first secret.
    pub fn generate() -> Result<Self, Error> {
        let mut key = Zeroizing::new([0; DATA_KEY]);
        crate::random(key.as_mut_slice())?;
        Ok(Self(key))
    }

    /// A data key from its 32 bytes.
    pub fn from_bytes(bytes: [u8; DATA_KEY]) -> Self {
        Self(Zeroizing::new(bytes))
    }

    /// The key's bytes.
    pub fn as_bytes(&self) -> &[u8; DATA_KEY] {
        &self.0
    }
}

/// The associated data that binds a wrapped data key to its reader: `wordperch.vault-key/v1/<principal>`
/// (`CredentialVault.keyContext`).
pub fn key_context(principal: &str) -> Vec<u8> {
    format!("wordperch.vault-key/v1/{principal}").into_bytes()
}

/// The associated data that binds a sealed secret to its reader, handle and slot:
/// `wordperch.vault/v1/<principal>/<handle>/<kind>/<provider>` (`CredentialVault.context`).
pub fn secret_context(principal: &str, handle: &str, kind: &str, provider: &str) -> Vec<u8> {
    format!("wordperch.vault/v1/{principal}/{handle}/{kind}/{provider}").into_bytes()
}

/// Encrypts a reader's data key under the installation key, for `reader_vault_key.wrapped_key`
/// (`CredentialVault.dataKey`).
pub fn wrap_data_key(installation: &Aead, principal: &str, key: &DataKey) -> Result<Vec<u8>, Error> {
    installation.encrypt(key.as_bytes(), &key_context(principal))
}

/// Decrypts a reader's `reader_vault_key.wrapped_key` (`CredentialVault.existingKey`). A key that does not open, or
/// is not 32 bytes, is [`Error::Decrypt`].
pub fn unwrap_data_key(installation: &Aead, principal: &str, wrapped: &[u8]) -> Result<DataKey, Error> {
    let plain = Zeroizing::new(installation.decrypt(wrapped, &key_context(principal))?);
    let bytes: [u8; DATA_KEY] = plain.as_slice().try_into().map_err(|_| Error::Decrypt)?;
    Ok(DataKey::from_bytes(bytes))
}

/// Seals `plain` under a data key with a random nonce: `0x01 || nonce || ciphertext || tag` (`CredentialVault.seal`).
pub fn seal(key: &DataKey, plain: &[u8], context: &[u8]) -> Result<Vec<u8>, Error> {
    let cipher = cipher(key)?;
    let mut nonce = [0; NONCE];
    crate::random(&mut nonce)?;
    let sealed = cipher.seal(&nonce, plain, context)?;
    let mut out = Vec::with_capacity(1 + NONCE + sealed.len());
    out.push(VERSION);
    out.extend_from_slice(&nonce);
    out.extend_from_slice(&sealed);
    Ok(out)
}

/// Opens a value sealed by [`seal`] (`CredentialVault.open`). It must be longer than 13 bytes and start with `0x01`.
pub fn open(key: &DataKey, sealed: &[u8], context: &[u8]) -> Result<Zeroizing<Vec<u8>>, Error> {
    if sealed.len() <= 1 + NONCE || sealed[0] != VERSION {
        return Err(Error::Decrypt);
    }
    let (nonce, body) = sealed[1..].split_at(NONCE);
    Ok(Zeroizing::new(cipher(key)?.open(nonce, body, context)?))
}

/// Seals a reader's secret in a slot, with [`secret_context`] as associated data: what `CredentialVault.link`
/// stores in `reader_credential.ciphertext`. The caller trims and checks the secret first, as `link` does.
pub fn seal_secret(
    key: &DataKey,
    principal: &str,
    handle: &str,
    kind: &str,
    provider: &str,
    secret: &str,
) -> Result<Vec<u8>, Error> {
    seal(
        key,
        secret.as_bytes(),
        &secret_context(principal, handle, kind, provider),
    )
}

/// Opens a reader's secret sealed by [`seal_secret`] (`CredentialVault.read`). A plaintext that is not UTF-8 is
/// [`Error::Decrypt`]; Kotlin would have replaced the bad bytes, but it never writes any.
pub fn open_secret(
    key: &DataKey,
    principal: &str,
    handle: &str,
    kind: &str,
    provider: &str,
    sealed: &[u8],
) -> Result<Zeroizing<String>, Error> {
    let mut plain = open(key, sealed, &secret_context(principal, handle, kind, provider))?;
    let text = String::from_utf8(std::mem::take(&mut *plain)).map_err(|error| {
        drop(Zeroizing::new(error.into_bytes()));
        Error::Decrypt
    })?;
    Ok(Zeroizing::new(text))
}

fn cipher(key: &DataKey) -> Result<Gcm, Error> {
    Gcm::new(key.as_bytes()).ok_or(Error::Keyset("a vault data key must be 32 bytes"))
}
