use workspace_hack as _;

pub mod checksum;
pub mod download;
pub mod registry;
pub mod signing;

pub fn sha256(bytes: &[u8]) -> String {
    use sha2::Digest as _;
    wordperch_crypto::tokens::to_hex(&sha2::Sha256::digest(bytes))
}
