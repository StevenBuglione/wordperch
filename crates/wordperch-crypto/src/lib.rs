//! Cryptography compatible with the Kotlin server.
//!
//! The database the Kotlin server wrote stays the installation's, and the archived server can still open it, so every
//! encrypted value and every stored digest is read and written exactly as the Kotlin server did, under the
//! installation's existing key. Nothing here re-encrypts or migrates anything.
//!
//! - [`tink`]: the installation key, a cleartext Tink keyset in Tink's binary proto format, and an [`Aead`] that
//!   reads and writes Tink's AES-GCM ciphertexts.
//! - [`aad`]: the associated data each use of the installation key binds a ciphertext to.
//! - [`vault`]: the per-reader credential vault's data keys and sealed secrets.
//! - [`tokens`]: token verifiers, digests, HMAC signatures and random tokens.
//!
//! - [`webpush`]: Web Push message encryption and VAPID signing.
//!
//! Plugin package signatures (ed25519) are checked in `wordperch_plugins::signing` (M9). The study-operation HMAC in `StudyOperations.kt` uses a key made fresh in each process, so it needs
//! no compatibility.
//!
//! `tests/fixtures/crypto/vectors.json` holds vectors made by the Kotlin code with a throwaway key, and Rust-made
//! values that the Kotlin test opens again; see `docs/contributing/rust.md`.

// Unifies dependency features across the workspace (cargo-hakari); otherwise unused.
use workspace_hack as _;

pub mod aad;
mod error;
mod gcm;
pub mod tink;
pub mod tokens;
pub mod vault;
pub mod webpush;

pub use error::Error;
pub use tink::{Aead, Keyset};

/// Fills `buffer` from the operating system's random source.
pub fn random(buffer: &mut [u8]) -> Result<(), Error> {
    getrandom::fill(buffer).map_err(|_| Error::Random)
}
