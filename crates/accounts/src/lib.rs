use workspace_hack as _;

pub mod admin_trust;
pub mod devices;
pub mod display;
pub mod household;
pub mod identity;
pub mod kavita;
pub mod keys;
pub mod local;
pub mod oidc;
pub mod oidc_sign_in;
pub mod outside;
pub mod owner;
pub mod owner_readers;
pub mod passkeys;
pub mod permissions;
pub mod provider_sessions;
pub mod reader;
pub mod reading_apps;
mod service;
pub mod standing;
pub mod upstream;
pub mod vault;

pub use wordperch_store::{Error, Result, now, now_millis, uuid};

pub fn token_shaped(token: &str) -> bool {
    token.len() == 43
        && token
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

pub(crate) fn secret_token() -> Result<String> {
    wordperch_crypto::tokens::secret_token().map_err(|e| Error::Random(e.to_string()))
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Accounts;
