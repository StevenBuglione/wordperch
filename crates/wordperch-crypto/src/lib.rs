//! WordPerch's cryptography.
//!
//! Every encrypted value and every stored digest in an installation's database is read and written in one fixed
//! format, under the installation's existing key. Nothing here re-encrypts or migrates anything.
//!
//! - [`tink`]: the installation key, a cleartext Tink keyset in Tink's binary proto format, and an [`Aead`] that
//!   reads and writes Tink's AES-GCM ciphertexts.
//! - [`aad`]: the associated data each use of the installation key binds a ciphertext to.
//! - [`vault`]: the per-reader credential vault's data keys and sealed secrets.
//! - [`tokens`]: token verifiers, digests, HMAC signatures and random tokens.
//!
//! - [`webpush`]: Web Push message encryption and VAPID signing.
//!
//! Plugin package signatures (ed25519) are checked in `wordperch_plugins::signing` (M9). The study-operation HMAC
//! uses a key made fresh in each process, so nothing stored depends on it.
//!
//! `tests/fixtures/crypto/vectors.json` holds fixed test vectors made with a throwaway key, and a `rust` section of
//! values this crate made under it; see `docs/contributing/rust.md`.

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
