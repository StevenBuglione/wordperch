use std::fs::File;
use std::io::{BufReader, Read, Seek as _, SeekFrom};
use std::path::Path;

use wordperch_content::audio::Tags;

const MOST_CHUNKS: usize = 256;
const LARGEST_LIST: u64 = 64 << 10;

fn heading(from: &mut impl Read) -> Option<([u8; 4], u64)> {
    let (mut name, mut size) = ([0; 4], [0; 4]);
    from.read_exact(&mut name).ok()?;
    from.read_exact(&mut size).ok()?;
    Some((name, u64::from(u32::from_le_bytes(size))))
}

fn list(path: &Path) -> Option<Vec<u8>> {
    let mut file = BufReader::new(File::open(path).ok()?);
    file.seek(SeekFrom::Start(12)).ok()?;
    for _ in 0..MOST_CHUNKS {
        let (name, size) = heading(&mut file)?;
        let mut form = [0; 4];
        let body = file.stream_position().ok()?;
        if &name == b"LIST" && file.read_exact(&mut form).is_ok() && &form == b"INFO" {
            let mut entries = Vec::new();
            let rest = size.saturating_sub(4).min(LARGEST_LIST);
            file.take(rest).read_to_end(&mut entries).ok()?;
            return Some(entries);
        }
        file.seek(SeekFrom::Start(body + size + size % 2)).ok()?;
    }
    None
}

fn number(written: &str) -> Option<u32> {
    super::positive(written.split('/').next()?.trim().parse().ok()?)
}

pub(super) fn note(path: &Path, tags: &mut Tags) {
    let Some(entries) = list(path) else {
        return;
    };
    let mut entries = entries.as_slice();
    for _ in 0..MOST_CHUNKS {
        let Some((name, size)) = heading(&mut entries) else {
            return;
        };
        let Ok(size) = usize::try_from(size) else {
            return;
        };
        let Some((body, rest)) = entries.split_at_checked(size) else {
            return;
        };
        let written = String::from_utf8_lossy(body);
        let written = written.split('\0').next().unwrap_or_default();
        match &name {
            b"INAM" => tags.title = super::text(written),
            b"IART" => tags.artist = super::text(written),
            b"IPRD" => tags.album = super::text(written),
            b"IGNR" => tags.genre = super::text(written),
            b"ICRD" => tags.year = super::year(written),
            b"IPRT" | b"ITRK" => tags.number = number(written),
            _ => {}
        }
        entries = rest.get(size % 2..).unwrap_or_default();
    }
}
