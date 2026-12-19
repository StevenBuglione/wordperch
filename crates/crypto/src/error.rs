use std::fmt;

#[derive(Debug)]
#[non_exhaustive]
pub enum Error {
    KeyFile,
    Io(std::io::Error),
    Keyset(&'static str),
    Decrypt,
    Encrypt,
    Random,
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
            Self::KeyFile | Self::Keyset(_) | Self::Decrypt | Self::Encrypt | Self::Random | Self::Push(_) => None,
        }
    }
}

impl From<std::io::Error> for Error {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}
