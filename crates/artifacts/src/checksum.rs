use sha2::{Digest as _, Sha256, Sha512};
use wordperch_crypto::tokens::to_hex;

const SHA512_DIGITS: usize = 128;

#[derive(Debug, Clone)]
pub enum Hasher {
    Sha256(Sha256),
    Sha512(Sha512),
}

impl Hasher {
    pub fn like(published: &str) -> Self {
        if published.len() == SHA512_DIGITS {
            Self::Sha512(Sha512::new())
        } else {
            Self::Sha256(Sha256::new())
        }
    }

    pub fn update(&mut self, bytes: &[u8]) {
        match self {
            Self::Sha256(hash) => hash.update(bytes),
            Self::Sha512(hash) => hash.update(bytes),
        }
    }

    pub fn finish(self) -> String {
        match self {
            Self::Sha256(hash) => to_hex(&hash.finalize()),
            Self::Sha512(hash) => to_hex(&hash.finalize()),
        }
    }
}

pub fn matches(bytes: &[u8], published: &str) -> bool {
    let mut hasher = Hasher::like(published);
    hasher.update(bytes);
    hasher.finish() == published
}

#[cfg(test)]
mod tests {
    use super::*;

    const ABC_256: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
    const ABC_512: &str = "ddaf35a193617abacc417349ae20413112e6fa4e89a97ea20a9eeee64b55d39a\
                           2192992a274fc1a836ba3c23a3feebbd454d4423643ce80e2a9ac94fa54ca49f";

    #[test]
    fn a_file_is_checked_with_the_kind_of_checksum_its_vendor_publishes() {
        assert!(matches(b"abc", ABC_256));
        assert!(matches(b"abc", ABC_512));
        assert!(!matches(b"abd", ABC_256));
        assert!(!matches(b"abd", ABC_512));
        assert!(!matches(b"abc", &ABC_512[..64]));
        assert!(!matches(b"abc", ""));
    }
}
