use std::fmt;

/// Why a cryptographic operation failed. The messages never include key material, plaintext or tokens.
#[derive(Debug)]
#[non_exhaustive]
pub enum Error {
    /// The key file is not an owner-only (mode 0600) regular file of 1 to 4096 bytes, as the Kotlin server requires.
    KeyFile,
    /// The key file could not be read or written.
    Io(std::io::Error),
    /// The keyset is malformed, or holds no usable AES-GCM key. The text says which rule it broke.
    Keyset(&'static str),
    /// The ciphertext does not open: a different key, different associated data, or damaged bytes.
    Decrypt,
    /// The plaintext or associated data is too long for AES-GCM.
    Encrypt,
    /// The operating system's random source failed.
    Random,
    /// A Web Push message, key or VAPID token was refused; the text says which rule it broke.
    Push(&'static str),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::KeyFile => f.write_str("Mount an owner-only, mode 0600 WordPerch encryption key."),
            Self::Io(error) => write!(f, "the encryption key could not be read or written: {error}"),
            Self::Keyset(reason) => write!(f, "the encryption key is not a usable Tink AES-GCM keyset: {reason}"),
            Self::Decrypt => f.write_str("the ciphertext does not open with this key and associated data"),
            Self::Encrypt => f.write_str("the plaintext is too long to encrypt"),
            Self::Random => f.write_str("the operating system's random source failed"),
            Self::Push(reason) => write!(f, "Web Push: {reason}"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            _ => None,
        }
    }
}

impl From<std::io::Error> for Error {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}
