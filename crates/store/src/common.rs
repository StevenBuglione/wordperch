use std::time::{SystemTime, UNIX_EPOCH};

use crate::StoreError;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    Failure(&'static str),
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error("could not make a random token: {0}")]
    Random(String),
    #[error("{0}")]
    Internal(&'static str),
    #[error("{0}")]
    Unhandled(String),
}

impl From<rusqlite::Error> for Error {
    fn from(error: rusqlite::Error) -> Self {
        Self::Store(StoreError::from(error))
    }
}

impl From<wordperch_core::reading::Failure> for Error {
    fn from(failure: wordperch_core::reading::Failure) -> Self {
        Self::Failure(failure.0)
    }
}

pub type Result<T> = std::result::Result<T, Error>;

impl From<wordperch_core::db::Internal> for Error {
    fn from(internal: wordperch_core::db::Internal) -> Self {
        Error::Internal(internal.0)
    }
}

pub fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

pub fn now_millis() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}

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

pub fn column_bytes(value: rusqlite::types::ValueRef<'_>) -> Vec<u8> {
    match value {
        rusqlite::types::ValueRef::Blob(b) | rusqlite::types::ValueRef::Text(b) => b.to_vec(),
        rusqlite::types::ValueRef::Null
        | rusqlite::types::ValueRef::Integer(_)
        | rusqlite::types::ValueRef::Real(_) => Vec::new(),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sqlite;

impl wordperch_core::db::Db for Sqlite {
    type Conn = rusqlite::Connection;
    type Tx<'c> = rusqlite::Transaction<'c>;
    type Store = crate::Store;
    type Error = rusqlite::Error;
    type Failure = Error;
}
