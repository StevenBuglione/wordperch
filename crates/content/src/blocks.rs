use sha2::{Digest, Sha256};

pub const BLOCK_UNITS: usize = 8192;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    pub id: String,
    pub href: String,
    pub spine_index: usize,
    pub start: usize,
    pub end: usize,
    pub sha256: String,
}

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

pub fn reading_blocks<'a>(resources: impl IntoIterator<Item = (&'a str, &'a str)>) -> Vec<Block> {
    let mut blocks = Vec::new();
    for (spine_index, (href, text)) in resources.into_iter().enumerate() {
        let units: Vec<u16> = text.encode_utf16().collect();
        let mut from = 0;
        loop {
            let mut end = (from + BLOCK_UNITS).min(units.len());
            if let Some(before) = end.checked_sub(1)
                && let Some(high) = units.get(before)
                && let Some(low) = units.get(end)
                && (0xD800..=0xDBFF).contains(high)
                && (0xDC00..=0xDFFF).contains(low)
            {
                end = before;
            }
            let chunk = String::from_utf16_lossy(units.get(from..end).unwrap_or_default());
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
