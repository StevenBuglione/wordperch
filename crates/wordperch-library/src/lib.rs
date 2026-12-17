//! The library: catalog sync, library providers, editions, ingest, search, shelves, loans, offline copies, fonts and home.
//!
//! Each module ports one Kotlin store statement by statement, so both servers read and write the same rows. Every
//! function is synchronous and takes the caller's connection or transaction; failures a reader sees are
//! [`wordperch_accounts::Error::Failure`] codes.

// Unifies dependency features across the workspace (cargo-hakari); otherwise unused.
use workspace_hack as _;

pub mod catalog;
pub mod fonts;
pub mod inbox;
pub mod loans;
pub mod shelves;

use wordperch_accounts::{Error, Result};

/// `prefix` and 12 random bytes in unpadded base64url, as Kotlin names shelves (`shelf-…`) and fonts (`font-…`).
pub(crate) fn random_id(prefix: &str) -> Result<String> {
    use base64::Engine as _;
    let mut bytes = [0_u8; 12];
    getrandom::fill(&mut bytes).map_err(|e| Error::Random(e.to_string()))?;
    Ok(format!(
        "{prefix}{}",
        base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes)
    ))
}
