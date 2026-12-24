use workspace_hack as _;

pub mod aad;
pub mod copies;
mod error;
mod gcm;
pub mod password;
pub mod tink;
pub mod tokens;
pub mod vault;
pub mod webpush;

pub use error::Error;
pub use tink::{Aead, Keyset};

pub fn random(buffer: &mut [u8]) -> Result<(), Error> {
    getrandom::fill(buffer).map_err(|_| Error::Random)
}
