pub const MAX_ORIGINAL_BYTES: u64 = 512 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Receipt {
    pub bytes: u64,
    pub sha256: String,
    pub declared_bytes: Option<i64>,
}
