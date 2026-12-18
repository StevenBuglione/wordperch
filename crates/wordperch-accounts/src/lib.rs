//! Accounts: the installation's owner, readers' sessions, OpenID Connect sign-in, display pairing, API keys and
//! permissions, read and written in the server's SQLite database exactly as the Kotlin server did.
//!
//! Every function here is synchronous and runs inside one [`wordperch_store::Store`] read or write; the HTTP layer
//! calls them from blocking tasks. Failures a reader sees are [`Error::Failure`] codes, which the HTTP layer maps to
//! statuses with Kotlin's table.

// Unifies dependency features across the workspace (cargo-hakari); otherwise unused.
use workspace_hack as _;

pub mod display;
pub mod household;
pub mod identity;
pub mod invitations;
pub mod kavita;
pub mod keys;
pub mod oidc;
pub mod oidc_sign_in;
pub mod owner;
pub mod owner_readers;
pub mod permissions;
pub mod provider_sessions;
pub mod reader;
pub mod reading_apps;
pub mod upstream;
pub mod vault;

use std::time::{SystemTime, UNIX_EPOCH};

use wordperch_store::StoreError;

/// A failure answered with `{"code": …}`, or the database failing (answered `503 storage_unavailable`).
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    Failure(&'static str),
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error("could not make a random token: {0}")]
    Random(String),
    /// A check Kotlin makes with `check()` or `require()` failed: answered 500 with the message as plain text.
    #[error("{0}")]
    Internal(&'static str),
    /// An exception no handler of Kotlin's takes, with a message made from what failed (stored state that doesn't
    /// read, M10 decision D5): answered 500 with the message as plain text (`wordperch_domain::thrown`).
    #[error("{0}")]
    Unhandled(String),
}

impl From<rusqlite::Error> for Error {
    fn from(error: rusqlite::Error) -> Self {
        Self::Store(StoreError::from(error))
    }
}

impl From<wordperch_domain::reading::Failure> for Error {
    fn from(failure: wordperch_domain::reading::Failure) -> Self {
        Self::Failure(failure.0)
    }
}

pub type Result<T> = std::result::Result<T, Error>;

/// The time in whole seconds, as Kotlin's `clock.instant().epochSecond`.
pub fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

/// The time in milliseconds, as Kotlin's `clock.millis()`.
pub fn now_millis() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}

/// A cookie or code shaped like the server's random tokens: 43 base64url characters.
pub fn token_shaped(token: &str) -> bool {
    token.len() == 43
        && token
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

pub(crate) fn secret_token() -> Result<String> {
    wordperch_crypto::tokens::secret_token().map_err(|e| Error::Random(e.to_string()))
}

/// A random version 4 UUID, written as Java's `UUID.toString()` writes one.
pub fn uuid() -> Result<String> {
    let mut b = [0_u8; 16];
    getrandom::fill(&mut b).map_err(|e| Error::Random(e.to_string()))?;
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    let hex = wordperch_crypto::tokens::to_hex(&b);
    Ok(format!(
        "{}-{}-{}-{}-{}",
        &hex[..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..]
    ))
}
