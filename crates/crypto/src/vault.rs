use std::fmt;

use zeroize::Zeroizing;

use crate::gcm::{Gcm, NONCE};
use crate::{Aead, Error};

pub const VERSION: u8 = 1;

pub const DATA_KEY: usize = 32;

#[derive(Clone)]
pub struct DataKey(Zeroizing<[u8; DATA_KEY]>);

impl fmt::Debug for DataKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("DataKey(redacted)")
    }
}

impl DataKey {
    pub fn generate() -> Result<Self, Error> {
        let mut key = Zeroizing::new([0; DATA_KEY]);
        crate::random(key.as_mut_slice())?;
        Ok(Self(key))
    }

    pub fn from_bytes(bytes: [u8; DATA_KEY]) -> Self {
        Self(Zeroizing::new(bytes))
    }

    pub fn as_bytes(&self) -> &[u8; DATA_KEY] {
        &self.0
    }
}

pub fn key_context(principal: &str) -> Vec<u8> {
    format!("wordperch.vault-key/v1/{principal}").into_bytes()
}

pub fn secret_context(principal: &str, handle: &str, kind: &str, provider: &str) -> Vec<u8> {
    format!("wordperch.vault/v1/{principal}/{handle}/{kind}/{provider}").into_bytes()
}

pub fn wrap_data_key(installation: &Aead, principal: &str, key: &DataKey) -> Result<Vec<u8>, Error> {
    installation.encrypt(key.as_bytes(), &key_context(principal))
}

pub fn unwrap_data_key(installation: &Aead, principal: &str, wrapped: &[u8]) -> Result<DataKey, Error> {
    let plain = Zeroizing::new(installation.decrypt(wrapped, &key_context(principal))?);
    let bytes: [u8; DATA_KEY] = plain.as_slice().try_into().map_err(|_| Error::Decrypt)?;
    Ok(DataKey::from_bytes(bytes))
}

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

pub fn open(key: &DataKey, sealed: &[u8], context: &[u8]) -> Result<Zeroizing<Vec<u8>>, Error> {
    let Some((&VERSION, rest)) = sealed.split_first() else {
        return Err(Error::Decrypt);
    };
    let Some((nonce, body)) = rest.split_at_checked(NONCE).filter(|(_, body)| !body.is_empty()) else {
        return Err(Error::Decrypt);
    };
    Ok(Zeroizing::new(cipher(key)?.open(nonce, body, context)?))
}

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
