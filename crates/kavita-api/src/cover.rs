pub const MAX_COVER: usize = 2 * 1024 * 1024;

pub const COVER_TYPES: [&str; 4] = ["image/jpeg", "image/png", "image/webp", "image/gif"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cover {
    pub content_type: &'static str,
    pub bytes: Vec<u8>,
}
