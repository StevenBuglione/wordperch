//! A resource's reading blocks: Kotlin's `readingBlocks` (`content/ReadingBlocks.kt`).

use sha2::{Digest, Sha256};

/// How many UTF-16 code units a block holds at most.
pub const BLOCK_UNITS: usize = 8192;

/// One stored `reading_block` row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    pub id: String,
    pub href: String,
    pub spine_index: usize,
    /// UTF-16 offsets into the resource's text.
    pub start: usize,
    pub end: usize,
    pub sha256: String,
}

/// Lowercase hex, as Kotlin's `toHexString()` writes it.
pub fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes.iter().fold(String::with_capacity(bytes.len() * 2), |mut out, b| {
        let _ = write!(out, "{b:02x}");
        out
    })
}

fn hex_sha256(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

/// Every resource cut into blocks of [`BLOCK_UNITS`] UTF-16 units, a cut that would split a surrogate pair moved
/// back one unit; an empty resource has one empty block. `resources` are `(href, text)` in spine order.
pub fn reading_blocks<'a>(resources: impl IntoIterator<Item = (&'a str, &'a str)>) -> Vec<Block> {
    let mut blocks = Vec::new();
    for (spine_index, (href, text)) in resources.into_iter().enumerate() {
        let units: Vec<u16> = text.encode_utf16().collect();
        let mut from = 0;
        loop {
            let mut end = (from + BLOCK_UNITS).min(units.len());
            if end > 0
                && end < units.len()
                && (0xD800..=0xDBFF).contains(&units[end - 1])
                && (0xDC00..=0xDFFF).contains(&units[end])
            {
                end -= 1;
            }
            let chunk = String::from_utf16_lossy(&units[from..end]);
            let digest = hex_sha256(chunk.as_bytes());
            let id = hex_sha256(format!("{href}\n{from}\n{end}\n{digest}").as_bytes());
            blocks.push(Block {
                id,
                href: href.to_owned(),
                spine_index,
                start: from,
                end,
                sha256: digest,
            });
            from = end;
            if from >= units.len() {
                break;
            }
        }
    }
    blocks
}
